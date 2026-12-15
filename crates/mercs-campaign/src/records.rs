//! Optional presentation records, outside the recovered campaign rules.
//! Contract: docs/behavior/campaign-records.md.
use crate::career::{Contract, Identity};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CareerRecords {
    /// False for saves made before records existed. Never infer past totals.
    pub from_founding: bool,
    pub founding: Option<Founding>,
    pub missions_flown: u32,
    pub contracts_completed: u32,
    pub repairs_charged: i64,
    /// Includes former and lost crew; identities are never reused.
    pub pilots: Vec<PilotRecord>,
    pub dispatches: Vec<Dispatch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Founding {
    pub definition: String,
    pub year: i32,
    /// Authored labels only; absence is shown as unknown.
    pub place: Option<String>,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PilotStats {
    pub missions_flown: u32,
    pub kills: u32,
    pub ejections: u32,
    /// Reports received, so missing runtime facts do not masquerade as zero.
    pub kill_reports: u32,
    pub ejection_reports: u32,
    pub repairs_charged: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PilotRecord {
    pub identity: Identity,
    pub name: String,
    pub stats: PilotStats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatch {
    pub definition: String,
    pub campaign_year: i32,
    pub faction: String,
    pub news: String,
    pub body: String,
    pub read: bool,
}

/// Facts for one flown pilot, not input to settlement or simulation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PilotReport {
    pub identity: Identity,
    pub kills: Option<u32>,
    pub ejected: Option<bool>,
}

impl CareerRecords {
    pub fn pilot_mut(&mut self, identity: Identity, name: &str) -> &mut PilotStats {
        let index = self
            .pilots
            .iter()
            .position(|p| p.identity == identity)
            .unwrap_or_else(|| {
                self.pilots.push(PilotRecord {
                    identity,
                    name: name.into(),
                    stats: Default::default(),
                });
                self.pilots.len() - 1
            });
        &mut self.pilots[index].stats
    }

    pub fn pilot(&self, identity: Identity) -> Option<&PilotStats> {
        self.pilots
            .iter()
            .find(|p| p.identity == identity)
            .map(|p| &p.stats)
    }
}

/// The archive's campaign text as a screen shows it. The authored text
/// carries its escapes literally: `\n` for a line end, `\t` for a tab,
/// `\c` (sometimes doubled) for a centred line, `\p` for the player's
/// name, and hard breaks near eighty columns inside a paragraph. A run of
/// two or more line ends is a paragraph; one is a space; a tab is four
/// spaces; the centring, large-face and page-break marks are dropped; the
/// name is filled in. A screen that lays the text out reads
/// [`crate::authored`] instead.
#[must_use]
pub fn authored_text(raw: &str, player: &str) -> String {
    let unescaped = raw
        .replace("\\\\c", "")
        .replace("\\c", "")
        .replace("\\l", "")
        .replace("\\s", "\\n\\n")
        .replace("\\p", player)
        .replace("\\t", "    ")
        .replace("\\n", "\n")
        .replace('\r', "");
    let mut out = String::new();
    let mut blank_run = 0usize;
    for line in unescaped.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            blank_run += 1;
            continue;
        }
        if !out.is_empty() {
            if blank_run > 0 {
                out.push('\n');
            } else {
                out.push(' ');
            }
        }
        blank_run = 0;
        out.push_str(line);
    }
    out
}

/// Exact internal NEWS and CTNT fields in Titanium, after layout escapes.
/// Test the text, not the mission ID: other editions may supply real copy.
pub fn dispatch_placeholder(text: &str) -> bool {
    matches!(
        text.trim(),
        "How are you reading this? I shouldn't be read! Ack!!! I'm a bug!! Bzzzz."
            | "None, why are you reading this?! Oops! Bug! Report me! Bzzzzzzzzz."
    ) || text.split_whitespace().eq(
        "The undersigned will bequeath his/her soul to Jack Mamais to become lead programmer of any game created by Jack Mamais.".split_whitespace()
    )
}

impl Dispatch {
    /// Saved and newly delivered mail use the same flattened fields.
    /// Only drop a record if removing placeholders leaves no correspondence.
    pub(crate) fn cleaned(mut self) -> Option<Self> {
        let news = dispatch_placeholder(&self.news);
        let body = dispatch_placeholder(&self.body);
        if news {
            self.news.clear();
        }
        if body {
            self.body.clear();
        }
        if (news || body) && self.news.trim().is_empty() && self.body.trim().is_empty() {
            return None;
        }
        Some(self)
    }
}

pub fn push_dispatch(dispatches: &mut Vec<Dispatch>, contract: &Contract, player: &str) {
    if dispatches
        .last()
        .is_some_and(|d| d.definition.eq_ignore_ascii_case(&contract.definition))
    {
        return;
    }
    dispatches.extend(
        Dispatch {
            definition: contract.definition.clone(),
            campaign_year: contract.campaign_year,
            faction: contract.presentation_names[4].clone(),
            news: authored_text(&contract.news_text, player),
            body: authored_text(&contract.body_text, player),
            read: false,
        }
        .cleaned(),
    );
}
