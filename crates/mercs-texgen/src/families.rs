//! The material families: every image the game binds, classified by what its
//! surface is.
//!
//! Task T2 of [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md).
//! A remade texture takes its original's role and broad colour and is free
//! to be a richer material; the family says which generator a recipe starts
//! from, and `layout_meaningful` says where the original's layout has to be
//! kept (signage and markings, a facade's window and door rhythm).
//!
//! The table is `data/families.csv`, one row per [`TextureKey`]: every class B
//! image some mission scene's registry binds, drawn or not. The method, the
//! counts and the rows still uncertain are in `docs/design/texture-families.md`;
//! `mercs-tool texture-families` checks the table against the archive and
//! draws one review sheet per family.

use std::collections::BTreeSet;

use crate::key::TextureKey;

/// The committed table.
pub const TABLE: &str = include_str!("../data/families.csv");

/// The table's columns, in order.
pub const COLUMNS: [&str; 14] = [
    "key",
    "ids",
    "names",
    "width",
    "height",
    "alpha",
    "family",
    "kind",
    "material",
    "broad_colour",
    "layout_meaningful",
    "confidence",
    "reached",
    "note",
];

/// What a surface is. The plan's ten families, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Family {
    /// Natural ground: grass, dirt, rock, sand, snow and ice, lava.
    Ground,
    /// Made ground: road, concrete, tarmac.
    Paved,
    /// A building's walls and roofs.
    Facade,
    /// Plate, cladding and machinery: hulls, armour, industrial panels.
    MetalPanel,
    /// An image that depicts one object or fitting rather than a material.
    VehicleProp,
    /// Insignia, lettering and markings, whose layout is the point.
    Signage,
    /// Keyed and graded sprites: explosions, beams, flames, smoke, glows.
    SpriteEffect,
    /// The backdrop: panoramas, clouds, sun, moons and space objects.
    Sky,
    Water,
    /// Images only the cockpit draws.
    Cockpit,
}

impl Family {
    pub const ALL: [Family; 10] = [
        Family::Ground,
        Family::Paved,
        Family::Facade,
        Family::MetalPanel,
        Family::VehicleProp,
        Family::Signage,
        Family::SpriteEffect,
        Family::Sky,
        Family::Water,
        Family::Cockpit,
    ];

    /// The form the table carries.
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Family::Ground => "ground",
            Family::Paved => "paved",
            Family::Facade => "facade",
            Family::MetalPanel => "metal-panel",
            Family::VehicleProp => "vehicle-prop",
            Family::Signage => "signage",
            Family::SpriteEffect => "sprite-effect",
            Family::Sky => "sky",
            Family::Water => "water",
            Family::Cockpit => "cockpit",
        }
    }

    /// The plan's name for it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Family::Ground => "ground",
            Family::Paved => "paved",
            Family::Facade => "building facades",
            Family::MetalPanel => "metal panels",
            Family::VehicleProp => "vehicles and props",
            Family::Signage => "signage and markings",
            Family::SpriteEffect => "keyed sprites and effects",
            Family::Sky => "sky",
            Family::Water => "water",
            Family::Cockpit => "cockpit",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|family| family.slug() == slug)
    }

    /// The kinds a row of this family may name. Empty: the family takes no
    /// kind. Ground and paved split by the plan's own sub-types, with `dirt`
    /// added for the soil and gravel the plan's list leaves out.
    #[must_use]
    pub fn kinds(self) -> &'static [&'static str] {
        match self {
            Family::Ground => &["grass", "dirt", "rock", "sand", "snow-ice", "lava"],
            Family::Paved => &["road", "concrete", "tarmac"],
            _ => &[],
        }
    }
}

/// How sure the classification is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Confidence {
    High,
    Medium,
    Low,
}

impl Confidence {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Confidence::High => "high",
            Confidence::Medium => "medium",
            Confidence::Low => "low",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Confidence> {
        [Confidence::High, Confidence::Medium, Confidence::Low]
            .into_iter()
            .find(|confidence| confidence.slug() == slug)
    }
}

/// One row: one key, and every image that carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyRow {
    pub key: TextureKey,
    /// The `CEL` identifiers carrying this key, ascending. Informational:
    /// a recipe is matched by `key` alone (ADR 0043 keeps archive numbers
    /// out of remade packages).
    pub ids: Vec<u16>,
    /// Their names, in the order of `ids`.
    pub names: Vec<String>,
    pub width: u16,
    pub height: u16,
    /// `opaque`, `keyed` or `graded`, as the device draws it.
    pub alpha: String,
    pub family: Family,
    /// A sub-type from [`Family::kinds`], or empty.
    pub kind: String,
    /// What the surface is, in a few words.
    pub material: String,
    /// The original's broad colour, `#rrggbb`.
    pub broad_colour: [u8; 3],
    /// Whether the original's layout carries meaning and must be kept.
    pub layout_meaningful: bool,
    pub confidence: Confidence,
    /// Whether anything a scene draws reaches it (false: bound only).
    pub reached: bool,
    pub note: String,
}

impl FamilyRow {
    /// The first image's name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.names.first().map_or("", String::as_str)
    }
}

/// Why a table did not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyError {
    /// One-based line number; 0 for the table as a whole.
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for FamilyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "families table line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for FamilyError {}

/// The committed table, parsed.
///
/// # Errors
///
/// The committed table is malformed; its own test catches that.
pub fn table() -> Result<Vec<FamilyRow>, FamilyError> {
    parse(TABLE)
}

/// Parse a families table, checking every field and that no key or
/// identifier appears twice.
///
/// # Errors
///
/// The header is not [`COLUMNS`], a row has the wrong number of fields, a
/// field does not parse, or a key or identifier repeats.
pub fn parse(text: &str) -> Result<Vec<FamilyRow>, FamilyError> {
    let mut lines = text.lines().enumerate();
    let header = lines.next().map(|(_, line)| split(line)).transpose();
    let header = header
        .map_err(|message| FamilyError { line: 1, message })?
        .unwrap_or_default();
    if header != COLUMNS {
        return Err(FamilyError {
            line: 1,
            message: format!("the header is {header:?}, expected {COLUMNS:?}"),
        });
    }
    let mut rows = Vec::new();
    let mut keys = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for (index, line) in lines {
        let number = index + 1;
        if line.trim().is_empty() {
            continue;
        }
        let error = |message: String| FamilyError {
            line: number,
            message,
        };
        let row = row(line).map_err(error)?;
        if !keys.insert(row.key) {
            return Err(error(format!("key {} appears twice", row.key)));
        }
        for id in &row.ids {
            if !ids.insert(*id) {
                return Err(error(format!("identifier {id} appears twice")));
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

fn row(line: &str) -> Result<FamilyRow, String> {
    let fields = split(line)?;
    if fields.len() != COLUMNS.len() {
        return Err(format!(
            "{} fields, expected {}",
            fields.len(),
            COLUMNS.len()
        ));
    }
    let [
        key,
        ids,
        names,
        width,
        height,
        alpha,
        family,
        kind,
        material,
        broad_colour,
        layout_meaningful,
        confidence,
        reached,
        note,
    ]: [String; 14] = fields.try_into().map_err(|_| "field count".to_owned())?;
    let key = TextureKey::from_hex(&key).ok_or_else(|| format!("key {key:?} is not 64 hex"))?;
    let ids = ids
        .split('|')
        .map(|id| id.parse::<u16>().map_err(|_| format!("identifier {id:?}")))
        .collect::<Result<Vec<_>, _>>()?;
    let names: Vec<String> = names.split('|').map(str::to_owned).collect();
    if names.len() != ids.len() || names.iter().any(String::is_empty) {
        return Err(format!(
            "{} names for {} identifiers",
            names.len(),
            ids.len()
        ));
    }
    if !ids.is_sorted() {
        return Err("identifiers are not ascending".to_owned());
    }
    let width = width.parse().map_err(|_| format!("width {width:?}"))?;
    let height = height.parse().map_err(|_| format!("height {height:?}"))?;
    if !matches!(alpha.as_str(), "opaque" | "keyed" | "graded") {
        return Err(format!("alpha {alpha:?}"));
    }
    let family = Family::from_slug(&family).ok_or_else(|| format!("family {family:?}"))?;
    let kinds = family.kinds();
    if kinds.is_empty() && !kind.is_empty() {
        return Err(format!("{} takes no kind, got {kind:?}", family.slug()));
    }
    if !kinds.is_empty() && !kinds.contains(&kind.as_str()) {
        return Err(format!(
            "{} needs a kind from {kinds:?}, got {kind:?}",
            family.slug()
        ));
    }
    if material.trim().is_empty() {
        return Err("no material".to_owned());
    }
    let broad_colour = colour(&broad_colour).ok_or_else(|| format!("colour {broad_colour:?}"))?;
    let layout_meaningful = flag(&layout_meaningful)?;
    let confidence =
        Confidence::from_slug(&confidence).ok_or_else(|| format!("confidence {confidence:?}"))?;
    let reached = flag(&reached)?;
    Ok(FamilyRow {
        key,
        ids,
        names,
        width,
        height,
        alpha,
        family,
        kind,
        material,
        broad_colour,
        layout_meaningful,
        confidence,
        reached,
        note,
    })
}

fn flag(text: &str) -> Result<bool, String> {
    match text {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!("{text:?} is neither yes nor no")),
    }
}

fn colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// Split one CSV line. A field may be quoted, with `""` for a quote inside
/// it; no field spans lines.
fn split(line: &str) -> Result<Vec<String>, String> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    let mut at_start = true;
    while let Some(character) = chars.next() {
        if quoted {
            if character == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(character);
            }
        } else if character == '"' && at_start {
            quoted = true;
            at_start = false;
        } else if character == ',' {
            fields.push(std::mem::take(&mut field));
            at_start = true;
        } else if character == '"' {
            return Err("a quote inside an unquoted field".to_owned());
        } else {
            field.push(character);
            at_start = false;
        }
    }
    if quoted {
        return Err("an unterminated quote".to_owned());
    }
    fields.push(field);
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "key,ids,names,width,height,alpha,family,kind,material,broad_colour,layout_meaningful,confidence,reached,note";
    const KEY_A: &str = "0e290882eaa01a0d96b1ba0139a886c123b31948613fb4175406220deeb7b577";
    const KEY_B: &str = "6bd378bef2193185baefa1b4965b08eded16d7548fe358b04eac10c9bd305e02";

    fn table_of(rows: &[String]) -> String {
        let mut text = format!("{HEADER}\n");
        for row in rows {
            text.push_str(row);
            text.push('\n');
        }
        text
    }

    #[test]
    fn a_row_parses_with_quoted_fields_and_several_identifiers() {
        let text = table_of(&[format!(
            "{KEY_A},12|19,A9BLAS08|A9BLAS10,32,32,graded,sprite-effect,,\"blue plasma, blast\",#4060ff,no,high,yes,\"frame \"\"8\"\"\""
        )]);
        let rows = parse(&text).expect("parses");
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.key.hex(), KEY_A);
        assert_eq!(row.ids, [12, 19]);
        assert_eq!(row.name(), "A9BLAS08");
        assert_eq!(row.family, Family::SpriteEffect);
        assert_eq!(row.material, "blue plasma, blast");
        assert_eq!(row.broad_colour, [0x40, 0x60, 0xff]);
        assert_eq!(row.note, "frame \"8\"");
        assert!(row.reached && !row.layout_meaningful);
    }

    #[test]
    fn ground_and_paved_need_a_kind_and_the_rest_take_none() {
        let ground = |kind: &str| {
            table_of(&[format!(
                "{KEY_A},1,GRASS,64,64,opaque,ground,{kind},grass,#406020,no,high,yes,"
            )])
        };
        assert!(parse(&ground("grass")).is_ok());
        assert!(parse(&ground("")).is_err(), "ground needs a kind");
        assert!(parse(&ground("road")).is_err(), "road is paved's");
        let sky = table_of(&[format!(
            "{KEY_A},1,CLOU,64,64,graded,sky,grass,cloud,#ffffff,no,high,yes,"
        )]);
        assert!(parse(&sky).is_err(), "sky takes no kind");
    }

    #[test]
    fn a_repeated_key_or_identifier_is_refused() {
        let row = |key: &str, id: u16| {
            format!("{key},{id},X{id},64,64,opaque,metal-panel,,plate,#808080,no,high,yes,")
        };
        assert!(parse(&table_of(&[row(KEY_A, 1), row(KEY_B, 2)])).is_ok());
        let error = parse(&table_of(&[row(KEY_A, 1), row(KEY_A, 2)])).unwrap_err();
        assert_eq!(error.line, 3);
        assert!(parse(&table_of(&[row(KEY_A, 1), row(KEY_B, 1)])).is_err());
    }

    #[test]
    fn a_wrong_header_or_field_is_refused() {
        assert!(parse("key,ids\n").is_err());
        let bad = |family: &str, colour: &str, flag: &str| {
            table_of(&[format!(
                "{KEY_A},1,X,64,64,opaque,{family},,plate,{colour},{flag},high,yes,"
            )])
        };
        assert!(parse(&bad("metal-panel", "#808080", "no")).is_ok());
        assert!(parse(&bad("metal", "#808080", "no")).is_err());
        assert!(parse(&bad("metal-panel", "808080", "no")).is_err());
        assert!(parse(&bad("metal-panel", "#808080", "maybe")).is_err());
    }

    #[test]
    fn every_family_round_trips_its_slug() {
        for family in Family::ALL {
            assert_eq!(Family::from_slug(family.slug()), Some(family));
        }
    }

    /// The committed table: it parses, so every key and identifier appears
    /// once and every field is well formed. Its coverage of the archive is
    /// `mercs-tool`'s archive test.
    #[test]
    fn the_committed_table_parses() {
        let rows = table().expect("the committed table parses");
        assert!(!rows.is_empty());
    }
}
