//! The career's calendar: a date the company can plan by.
//!
//! The original has no advancing calendar. A definition declares a year, a
//! contract's text names a work period, and nothing ties one to the other.
//! This module is this project's own, added on the owner's word of
//! 2026-12-16 (tester feedback item 17), and it rests on three rules.
//!
//! 1. **A generated campaign mission lasts exactly one calendar month.** The
//!    month is charged once, when the flown result settles, success or
//!    failure ([`Calendar::settle_flown`]).
//! 2. **An authored contract keeps its own verified dates.** Its start is
//!    reached when its first mission is flown and its end when the
//!    deployment is over, and neither moves time backwards. Twenty-nine
//!    definitions of the Titanium archive carry such a period, each as the
//!    `Begin Date` and `End Date` fields of its *ComStar contract
//!    evaluation* ([`window`], [`AUDITED`]). No definition carries an
//!    application deadline, so a start date is a planning fact here and
//!    never a cutoff.
//! 3. **Nothing is invented.** A date read from a contract is a known day.
//!    A career that opens with no dated event has an estimated month, said
//!    to be estimated wherever it is shown, and a career with no evidence
//!    at all has only its year ([`Precision`]).
//!
//! The year a definition declares stays what it was: it prices the market
//! and seeds the generator, and this module never writes it.
//!
//! One function, [`Calendar::project`], answers "when would the company be
//! back" for the board, the departure review and the settlement alike.

/// A calendar day. Ordered as dates are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    /// 1 through 12.
    pub month: u8,
    /// 1 through the month's length.
    pub day: u8,
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The Gregorian rule, which the setting's calendar keeps.
#[must_use]
pub const fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

#[must_use]
pub const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    /// A date, when the month and the day exist.
    #[must_use]
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month))
            .then_some(Self { year, month, day })
    }

    /// The same day one month on, or that month's last day where it has no
    /// such day. `anchor` is the day the career is keeping, so 31 January
    /// goes to the end of February and on to 31 March.
    #[must_use]
    pub fn next_month(self, anchor: u8) -> Self {
        let (year, month) = if self.month == 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        };
        Self {
            year,
            month,
            day: anchor.clamp(1, days_in_month(year, month)),
        }
    }

    /// Days since a fixed day, for differences.
    fn ordinal(self) -> i64 {
        // Howard Hinnant's days-from-civil.
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let m = i64::from(self.month);
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe
    }

    /// Whole days from this date to a later one, zero when it is not later.
    #[must_use]
    pub fn days_until(self, later: Self) -> u32 {
        u32::try_from(later.ordinal() - self.ordinal()).unwrap_or(0)
    }

    /// Calendar months from this date's month to a later date's.
    #[must_use]
    pub fn months_until(self, later: Self) -> u32 {
        let months = (i64::from(later.year) - i64::from(self.year)) * 12 + i64::from(later.month)
            - i64::from(self.month);
        u32::try_from(months).unwrap_or(0)
    }

    fn month_key(self) -> (i32, u8) {
        (self.year, self.month)
    }

    /// `15 August 3044`.
    #[must_use]
    pub fn label(self) -> String {
        format!("{} {} {}", self.day, self.month_name(), self.year)
    }

    /// `August 3044`.
    #[must_use]
    pub fn month_label(self) -> String {
        format!("{} {}", self.month_name(), self.year)
    }

    #[must_use]
    pub fn month_name(self) -> &'static str {
        MONTHS[usize::from(self.month.clamp(1, 12)) - 1]
    }
}

/// How much of a date is evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Precision {
    /// The day is on record: it came from a contract's own dates.
    Day,
    /// The month is an estimate and the day is not known.
    Month,
    /// Only the year is on record. The month still counts generated
    /// missions, and is never shown.
    Year,
}

/// A date with how well it is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stamp {
    pub date: Date,
    pub precision: Precision,
}

impl Stamp {
    /// What a screen writes: `15 August 3044`, `August 3044` or
    /// `3044 (month not on record)`. A month written plainly is still an
    /// estimate here ([`Precision::Month`]); since 2026-12-21 no screen
    /// says so beside it.
    #[must_use]
    pub fn label(self) -> String {
        match self.precision {
            Precision::Day => self.date.label(),
            Precision::Month => self.date.month_label(),
            Precision::Year => format!("{} (month not on record)", self.date.year),
        }
    }
}

/// A contract's verified work period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Window {
    pub begin: Date,
    pub end: Date,
}

/// What kind of time a job takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// A generated campaign mission: one calendar month.
    Generated,
    /// An authored contract whose dates are on record.
    Authored(Window),
    /// An authored contract with no dates on record. It takes no time the
    /// calendar can count, and a screen says so.
    Undated,
}

/// How long the company waits before a contract's listed start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Days(u32),
    /// The current date is an estimate, so the wait is in months.
    Months(u32),
}

impl Wait {
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Days(1) => "1 day".into(),
            Self::Days(days) => format!("{days} days"),
            Self::Months(1) => "about 1 month".into(),
            Self::Months(months) => format!("about {months} months"),
        }
    }
}

/// When a job would start and when the company would be back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Projection {
    pub now: Stamp,
    /// The listed start, for a dated contract.
    pub starts: Option<Date>,
    /// The wait before a start that is still ahead.
    pub wait: Option<Wait>,
    /// The listed start is already behind the current date.
    pub started: bool,
    /// The date the company would be back, `None` when no date is on record.
    pub returns: Option<Stamp>,
}

/// A return set against another offer's listed start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    /// Back on or before the start.
    InTime,
    /// Back in the start's own month by an estimate: it cannot be told.
    Uncertain,
    /// Back after the start.
    After,
}

/// Whether a return is in time for a listed start. An equal day is in time.
#[must_use]
pub fn timing(returns: Stamp, start: Date) -> Timing {
    match returns.precision {
        Precision::Day if returns.date <= start => Timing::InTime,
        Precision::Day => Timing::After,
        Precision::Month | Precision::Year => {
            match returns.date.month_key().cmp(&start.month_key()) {
                std::cmp::Ordering::Less => Timing::InTime,
                std::cmp::Ordering::Equal => Timing::Uncertain,
                std::cmp::Ordering::Greater => Timing::After,
            }
        }
    }
}

/// The deployment the calendar is counting: what the company signed, kept
/// as signed so the dates charged are the dates shown at departure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signed {
    /// The deployment's serial ([`crate::deployment::Deployment::serial`]).
    pub serial: u32,
    pub job: Job,
    /// A flown mission has settled, so a listed start has been reached.
    pub on_station: bool,
    /// The deployment's time has been charged in full: a generated
    /// mission's month, or an authored contract's end.
    pub charged: bool,
}

/// The career's date and what has already been charged to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    date: Date,
    precision: Precision,
    /// The day a month's step keeps where the month has it.
    anchor_day: u8,
    signed: Option<Signed>,
}

impl Calendar {
    /// A known day.
    #[must_use]
    pub fn known(date: Date) -> Self {
        Self {
            date,
            precision: Precision::Day,
            anchor_day: date.day,
            signed: None,
        }
    }

    /// An estimated month. An impossible month is read as January.
    #[must_use]
    pub fn estimated(year: i32, month: u8) -> Self {
        let month = if (1..=12).contains(&month) { month } else { 1 };
        Self {
            date: Date {
                year,
                month,
                day: 1,
            },
            precision: Precision::Month,
            anchor_day: 1,
            signed: None,
        }
    }

    /// A year with nothing more on record.
    #[must_use]
    pub fn year_only(year: i32) -> Self {
        Self {
            precision: Precision::Year,
            ..Self::estimated(year, 1)
        }
    }

    #[must_use]
    pub fn stamp(&self) -> Stamp {
        Stamp {
            date: self.date,
            precision: self.precision,
        }
    }

    /// The deployment being counted, if one has been signed.
    #[must_use]
    pub fn signed(&self) -> Option<Signed> {
        self.signed
    }

    /// The day a month's step keeps, for the save.
    #[must_use]
    pub fn anchor_day(&self) -> u8 {
        self.anchor_day
    }

    /// A calendar from stored fields, refused where they name no date.
    #[must_use]
    pub fn from_fields(
        date: Date,
        precision: Precision,
        anchor_day: u8,
        signed: Option<Signed>,
    ) -> Option<Self> {
        let date = Date::new(date.year, date.month, date.day)?;
        if !(1..=31).contains(&anchor_day) || (precision != Precision::Day && date.day != 1) {
            return None;
        }
        if let Some(Signed {
            job: Job::Authored(window),
            ..
        }) = signed
        {
            let begin = Date::new(window.begin.year, window.begin.month, window.begin.day)?;
            let end = Date::new(window.end.year, window.end.month, window.end.day)?;
            if end < begin {
                return None;
            }
        }
        Some(Self {
            date,
            precision,
            anchor_day,
            signed,
        })
    }

    /// **The company commits to deployment `serial`**, which takes `job`.
    /// Signing the deployment already signed changes nothing, so what was
    /// charged to it stays charged.
    pub fn sign(&mut self, serial: u32, job: Job) {
        if self.signed.is_none_or(|signed| signed.serial != serial) {
            self.signed = Some(Signed {
                serial,
                job,
                on_station: false,
                charged: false,
            });
        }
    }

    fn step_month(&self) -> Stamp {
        Stamp {
            date: self.date.next_month(self.anchor_day),
            precision: self.precision,
        }
    }

    /// Where a date would stand after reaching `target`, never earlier than
    /// it stands now. A known day reached in an estimated month replaces the
    /// estimate, because the contract's own date is the better evidence.
    fn reached(&self, target: Date) -> Stamp {
        let later = match self.precision {
            Precision::Day => target > self.date,
            Precision::Month => target.month_key() >= self.date.month_key(),
            Precision::Year => target.year >= self.date.year,
        };
        if later {
            Stamp {
                date: target,
                precision: Precision::Day,
            }
        } else {
            self.stamp()
        }
    }

    /// When `job` would start and end if the company took it now. Nothing is
    /// changed; the settlement uses the same answer.
    #[must_use]
    pub fn project(&self, job: Job) -> Projection {
        let now = self.stamp();
        match job {
            Job::Generated => Projection {
                now,
                starts: None,
                wait: None,
                started: false,
                returns: Some(self.step_month()),
            },
            Job::Undated => Projection {
                now,
                starts: None,
                wait: None,
                started: false,
                returns: None,
            },
            Job::Authored(window) => {
                let ahead = match self.precision {
                    Precision::Day => window.begin > self.date,
                    Precision::Month | Precision::Year => {
                        window.begin.month_key() > self.date.month_key()
                    }
                };
                let wait = ahead.then(|| match self.precision {
                    Precision::Day => Wait::Days(self.date.days_until(window.begin)),
                    Precision::Month | Precision::Year => {
                        Wait::Months(self.date.months_until(window.begin))
                    }
                });
                let started = match self.precision {
                    Precision::Day => window.begin < self.date,
                    Precision::Month | Precision::Year => {
                        window.begin.month_key() < self.date.month_key()
                    }
                };
                Projection {
                    now,
                    starts: Some(window.begin),
                    wait,
                    started,
                    returns: Some(self.reached(window.end)),
                }
            }
        }
    }

    /// Take a date a contract gave: where it moved, its day is the day the
    /// career keeps from here. A month's step keeps the old one instead.
    fn reach(&mut self, stamp: Stamp) {
        if stamp != self.stamp() && stamp.precision == Precision::Day {
            self.anchor_day = stamp.date.day;
        }
        self.date = stamp.date;
        self.precision = stamp.precision;
    }

    /// **A flown mission of deployment `serial` has settled.** A generated
    /// mission charges its one month; an authored contract reaches its
    /// listed start. Each happens once a deployment, so a repeated callback
    /// and a save reopened between settlement and debrief change nothing,
    /// and a deployment nobody signed charges nothing. Returns whether the
    /// date moved.
    pub fn settle_flown(&mut self, serial: u32) -> bool {
        let before = self.stamp();
        let Some(mut signed) = self.signed.filter(|signed| signed.serial == serial) else {
            return false;
        };
        match signed.job {
            Job::Generated if !signed.charged => {
                self.date = self.step_month().date;
                signed.charged = true;
            }
            Job::Authored(window) if !signed.on_station && !signed.charged => {
                let next = self.reached(window.begin);
                self.reach(next);
            }
            _ => {}
        }
        signed.on_station = true;
        self.signed = Some(signed);
        self.stamp() != before
    }

    /// **Deployment `serial` is over**, with at least one flown result: an
    /// authored contract reaches its listed end, once. A generated mission
    /// has already been charged at its settlement. A deployment that was
    /// never flown charges nothing.
    pub fn complete(&mut self, serial: u32) -> bool {
        let before = self.stamp();
        let Some(mut signed) = self.signed.filter(|signed| signed.serial == serial) else {
            return false;
        };
        if let Job::Authored(window) = signed.job
            && signed.on_station
            && !signed.charged
        {
            let next = self.reached(window.end);
            self.reach(next);
        }
        if signed.on_station {
            signed.charged = true;
        }
        self.signed = Some(signed);
        self.stamp() != before
    }

    /// Move an estimate forward to a month, where the calendar has no known
    /// day and stands before it. The linear campaign's contracts carry no
    /// dates of their own; this follows the dated contract that flies the
    /// same scene.
    pub fn estimate_forward(&mut self, year: i32, month: u8) {
        let ahead = match self.precision {
            Precision::Day => false,
            Precision::Month => (year, month) > self.date.month_key(),
            Precision::Year => year >= self.date.year,
        };
        if ahead && (1..=12).contains(&month) {
            self.date = Date {
                year,
                month,
                day: 1,
            };
            self.precision = Precision::Month;
            self.anchor_day = 1;
        }
    }
}

/// The opening date of a career, or of one saved before the calendar: the
/// earliest listed start among the offers it can see, as an estimated month,
/// or failing that the contract's own listed start, or failing that the year
/// its definition declares and no month.
#[must_use]
pub fn opening(year: i32, offer_starts: &[Date], current: Option<Window>) -> Calendar {
    if let Some(first) = offer_starts.iter().min() {
        Calendar::estimated(first.year, first.month)
    } else if let Some(window) = current {
        Calendar::estimated(window.begin.year, window.begin.month)
    } else {
        Calendar::year_only(year)
    }
}

fn month_of(word: &str) -> Option<u8> {
    let word = word.trim_end_matches('.');
    if word.len() < 3 || !word.is_ascii() {
        return None;
    }
    let mut matches = MONTHS.iter().enumerate().filter(|(_, name)| {
        name.len() >= word.len() && name[..word.len()].eq_ignore_ascii_case(word)
    });
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index as u8 + 1)
}

/// `August 1, 3044`, with the month in full or shortened (`Sept 5, 3046`).
fn authored_date(value: &str) -> Option<Date> {
    let mut words = value.split_whitespace();
    let month = month_of(words.next()?)?;
    let day = words.next()?.strip_suffix(',')?.parse().ok()?;
    let year = words.next()?.parse().ok()?;
    if words.next().is_some() {
        return None;
    }
    Date::new(year, month, day)
}

/// **A contract's verified work period**, from its body as authored.
///
/// Only the two fields of the *ComStar contract evaluation* count: a line
/// that is `Begin Date:` or `End Date:`, a tab run and a date, after the
/// evaluation's own heading. A date anywhere else in the text (a journal, a
/// sentence of the offer) is prose and is never read. Both fields must be
/// there once, both must be real dates, and the end must not come before the
/// start; otherwise the contract has no dates on record.
#[must_use]
pub fn window(body: &str) -> Option<Window> {
    let mut in_evaluation = false;
    let (mut begin, mut end) = (None, None);
    for line in body.split("\\n") {
        let line: String = line.replace(['\r', '\n'], " ");
        let fields: Vec<&str> = line
            .split("\\t")
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        match fields.as_slice() {
            [heading] if heading.eq_ignore_ascii_case("COMSTAR CONTRACT EVALUATION") => {
                in_evaluation = true;
            }
            [label, value] if in_evaluation => {
                let slot = if label.eq_ignore_ascii_case("Begin Date:") {
                    &mut begin
                } else if label.eq_ignore_ascii_case("End Date:") {
                    &mut end
                } else {
                    continue;
                };
                if slot.is_some() {
                    return None;
                }
                *slot = Some(authored_date(value)?);
            }
            _ => {}
        }
    }
    let (begin, end) = (begin?, end?);
    (end >= begin).then_some(Window { begin, end })
}

/// One audited row: a definition, the scene it launches, and its period as
/// `(year, month, day)` twice.
pub type Audited = (&'static str, &'static str, (i32, u8, u8), (i32, u8, u8));

/// **The dated definitions of the Titanium archive**, audited on
/// 2026-12-16 (`docs/behavior/campaign-calendar.md`): every definition whose
/// body carries the evaluation's two date fields, with the scene its header
/// names. `mercs-shell`'s `calendar_table` test reads the archive and holds
/// this table to it, both ways.
///
/// The career reads a contract's dates from its own text ([`window`]), so
/// another edition's or an add-on's dates are its own. This table serves
/// the linear campaign, whose definitions carry no dates, and the audit.
pub const AUDITED: [Audited; 29] = [
    ("bet1cam1", "bet1scn1", (3044, 8, 1), (3044, 12, 15)),
    ("betvcam1", "bet1scn1", (3044, 8, 1), (3044, 12, 15)),
    ("gra1cam1", "gra1scn1", (3048, 4, 1), (3048, 10, 10)),
    ("iva1cam1", "iva1scn1", (3046, 6, 1), (3046, 11, 1)),
    ("lut1cam1", "lut1scn1", (3052, 1, 15), (3052, 6, 15)),
    ("mas1cam1", "big1scn1", (3045, 3, 1), (3045, 5, 1)),
    ("mas2cam1", "sur1scn1", (3045, 6, 1), (3045, 11, 20)),
    ("mas3cam1", "rec1scn1", (3046, 6, 1), (3046, 9, 5)),
    ("mas4cam1", "rog1scn1", (3047, 2, 1), (3047, 3, 1)),
    ("mas5cam1", "rev1scn1", (3048, 11, 1), (3048, 12, 1)),
    ("mas6cam1", "dom1scn1", (3049, 5, 1), (3049, 6, 1)),
    ("mas7cam1", "wou1scn1", (3051, 1, 1), (3051, 3, 1)),
    ("mas8cam1", "buz1scn1", (3051, 9, 1), (3051, 12, 15)),
    ("masacam1", "rec2scn1", (3045, 5, 1), (3045, 6, 1)),
    ("masbcam1", "dou1scn1", (3045, 12, 1), (3046, 1, 31)),
    ("masccam1", "myb1scn1", (3046, 12, 1), (3047, 1, 15)),
    ("masdcam1", "med1scn1", (3047, 8, 1), (3047, 9, 1)),
    ("masecam1", "mou1scn1", (3049, 3, 1), (3049, 4, 15)),
    ("masfcam1", "ran0scn1", (3049, 9, 1), (3049, 10, 15)),
    ("masgcam1", "dow2scn1", (3051, 5, 1), (3051, 7, 1)),
    ("mcc1cam1", "mcc1scn1", (3045, 6, 1), (3045, 10, 15)),
    ("out1cam1", "out1scn1", (3051, 8, 1), (3051, 12, 15)),
    ("ranvcam1", "ran0scn1", (3049, 9, 1), (3049, 10, 15)),
    ("sig1cam1", "sig1scn1", (3049, 9, 1), (3050, 2, 15)),
    ("sol1cam1", "sol1scn1", (3049, 1, 1), (3049, 4, 15)),
    ("spa1cam1", "spa1scn1", (3047, 3, 1), (3047, 8, 15)),
    ("tra1cam1", "tra1scn1", (3044, 6, 1), (3044, 7, 15)),
    ("trawcam1", "tra1scn1", (3044, 12, 1), (3045, 1, 15)),
    ("wol1cam1", "wol1scn1", (3050, 10, 1), (3050, 12, 31)),
];

/// The earliest listed start among the audited contracts that fly `scene`,
/// as a year and a month, for the linear campaign's estimate. A generated
/// mission's shared scene names no contract and has none.
#[must_use]
pub fn scene_start(scene: &str) -> Option<(i32, u8)> {
    AUDITED
        .iter()
        .filter(|row| row.1.eq_ignore_ascii_case(scene) && !row.1.eq_ignore_ascii_case("ran0scn1"))
        .map(|row| (row.2.0, row.2.1))
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).expect("a real date")
    }

    fn window_of(begin: (i32, u8, u8), end: (i32, u8, u8)) -> Window {
        Window {
            begin: date(begin.0, begin.1, begin.2),
            end: date(end.0, end.1, end.2),
        }
    }

    const BET1: &str = "\\l\\cDRACONIS COMBINE COUNTER-INSURGENCY CAMPAIGN\\n\n\\n\n\\tThe Draconis Combine is looking for a few fresh faces. The ideal candidate begins on June 9, 3040.\\n\n\\n\nCOMSTAR CONTRACT EVALUATION\\n\n\\tWorld:\\t\\t\\tGaledon V\\n\n\\tBegin Date:\\t\\tAugust 1, 3044\\n\n\\tEnd Date:\\t\\tDecember 15, 3044\\n\n\\tMaximum Pay:\\t1,500,000 C-Bills plus bounty and bonus.\\n\n";

    #[test]
    fn a_contracts_period_is_its_evaluations_two_fields_and_nothing_else() {
        assert_eq!(window(BET1), Some(window_of((3044, 8, 1), (3044, 12, 15))));
        // The archive writes September as "Sept" once (MAS3CAM1).
        let sept = BET1.replace("December 15, 3044", "Sept 5, 3046");
        assert_eq!(window(&sept).map(|w| w.end), Some(date(3046, 9, 5)));
        // A date in the offer's prose is not a field.
        let prose =
            "\\tBegin Date: sometime after August 1, 3044.\\n\\tThe job ends December 15, 3044\\n";
        assert_eq!(window(prose), None);
        // The fields count only under the evaluation's heading.
        let unheaded = BET1.replace("COMSTAR CONTRACT EVALUATION", "JOURNAL");
        assert_eq!(window(&unheaded), None);
        // One field alone, a date that does not exist, an end before the
        // start, and a field given twice are all "no dates on record".
        assert_eq!(window(&BET1.replace("End Date:", "Finish:")), None);
        assert_eq!(window(&BET1.replace("August 1,", "February 30,")), None);
        assert_eq!(
            window(&BET1.replace("December 15, 3044", "July 1, 3044")),
            None
        );
        assert_eq!(
            window(&format!("{BET1}\\tEnd Date:\\t\\tJuly 1, 3045\\n")),
            None
        );
        // A translated label is not guessed at.
        assert_eq!(window(&BET1.replace("Begin Date:", "Anfangsdatum:")), None);
        assert_eq!(window("\\cPlace Holder\\n\n\\n\nPlace Holder\\n\n"), None);
    }

    #[test]
    fn month_names_are_read_in_full_or_by_an_unambiguous_start() {
        assert_eq!(month_of("September"), Some(9));
        assert_eq!(month_of("Sept"), Some(9));
        assert_eq!(month_of("sep."), Some(9));
        assert_eq!(month_of("Ju"), None, "too short");
        assert_eq!(month_of("Jun"), Some(6));
        assert_eq!(month_of("Mar"), Some(3));
        assert_eq!(month_of("Ma"), None);
        assert_eq!(month_of("Smarch"), None);
    }

    #[test]
    fn a_month_keeps_the_day_and_clamps_to_both_february_lengths() {
        assert!(is_leap(3044) && is_leap(3048) && !is_leap(3045) && !is_leap(3100));
        assert_eq!(date(3044, 7, 15).next_month(15), date(3044, 8, 15));
        assert_eq!(date(3044, 1, 31).next_month(31), date(3044, 2, 29));
        assert_eq!(date(3045, 1, 31).next_month(31), date(3045, 2, 28));
        assert_eq!(date(3045, 2, 28).next_month(31), date(3045, 3, 31));
        assert_eq!(date(3045, 3, 31).next_month(31), date(3045, 4, 30));
        assert_eq!(date(3044, 12, 15).next_month(15), date(3045, 1, 15));
        assert_eq!(Date::new(3045, 2, 29), None);
        assert_eq!(Date::new(3044, 13, 1), None);
        assert_eq!(date(3044, 7, 15).days_until(date(3044, 8, 1)), 17);
        assert_eq!(date(3044, 12, 15).days_until(date(3045, 1, 15)), 31);
        assert_eq!(date(3044, 8, 1).days_until(date(3044, 7, 15)), 0);
    }

    /// The plan's example: 15 July 3044, a generated job and a 1 August
    /// start. Back on 15 August, after the start.
    #[test]
    fn a_generated_job_returns_one_month_on_and_is_set_against_a_start() {
        let calendar = Calendar::known(date(3044, 7, 15));
        let projection = calendar.project(Job::Generated);
        let returns = projection.returns.expect("a generated job has a return");
        assert_eq!(returns.label(), "15 August 3044");
        assert_eq!(timing(returns, date(3044, 8, 1)), Timing::After);
        // A safe gap, and the equal boundary: back on the day it starts.
        assert_eq!(timing(returns, date(3044, 9, 1)), Timing::InTime);
        assert_eq!(timing(returns, date(3044, 8, 15)), Timing::InTime);
        assert_eq!(timing(returns, date(3044, 8, 14)), Timing::After);
        // Projecting changes nothing.
        assert_eq!(calendar.stamp().label(), "15 July 3044");
    }

    /// Sign, fly and settle one generated mission of deployment `serial`.
    fn fly_generated(calendar: &mut Calendar, serial: u32) -> bool {
        calendar.sign(serial, Job::Generated);
        calendar.settle_flown(serial)
    }

    #[test]
    fn a_flown_generated_mission_is_charged_once_a_deployment() {
        let mut calendar = Calendar::known(date(3044, 7, 15));
        // Signing takes no time, and neither does a deployment not flown.
        calendar.sign(4, Job::Generated);
        assert!(!calendar.complete(4));
        assert_eq!(calendar.stamp().date, date(3044, 7, 15));
        assert!(calendar.settle_flown(4));
        assert_eq!(calendar.stamp().date, date(3044, 8, 15));
        // The same result again: a repeated callback, a reopened debrief,
        // the departure signed twice.
        calendar.sign(4, Job::Generated);
        assert!(!calendar.settle_flown(4));
        assert!(!calendar.complete(4));
        assert_eq!(calendar.stamp().date, date(3044, 8, 15));
        // A result for a deployment nobody signed charges nothing.
        assert!(!calendar.settle_flown(9));
        // The next deployment's mission is another month.
        assert!(fly_generated(&mut calendar, 5));
        assert_eq!(calendar.stamp().date, date(3044, 9, 15));
    }

    #[test]
    fn months_step_through_new_year_and_february_keeping_the_day() {
        let mut calendar = Calendar::known(date(3044, 12, 31));
        fly_generated(&mut calendar, 1);
        assert_eq!(calendar.stamp().date, date(3045, 1, 31));
        fly_generated(&mut calendar, 2);
        assert_eq!(calendar.stamp().date, date(3045, 2, 28));
        fly_generated(&mut calendar, 3);
        assert_eq!(calendar.stamp().date, date(3045, 3, 31), "the day is kept");
        let mut leap = Calendar::known(date(3048, 1, 31));
        fly_generated(&mut leap, 1);
        assert_eq!(leap.stamp().date, date(3048, 2, 29));
    }

    #[test]
    fn an_estimated_month_stays_an_estimate_through_generated_missions() {
        let mut calendar = Calendar::estimated(3044, 6);
        // A screen writes the month plainly; the model keeps it an estimate.
        assert_eq!(calendar.stamp().label(), "June 3044");
        fly_generated(&mut calendar, 1);
        assert_eq!(calendar.stamp().label(), "July 3044");
        assert_eq!(calendar.stamp().precision, Precision::Month);
        let returns = calendar.project(Job::Generated).returns.unwrap();
        assert_eq!(returns.label(), "August 3044");
        assert_eq!(returns.precision, Precision::Month);
        assert_eq!(timing(returns, date(3044, 8, 1)), Timing::Uncertain);
        assert_eq!(timing(returns, date(3044, 9, 1)), Timing::InTime);
        assert_eq!(timing(returns, date(3044, 7, 20)), Timing::After);
        let mut year = Calendar::year_only(3039);
        assert_eq!(year.stamp().label(), "3039 (month not on record)");
        for serial in 1..=12 {
            fly_generated(&mut year, serial);
        }
        assert_eq!(year.stamp().label(), "3040 (month not on record)");
    }

    #[test]
    fn an_authored_contract_waits_for_its_start_and_ends_on_its_end_once() {
        let tra1 = Job::Authored(window_of((3044, 6, 1), (3044, 7, 15)));
        let betv = Job::Authored(window_of((3044, 8, 1), (3044, 12, 15)));
        let mut calendar = Calendar::estimated(3044, 6);
        let projection = calendar.project(tra1);
        assert_eq!(projection.wait, None, "it starts this month");
        assert!(!projection.started);
        assert_eq!(projection.returns.unwrap().label(), "15 July 3044");
        // Signed and not flown, then cancelled: no time has passed.
        calendar.sign(1, tra1);
        assert!(!calendar.complete(1));
        assert_eq!(calendar.stamp().label(), "June 3044");
        // The first flown mission reaches the start, later ones nothing.
        calendar.sign(2, tra1);
        calendar.settle_flown(2);
        calendar.settle_flown(2);
        assert_eq!(calendar.stamp().label(), "1 June 3044");
        // The deployment's end applies the end date, once.
        assert!(calendar.complete(2));
        assert!(!calendar.complete(2));
        assert!(!calendar.settle_flown(2), "a late callback is nothing");
        assert_eq!(calendar.stamp().label(), "15 July 3044");
        let projection = calendar.project(betv);
        assert_eq!(projection.starts, Some(date(3044, 8, 1)));
        assert_eq!(projection.wait, Some(Wait::Days(17)));
        assert_eq!(projection.returns.unwrap().label(), "15 December 3044");
        // A contract whose dates are behind the company moves nothing back.
        let mut late = Calendar::known(date(3046, 3, 9));
        let projection = late.project(tra1);
        assert!(projection.started && projection.wait.is_none());
        assert_eq!(projection.returns.unwrap().label(), "9 March 3046");
        late.sign(7, tra1);
        late.settle_flown(7);
        late.complete(7);
        assert_eq!(late.stamp().label(), "9 March 3046");
        // No dates on record: nothing to project, nothing charged.
        assert_eq!(late.project(Job::Undated).returns, None);
        late.sign(8, Job::Undated);
        assert!(!late.settle_flown(8) && !late.complete(8));
    }

    #[test]
    fn a_year_rollover_inside_a_story_is_one_end_date() {
        let traw = Job::Authored(window_of((3044, 12, 1), (3045, 1, 15)));
        let mut calendar = Calendar::known(date(3044, 11, 2));
        assert_eq!(calendar.project(traw).wait, Some(Wait::Days(29)));
        calendar.sign(3, traw);
        calendar.settle_flown(3);
        assert_eq!(calendar.stamp().label(), "1 December 3044");
        calendar.complete(3);
        assert_eq!(calendar.stamp().label(), "15 January 3045");
        // The day kept from here is the end date's.
        fly_generated(&mut calendar, 4);
        assert_eq!(calendar.stamp().label(), "15 February 3045");
    }

    #[test]
    fn a_career_opens_on_its_earliest_listed_start_as_an_estimate() {
        let starts = [date(3044, 8, 1), date(3044, 6, 1)];
        assert_eq!(opening(3044, &starts, None).stamp().label(), "June 3044");
        assert_eq!(
            opening(3044, &starts, None).stamp().precision,
            Precision::Month
        );
        let current = window_of((3045, 6, 1), (3045, 10, 15));
        assert_eq!(
            opening(3045, &[], Some(current)).stamp().label(),
            "June 3045"
        );
        assert_eq!(
            opening(3039, &[], None).stamp().label(),
            "3039 (month not on record)"
        );
    }

    #[test]
    fn the_linear_estimate_only_moves_an_estimate_forward() {
        assert_eq!(scene_start("TRA1SCN1"), Some((3044, 6)));
        assert_eq!(scene_start("bet1scn1"), Some((3044, 8)));
        assert_eq!(scene_start("lut1scn1"), Some((3052, 1)));
        assert_eq!(scene_start("tra2scn1"), None);
        assert_eq!(scene_start("ran0scn1"), None);
        let mut calendar = Calendar::year_only(3039);
        calendar.estimate_forward(3044, 6);
        assert_eq!(calendar.stamp().label(), "June 3044");
        calendar.estimate_forward(3044, 6);
        calendar.estimate_forward(3043, 1);
        assert_eq!(calendar.stamp().label(), "June 3044");
        let mut known = Calendar::known(date(3044, 7, 15));
        known.estimate_forward(3050, 1);
        assert_eq!(known.stamp().label(), "15 July 3044");
    }

    #[test]
    fn stored_fields_round_trip_and_refuse_what_names_no_date() {
        let mut calendar = Calendar::known(date(3045, 1, 31));
        fly_generated(&mut calendar, 9);
        let stamp = calendar.stamp();
        assert_eq!(calendar.anchor_day(), 31);
        assert_eq!(
            Calendar::from_fields(stamp.date, stamp.precision, 31, calendar.signed()),
            Some(calendar)
        );
        let bad = Date {
            year: 3045,
            month: 2,
            day: 30,
        };
        assert_eq!(Calendar::from_fields(bad, Precision::Day, 30, None), None);
        assert_eq!(
            Calendar::from_fields(stamp.date, stamp.precision, 0, None),
            None
        );
        let mid = Date {
            year: 3045,
            month: 2,
            day: 9,
        };
        assert_eq!(Calendar::from_fields(mid, Precision::Month, 1, None), None);
        let backwards = Signed {
            serial: 1,
            job: Job::Authored(Window {
                begin: date(3045, 6, 1),
                end: date(3045, 5, 1),
            }),
            on_station: false,
            charged: false,
        };
        assert_eq!(
            Calendar::from_fields(stamp.date, stamp.precision, 31, Some(backwards)),
            None
        );
    }
}
