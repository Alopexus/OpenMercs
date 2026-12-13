//! **Each mission's weather, as its records decide it** (N17 of
//! `docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md`; ADR 0047): the modern sky's
//! (`MERCS_SKY=modern`) weather, inferred from what a mission's own records
//! carry, never invented where they are silent. The rules are written in
//! `docs/world-assets/sky-weather.md` with the field each reads; this module
//! is those rules ([`infer`]) and the committed table they generate
//! ([`TABLE`], `data/sky-weather.csv`), which the client reads.
//!
//! **The table is generated, not hand-written.** The archive-backed census
//! `sky_weather_census` (in the client, which assembles each mission's
//! dome) reads every scene's inputs ([`Inputs`]), runs [`infer`] and writes
//! the table (`MERCS_WEATHER_OUT`); without that lever it checks the
//! committed table is what the records and the rules make today. A row
//! names the rule behind each value in its `reasons`.
//!
//! **What is the data's, and what is expression.** What falls (rain or
//! snow) is the mission's `WTHR` record, which both original builds read;
//! the cloud cover is the dome's own cloud sheet; the air's haze is the
//! record's fog colour and distance; day, dusk and night are its authored
//! lights and fill. How heavy the deck looks when it rains, how far the
//! haze pales the sky, the layers above the dome's sheet: those are the
//! modern sky's expression of the data, and named as such in each rule.

/// The table, as committed.
pub const TABLE: &str = include_str!("../data/sky-weather.csv");

/// The table's header, its columns in order.
pub const HEADER: &str = "scene,light,air,fall,fall_rate,low,middle,high,deck,haze,\
wind,night_clouds,reasons";

/// **What falls**, from the mission's `WTHR` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fall {
    None,
    Rain,
    Snow,
    /// Kind 2 falling in a dark, warm colour: ash or dust, not snow.
    Ash,
}

impl Fall {
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Rain => "rain",
            Self::Snow => "snow",
            Self::Ash => "ash",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "none" => Self::None,
            "rain" => Self::Rain,
            "snow" => Self::Snow,
            "ash" => Self::Ash,
            _ => return None,
        })
    }

    /// The shader's index: 0 nothing, 1 rain, 2 snow, 3 ash.
    #[must_use]
    pub fn index(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Rain => 1,
            Self::Snow => 2,
            Self::Ash => 3,
        }
    }
}

/// **A mission's weather**, as the modern sky draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub scene: String,
    /// `day`, `dusk` or `night`.
    pub light: String,
    /// The air: `clear`, `haze`, `dust`, `mist`, `smoke` or `whiteout`.
    pub air: String,
    pub fall: Fall,
    /// How thick it falls, `0..=1`.
    pub fall_rate: f32,
    /// The three layers' covers, `0..=1`: the low one at the dome's own
    /// cloud sheet, the two above it the modern sky's.
    pub low: f32,
    pub middle: f32,
    pub high: f32,
    /// How dark the deck's base is, `0..=1` (the shader's storm term).
    pub deck: f32,
    /// How far the sky's colours are drawn toward the horizon's, `0..=1`.
    pub haze: f32,
    /// The authored cloud drift, metres a second at the sheet's height
    /// (the original's own scroll); `0` where none is authored.
    pub wind: f32,
    /// The least linear light a night's clouds take, from the dome's own
    /// cloud sheet as the original draws it unlit; `0` where not a night.
    pub night_clouds: f32,
    /// The rule behind each value, `;` between.
    pub reasons: String,
}

impl Row {
    /// The row as a line of the table.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "{},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.1},{:.4},\"{}\"",
            self.scene,
            self.light,
            self.air,
            self.fall.word(),
            self.fall_rate,
            self.low,
            self.middle,
            self.high,
            self.deck,
            self.haze,
            self.wind,
            self.night_clouds,
            self.reasons.replace('"', "'"),
        )
    }

    fn parse(line: &str) -> Option<Self> {
        let (head, reasons) = line.split_once(",\"")?;
        let reasons = reasons.strip_suffix('"')?.to_owned();
        let f: Vec<&str> = head.split(',').collect();
        if f.len() != 12 {
            return None;
        }
        let n = |i: usize| f[i].trim().parse::<f32>().ok();
        Some(Self {
            scene: f[0].to_owned(),
            light: f[1].to_owned(),
            air: f[2].to_owned(),
            fall: Fall::from_word(f[3])?,
            fall_rate: n(4)?,
            low: n(5)?,
            middle: n(6)?,
            high: n(7)?,
            deck: n(8)?,
            haze: n(9)?,
            wind: n(10)?,
            night_clouds: n(11)?,
            reasons,
        })
    }
}

/// **The committed table's rows**; a malformed line is left out (the
/// table's test refuses one).
#[must_use]
pub fn rows() -> Vec<Row> {
    TABLE
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .filter_map(Row::parse)
        .collect()
}

/// **One scene's row**, or `None` for a scene the table does not hold.
#[must_use]
pub fn for_scene(scene: &str) -> Option<Row> {
    rows()
        .into_iter()
        .find(|row| row.scene.eq_ignore_ascii_case(scene))
}

/// **The spires' haze, lightened by map** (wave 5, S9; the owner's Q6,
/// 2026-10-15: "Yes please."), as committed: authored, not generated. A
/// row's `clearing` is the share of the paling the distant spires are spared,
/// `0..=1`: both the air's (toward the sky's horizon colour) and the fog's
/// through the sky's layer are multiplied by `1 - clearing`, so the spires
/// sit near the lightness of the original's painted mountains on that map.
/// A scene with no row is drawn as before (0).
pub const SPIRE_HAZE: &str = include_str!("../data/sky-spire-haze.csv");

/// The spire haze table's header.
pub const SPIRE_HAZE_HEADER: &str = "scene,clearing,reasons";

/// **One row of the spire haze table**: the scene, its clearing and why.
#[derive(Debug, Clone, PartialEq)]
pub struct SpireHaze {
    pub scene: String,
    pub clearing: f32,
    pub reasons: String,
}

/// **The spire haze table's rows**; a malformed line is left out (the
/// table's test refuses one).
#[must_use]
pub fn spire_haze_rows() -> Vec<SpireHaze> {
    SPIRE_HAZE
        .lines()
        .skip(1)
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .filter_map(|line| {
            let (head, reasons) = line.split_once(",\"")?;
            let (scene, clearing) = head.split_once(',')?;
            Some(SpireHaze {
                scene: scene.trim().to_owned(),
                clearing: clearing.trim().parse().ok()?,
                reasons: reasons.strip_suffix('"')?.to_owned(),
            })
        })
        .collect()
}

/// **One scene's spire haze row**, or `None` where its spires are drawn as
/// N17 drew them.
#[must_use]
pub fn spire_haze(scene: &str) -> Option<SpireHaze> {
    spire_haze_rows()
        .into_iter()
        .find(|row| row.scene.eq_ignore_ascii_case(scene.trim()))
}

/// **What a mission's records carry**, as the census reads them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Inputs {
    pub scene: String,
    /// `SKYGND.PAR`'s `sky` fill.
    pub fill: Option<[u8; 3]>,
    /// Its `fog` colour and `density` fields.
    pub fog: Option<[u8; 3]>,
    pub density: Option<[f32; 3]>,
    /// Its `amb`, `wa` and `wb` colours, over 255.
    pub ambient: Option<[f32; 3]>,
    pub key: Option<[f32; 3]>,
    pub second: Option<[f32; 3]>,
    /// The dome's cloud sheet: its mean cover (alpha) and its texels' mean
    /// linear luminance where alpha covers, where one is bound.
    pub sheet_cover: Option<f32>,
    pub sheet_light: Option<f32>,
    /// The authored drift (`skyAnim` through the sheet's coordinates),
    /// metres a second at the sheet's height.
    pub drift: Option<f32>,
    /// The `WTHR` record's kind and its rate (a second a cell), where the
    /// mission's closure carries one.
    pub weather: Option<(i32, i32)>,
    /// Looping sounds named `rain` in the mission's tasks.
    pub rain_sounds: usize,
    /// The colour of what falls: its table's first entry in the mission's
    /// palette.
    pub fall_colour: Option<[u8; 3]>,
}

fn luma(c: [u8; 3]) -> f32 {
    (0.2126 * f32::from(c[0]) + 0.7152 * f32::from(c[1]) + 0.0722 * f32::from(c[2])) / 255.0
}

fn saturation(c: [u8; 3]) -> f32 {
    let top = c.iter().copied().max().unwrap_or(0);
    let bottom = c.iter().copied().min().unwrap_or(0);
    if top == 0 {
        0.0
    } else {
        f32::from(top - bottom) / f32::from(top)
    }
}

/// **The rules** (`docs/world-assets/sky-weather.md`, R1 to R8), each
/// reading only the fields it names.
#[must_use]
pub fn infer(i: &Inputs) -> Row {
    let mut reasons: Vec<String> = Vec::new();
    // R1: day, dusk or night from the authored lights and fill (the night
    // windows' rule; a warm fill the dusk maps').
    let night = match (i.ambient, i.key, i.second) {
        (Some(a), Some(k), Some(s)) => (0..3).all(|c| a[c] + k[c] + s[c] < 0.5),
        _ => false,
    };
    let dusk = !night
        && i.fill
            .is_some_and(|f| f[0] > 128 && f[0] > f[2] * 2 && saturation(f) > 0.5);
    let light = if night {
        reasons.push("light night: amb+wa+wb under half in every channel (R1)".into());
        "night"
    } else if dusk {
        reasons.push(format!(
            "light dusk: warm fill {:?} (R1)",
            i.fill.unwrap_or_default()
        ));
        "dusk"
    } else {
        reasons.push("light day (R1)".into());
        "day"
    };
    // R2: what falls, from the WTHR record (both builds read it): kind 2
    // falls slowly (5,000 units a second against kind 1's 10,000); its
    // colour in the mission's palette says snow (cool and light) or ash (warm
    // and dark).
    let (fall, fall_rate) = match i.weather {
        Some((kind, rate)) => {
            let pale = i.fall_colour.is_none_or(|c| luma(c) > 0.3 && c[2] >= c[0]);
            let fall = match (kind, pale) {
                (2, true) => Fall::Snow,
                (2, false) => Fall::Ash,
                _ => Fall::Rain,
            };
            let rate = (rate as f32 / 20.0).clamp(0.1, 1.0);
            reasons.push(format!(
                "fall {}: WTHR kind {kind}, {rate:.2} of 20 a second a cell, colour {:?} (R2){}",
                fall.word(),
                i.fall_colour.unwrap_or_default(),
                if i.rain_sounds > 0 {
                    format!("; {} rain sounds looped", i.rain_sounds)
                } else {
                    String::new()
                }
            ));
            (fall, rate)
        }
        None => (Fall::None, 0.0),
    };
    // R3: the air, from the fog's colour and the record's distance.
    let fogged = i.density.is_some_and(|d| d != [0.0; 3]) && i.fog.is_some();
    let distance = i.density.map_or(0.0, |d| d[2] * 2.0);
    let (air, haze) = match (fogged, i.fog) {
        (true, Some(c)) => {
            let l = luma(c);
            let s = saturation(c);
            let near = if distance > 0.0 {
                ((160_000.0 - distance) / 140_000.0).clamp(0.0, 1.0)
            } else {
                0.3
            };
            let air = if l > 0.8 && distance > 0.0 && distance <= 50_000.0 {
                "whiteout"
            } else if c[0] > c[1].saturating_mul(2) && l < 0.15 {
                "smoke"
            } else if s < 0.25 && l < 0.3 {
                "mist"
            } else if c[0] > c[2] && s >= 0.25 && c[0] >= c[1] {
                "dust"
            } else {
                "haze"
            };
            reasons.push(format!(
                "air {air}: fog {c:?} complete at {:.0} m (R3)",
                distance / 100.0
            ));
            (air, near)
        }
        _ => {
            reasons.push("air clear: no fog authored (R3)".into());
            ("clear", 0.0)
        }
    };
    // R4: the low layer is the dome's own cloud sheet; none bound, none.
    let mut low = match i.sheet_cover {
        Some(c) => {
            reasons.push(format!(
                "low {c:.2}: the dome's cloud sheet's mean cover (R4)"
            ));
            c.clamp(0.1, 0.85)
        }
        None => {
            reasons.push("low 0: no cloud sheet bound (R4)".into());
            0.0
        }
    };
    // R5 (expression): the two upper layers, the modern sky's own.
    let (mut middle, high): (f32, f32) = if i.sheet_cover.is_some() {
        (0.3, 0.35)
    } else {
        (0.18, 0.35)
    };
    // R6 (expression of R2 and R3): what falls falls from a deck; thick air
    // greys the deck.
    let mut deck: f32 = 0.0;
    match fall {
        Fall::Rain => {
            low = low.max(0.9);
            middle = middle.max(0.8);
            deck = 0.55;
            reasons.push("deck 0.55, low 0.9, middle 0.8: rain falls from a deck (R6)".into());
        }
        Fall::Snow => {
            low = low.max(0.85);
            middle = middle.max(0.7);
            deck = 0.3;
            reasons.push("deck 0.3, low 0.85, middle 0.7: snow falls from a deck (R6)".into());
        }
        Fall::Ash => {
            low = low.max(0.85);
            middle = middle.max(0.8);
            deck = 0.5;
            reasons.push("deck 0.5, low 0.85, middle 0.8: ash falls from a pall (R6)".into());
        }
        Fall::None => {}
    }
    if matches!(air, "smoke" | "mist" | "whiteout") && deck < 0.2 {
        deck = 0.2;
        middle = middle.max(0.55);
        reasons.push(format!("deck 0.2, middle 0.55: {air} (R6)"));
    }
    // R7: the authored drift, the same scroll on every map that authors one.
    let wind = i.drift.unwrap_or(0.0);
    reasons.push(if i.drift.is_some() {
        format!("wind {wind:.0} m/s: skyAnim through the sheet (R7)")
    } else {
        "wind 0: no skyAnim, or no sheet to carry it (R7)".into()
    });
    // R8: a night's clouds are as bright as the original draws its sheet,
    // unlit.
    let night_clouds = if night {
        let light = i.sheet_light.unwrap_or(0.0) * i.sheet_cover.unwrap_or(0.0);
        reasons.push(format!(
            "night clouds {light:.4}: the dome's sheet drawn unlit (R8)"
        ));
        light
    } else {
        0.0
    };
    Row {
        scene: i.scene.clone(),
        light: light.to_owned(),
        air: air.to_owned(),
        fall,
        fall_rate,
        low,
        middle,
        high,
        deck,
        haze,
        wind,
        night_clouds,
        reasons: reasons.join("; "),
    }
}

/// **The table for these rows**, header first, as the census writes it.
#[must_use]
pub fn table(rows: &[Row]) -> String {
    let mut out = String::from(HEADER);
    out.push('\n');
    for row in rows {
        out.push_str(&row.line());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The committed table reads whole**: its header, every line a row,
    /// and a row read back writes the same line.
    #[test]
    fn the_table_reads_whole() {
        let mut lines = TABLE.lines();
        assert_eq!(lines.next(), Some(HEADER));
        let body: Vec<&str> = lines.filter(|l| !l.trim().is_empty()).collect();
        let rows = rows();
        assert_eq!(rows.len(), body.len(), "every line a row");
        for (row, line) in rows.iter().zip(&body) {
            assert_eq!(&row.line(), line);
        }
    }

    fn inputs() -> Inputs {
        Inputs {
            scene: "test".into(),
            fill: Some([64, 64, 255]),
            fog: Some([250, 200, 150]),
            density: Some([8000.0, 0.0, 128_000.0]),
            ambient: Some([0.2, 0.2, 0.08]),
            key: Some([1.0, 1.0, 0.78]),
            second: Some([0.4, 0.4, 0.2]),
            sheet_cover: Some(0.47),
            sheet_light: Some(0.6),
            drift: Some(81.0),
            weather: None,
            rain_sounds: 0,
            fall_colour: None,
        }
    }

    /// **The rules read only their fields**: a day with a sheet takes its
    /// cover; a WTHR record decides what falls and lays a deck; the fog's
    /// colour and distance the air; a night's clouds the sheet's light.
    #[test]
    fn the_rules_follow_the_records() {
        let day = infer(&inputs());
        assert_eq!((day.light.as_str(), day.air.as_str()), ("day", "dust"));
        assert_eq!(day.fall, Fall::None);
        assert!((day.low - 0.47).abs() < 1e-6 && day.deck == 0.0 && day.haze == 0.0);
        assert_eq!(day.night_clouds, 0.0);

        let snow = infer(&Inputs {
            fog: Some([230, 230, 255]),
            density: Some([5000.0, 0.0, 20_000.0]),
            weather: Some((2, 15)),
            fall_colour: Some([161, 182, 214]),
            ..inputs()
        });
        assert_eq!((snow.air.as_str(), snow.fall), ("whiteout", Fall::Snow));
        assert!(snow.low >= 0.85 && snow.deck > 0.0 && snow.haze > 0.8);
        let ash = infer(&Inputs {
            fog: Some([134, 113, 93]),
            density: Some([4000.0, 0.0, 4_000.0]),
            weather: Some((2, 20)),
            fall_colour: Some([68, 52, 36]),
            ..inputs()
        });
        assert_eq!(ash.fall, Fall::Ash);

        let rain = infer(&Inputs {
            weather: Some((1, 14)),
            rain_sounds: 4,
            ..inputs()
        });
        assert_eq!(rain.fall, Fall::Rain);
        assert!(rain.reasons.contains("4 rain sounds"));

        let clear = infer(&Inputs {
            fog: Some([0, 0, 0]),
            density: Some([0.0; 3]),
            sheet_cover: None,
            ..inputs()
        });
        assert_eq!((clear.air.as_str(), clear.low), ("clear", 0.0));

        let night = infer(&Inputs {
            ambient: Some([0.04, 0.04, 0.04]),
            key: Some([0.14, 0.14, 0.22]),
            second: Some([0.0, 0.0, 0.12]),
            fill: Some([0, 0, 20]),
            ..inputs()
        });
        assert_eq!(night.light, "night");
        assert!((night.night_clouds - 0.6 * 0.47).abs() < 1e-6);

        let dusk = infer(&Inputs {
            fill: Some([251, 113, 45]),
            ..inputs()
        });
        assert_eq!(dusk.light, "dusk");
    }

    /// **The rows hold together**: every committed row's values in range,
    /// a fall only with a deck, and a reason for each rule.
    #[test]
    fn the_committed_rows_are_in_range() {
        for row in rows() {
            for v in [
                row.low,
                row.middle,
                row.high,
                row.deck,
                row.haze,
                row.fall_rate,
            ] {
                assert!((0.0..=1.0).contains(&v), "{}: {v}", row.scene);
            }
            assert_eq!(row.fall != Fall::None, row.fall_rate > 0.0, "{}", row.scene);
            if row.fall != Fall::None {
                assert!(row.deck > 0.0 && row.low >= 0.85, "{}", row.scene);
            }
            for rule in ["(R1)", "(R3)", "(R4)", "(R7)"] {
                assert!(row.reasons.contains(rule), "{}: {rule}", row.scene);
            }
        }
    }

    /// **The spire haze table reads whole** (S9): its header, every line a
    /// row of a scene the weather table holds, once, its clearing in
    /// `0..=1` and a reason given; a scene with no row has none.
    #[test]
    fn the_spire_haze_table_reads_whole() {
        let mut lines = SPIRE_HAZE.lines().map(|l| l.trim_end_matches('\r'));
        assert_eq!(lines.next(), Some(SPIRE_HAZE_HEADER));
        let body = lines.filter(|l| !l.trim().is_empty()).count();
        let rows = spire_haze_rows();
        assert_eq!(rows.len(), body, "every line a row");
        assert!(!rows.is_empty());
        let mut seen = std::collections::HashSet::new();
        for row in &rows {
            assert!(seen.insert(row.scene.clone()), "{} twice", row.scene);
            assert!(
                for_scene(&row.scene).is_some(),
                "{} has no weather",
                row.scene
            );
            assert!(
                row.clearing > 0.0 && row.clearing <= 1.0,
                "{}: {}",
                row.scene,
                row.clearing
            );
            assert!(!row.reasons.trim().is_empty(), "{}", row.scene);
        }
        assert!(
            spire_haze("SIG2SCN1").is_none(),
            "a desert keeps N17's haze"
        );
    }
}
