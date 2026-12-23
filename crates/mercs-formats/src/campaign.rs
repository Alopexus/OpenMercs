//! Read-only reader for campaign definition resources.
//!
//! A campaign definition is a `BWD`-group resource carrying a `CPGN` header
//! chunk, the contract's two successor lists, its two texts, what it offers
//! for sale, who it offers for hire, and (in the definition a new career
//! opens on) what the career starts with. See
//! `docs/formats/campaign-definition.md`, written from the shell's loader
//! and a census of the 173 shipped definitions.
//!
//! Three things the format document names as legacy hazards are handled
//! rather than reproduced:
//!
//! 1. the loader advances a fixed `0xA0` past `CPGN` whatever the chunk
//!    declares; this reader does the same and refuses a `CPGN` shorter than
//!    that, rather than walking into its own body;
//! 2. the loader copies the two texts into fixed `0x1000`-byte fields with
//!    no bound; this reader refuses a text that would not fit;
//! 3. the loader derives record counts by integer division and drops a
//!    trailing partial record silently; this reader reports the residue;
//! 4. one shipped definition ends in a chunk that declares more than the
//!    resource has left, and the loader reads its records from whatever
//!    follows the resource in memory; this reader stops at such a chunk,
//!    keeps what came before it, and reports the tail.
//!
//! Every chunk whose tag is not one of the thirteen is retained as a tagged
//! span. Authored prose (the news and body texts) is exposed as bytes rather
//! than decoded; resource names, which are ASCII identifiers, are decoded.
//!
//! This module deliberately provides no writer.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// The bytes the loader skips before the first chunk: the group's own tag,
/// the total size, and a word.
pub const RESOURCE_HEAD: usize = 12;
/// How far the loader advances past the `CPGN` chunk, whatever it declares.
pub const HEADER_ADVANCE: usize = 0xA0;
/// The fixed fields the two texts are copied into.
pub const TEXT_CAPACITY: usize = 0x1000;
/// A resource name's width in every list chunk.
pub const NAME_WIDTH: usize = 0x10;
/// The successor lists' capacity in the career record.
pub const SUCCESSOR_CAPACITY: usize = 10;

pub const TAG_HEADER: [u8; 4] = *b"CPGN";
pub const TAG_SUCCESS: [u8; 4] = *b"SLST";
pub const TAG_FAILURE: [u8; 4] = *b"FLST";
pub const TAG_NEWS: [u8; 4] = *b"NEWS";
pub const TAG_BODY: [u8; 4] = *b"CTNT";
pub const TAG_MECHS: [u8; 4] = *b"MHLT";
pub const TAG_WEAPONS: [u8; 4] = *b"WNLT";
pub const TAG_EQUIPMENT: [u8; 4] = *b"EQUP";
pub const TAG_AMMUNITION: [u8; 4] = *b"AMMO";
pub const TAG_CREW: [u8; 4] = *b"PTLT";
pub const TAG_SUPPORT: [u8; 4] = *b"THLT";
pub const TAG_STARTING_MECHS: [u8; 4] = *b"SMHL";
pub const TAG_STARTING_ITEMS: [u8; 4] = *b"SWNL";

/// The `CPGN` chunk's fields, by the loader's reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Chunk dword 2; observed 0 through 4.
    pub campaign_type_selector: i32,
    /// Chunk dword 3.
    pub campaign_year: i32,
    /// Chunk dword 4, with no recovered consumer.
    pub scalar_126: i32,
    /// Chunk byte `0x14`: the scene the contract launches, before the
    /// random-contract override the caller applies.
    pub scenario: String,
    /// The six presentation names in career-record order: `+0x176`,
    /// `+0x186`, `+0x196`, `+0x1B6`, `+0x1C6`, `+0x1D6`. The fourth is
    /// overwritten from an empty global in the shipped build; the fifth is
    /// the contract's faction.
    pub presentation_names: [String; 6],
    pub award_a: i32,
    pub award_b: i32,
    pub expense_period_multiplier: i32,
    /// The awards per successful objective of kinds 1, 2 and 4.
    pub objective_rates: [i32; 3],
}

impl Header {
    /// The contract's faction, the name at chunk byte `0x90`.
    #[must_use]
    pub fn faction(&self) -> &str {
        &self.presentation_names[4]
    }
}

/// An `MHLT` record: a Mech for sale, built from a `MEK` resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechForSale {
    pub mek_name: String,
    /// Into primary `+0x998`.
    pub scalar_998: i32,
    /// Into primary `+0x9C3`, the era year.
    pub era_year: i32,
}

/// An `SMHL` record: a Mech a won contract may hand over, and `CAMP`'s
/// starting one, with one word more than a sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingMech {
    pub mek_name: String,
    /// The chance out of a hundred that it comes, into primary `+0x9C7`.
    pub chance: i32,
    pub scalar_998: i32,
    pub era_year: i32,
}

/// A `WNLT` record: a weapon for sale, by shell weapon table row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponForSale {
    pub weapon_row: i32,
    /// The value the chunk carries, which the loader overwrites from the
    /// table.
    pub value: i32,
    pub year: i32,
}

/// An `EQUP` record: equipment for sale, by refit-action id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipmentForSale {
    pub refit_action: i32,
    pub value: i32,
    /// Into inventory `+0x0A`, `+0x0E` and `+0x12`; zero in the corpus.
    pub words: [i32; 3],
}

/// An `AMMO` record: a count of ammunition units for sale, by weapon row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmmunitionForSale {
    pub weapon_row: i32,
    pub count: i32,
    /// Overwritten from the table by the loader.
    pub value: i32,
    pub year: i32,
}

/// An `SWNL` record: an item a won contract may hand over, and `CAMP`'s
/// starting ones, by equipment code in the critical namespace, classified by
/// the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartingItem {
    pub code: i32,
    /// The chance out of a hundred that it comes.
    pub chance: i32,
    pub value: i32,
    pub year: i32,
}

/// A chunk this reader does not name, kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownChunk {
    pub tag: [u8; 4],
    pub body: Vec<u8>,
}

/// A record chunk whose body was not a whole number of records; the loader
/// would have dropped the tail silently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Residue {
    pub tag: [u8; 4],
    pub bytes: usize,
}

/// A final chunk that declared more than the resource had left. The loader
/// would have read its records past the resource; this reader stops here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TruncatedTail {
    pub tag: [u8; 4],
    pub declared: u32,
    pub available: usize,
}

/// One definition, decoded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Definition {
    pub header: Option<Header>,
    pub success_successors: Vec<String>,
    pub failure_successors: Vec<String>,
    /// Authored prose, undecoded.
    pub news: Vec<u8>,
    pub body: Vec<u8>,
    pub mechs_for_sale: Vec<MechForSale>,
    pub weapons_for_sale: Vec<WeaponForSale>,
    pub equipment_for_sale: Vec<EquipmentForSale>,
    pub ammunition_for_sale: Vec<AmmunitionForSale>,
    /// Resource names carrying `PILT` records.
    pub crew_offered: Vec<String>,
    /// Resource names carrying `TECH` records.
    pub support_offered: Vec<String>,
    pub starting_mechs: Vec<StartingMech>,
    pub starting_items: Vec<StartingItem>,
    pub unknown: Vec<UnknownChunk>,
    pub residue: Vec<Residue>,
    pub truncated_tail: Option<TruncatedTail>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignError {
    /// Shorter than the twelve-byte head.
    Truncated,
    /// The total at `+0x04` runs past the resource.
    BadTotal { declared: u32, available: usize },
    /// A chunk header or its declared size does not fit the resource.
    BadChunk { tag: [u8; 4], size: u32, at: usize },
    /// The header chunk is shorter than the fixed advance.
    HeaderShort { size: u32 },
    /// No `CPGN` chunk.
    NoHeader,
    /// A text longer than its fixed field.
    TextTooLong { tag: [u8; 4], length: usize },
    /// A successor list longer than the career record holds.
    TooManySuccessors { tag: [u8; 4], count: usize },
    /// A name with a byte outside printable ASCII.
    BadName { tag: [u8; 4] },
}

impl Display for CampaignError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let tag = |t: &[u8; 4]| String::from_utf8_lossy(t).into_owned();
        match self {
            Self::Truncated => write!(f, "campaign definition shorter than its head"),
            Self::BadTotal {
                declared,
                available,
            } => write!(
                f,
                "campaign definition declares {declared} bytes with {available} available"
            ),
            Self::BadChunk { tag: t, size, at } => write!(
                f,
                "campaign chunk {} at {at} declares {size} bytes that do not fit",
                tag(t)
            ),
            Self::HeaderShort { size } => write!(
                f,
                "campaign header chunk declares {size} bytes, under the {HEADER_ADVANCE} the loader advances"
            ),
            Self::NoHeader => write!(f, "campaign definition has no CPGN chunk"),
            Self::TextTooLong { tag: t, length } => write!(
                f,
                "campaign text {} is {length} bytes, over the {TEXT_CAPACITY}-byte field",
                tag(t)
            ),
            Self::TooManySuccessors { tag: t, count } => write!(
                f,
                "campaign list {} names {count} successors, over the record's {SUCCESSOR_CAPACITY}",
                tag(t)
            ),
            Self::BadName { tag: t } => {
                write!(f, "campaign list {} carries a non-ASCII name", tag(t))
            }
        }
    }
}

impl Error for CampaignError {}

/// Whether a resource is a campaign definition: it opens with the group
/// head and carries a `CPGN` chunk somewhere in its walk.
#[must_use]
pub fn is_definition(content: &[u8]) -> bool {
    parse(content).is_ok()
}

fn i32_at(bytes: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn name_at(bytes: &[u8], at: usize, tag: [u8; 4]) -> Result<String, CampaignError> {
    let field = &bytes[at..at + NAME_WIDTH];
    let end = field.iter().position(|&b| b == 0).unwrap_or(NAME_WIDTH);
    let name = &field[..end];
    if !name.iter().all(|b| b.is_ascii_graphic()) {
        return Err(CampaignError::BadName { tag });
    }
    Ok(String::from_utf8_lossy(name).into_owned())
}

fn names(
    body: &[u8],
    tag: [u8; 4],
    residue: &mut Vec<Residue>,
) -> Result<Vec<String>, CampaignError> {
    let count = body.len() / NAME_WIDTH;
    if body.len() % NAME_WIDTH != 0 {
        residue.push(Residue {
            tag,
            bytes: body.len() % NAME_WIDTH,
        });
    }
    (0..count)
        .map(|i| name_at(body, i * NAME_WIDTH, tag))
        .collect()
}

fn records<T>(
    body: &[u8],
    stride: usize,
    tag: [u8; 4],
    residue: &mut Vec<Residue>,
    read: impl Fn(&[u8]) -> Result<T, CampaignError>,
) -> Result<Vec<T>, CampaignError> {
    let count = body.len() / stride;
    if body.len() % stride != 0 {
        residue.push(Residue {
            tag,
            bytes: body.len() % stride,
        });
    }
    (0..count)
        .map(|i| read(&body[i * stride..(i + 1) * stride]))
        .collect()
}

fn text(body: &[u8], tag: [u8; 4]) -> Result<Vec<u8>, CampaignError> {
    // The loader copies `size - 1` bytes from the body and terminates at
    // `size`; the body's own extent is what the text is.
    let end = body.iter().position(|&b| b == 0).unwrap_or(body.len());
    if body.len() >= TEXT_CAPACITY {
        return Err(CampaignError::TextTooLong {
            tag,
            length: body.len(),
        });
    }
    Ok(body[..end].to_vec())
}

fn header(chunk: &[u8]) -> Result<Header, CampaignError> {
    // `chunk` is the whole chunk including its eight-byte header, at least
    // HEADER_ADVANCE bytes.
    let word = |dword: usize| i32_at(chunk, dword * 4);
    let name = |at: usize| name_at(chunk, at, TAG_HEADER);
    Ok(Header {
        campaign_type_selector: word(2),
        campaign_year: word(3),
        scalar_126: word(4),
        scenario: name(0x14)?,
        presentation_names: [
            name(0x24)?,
            name(0x34)?,
            name(0x44)?,
            name(0x54)?,
            name(0x90)?,
            name(0x74)?,
        ],
        award_a: word(0x19),
        award_b: word(0x1A),
        expense_period_multiplier: word(0x1C),
        objective_rates: [word(0x21), word(0x22), word(0x23)],
    })
}

/// Parse a campaign definition from a `BWD` resource's content.
pub fn parse(content: &[u8]) -> Result<Definition, CampaignError> {
    if content.len() < RESOURCE_HEAD {
        return Err(CampaignError::Truncated);
    }
    let declared = u32::from_le_bytes([content[4], content[5], content[6], content[7]]);
    let total = usize::try_from(declared).unwrap_or(usize::MAX);
    if total > content.len() {
        return Err(CampaignError::BadTotal {
            declared,
            available: content.len(),
        });
    }
    let mut definition = Definition::default();
    let mut at = RESOURCE_HEAD;
    while at < total {
        if at + 8 > total {
            definition.truncated_tail = Some(TruncatedTail {
                tag: *b"????",
                declared: 0,
                available: total - at,
            });
            break;
        }
        let tag = [
            content[at],
            content[at + 1],
            content[at + 2],
            content[at + 3],
        ];
        let size = u32::from_le_bytes([
            content[at + 4],
            content[at + 5],
            content[at + 6],
            content[at + 7],
        ]);
        let size_usize = usize::try_from(size).unwrap_or(usize::MAX);
        if tag == TAG_HEADER {
            if at + HEADER_ADVANCE > total {
                return Err(CampaignError::BadChunk { tag, size, at });
            }
            if size_usize < HEADER_ADVANCE {
                return Err(CampaignError::HeaderShort { size });
            }
            definition.header = Some(header(&content[at..at + HEADER_ADVANCE])?);
            at += HEADER_ADVANCE;
            continue;
        }
        if size_usize < 8 {
            return Err(CampaignError::BadChunk { tag, size, at });
        }
        if at.checked_add(size_usize).is_none_or(|end| end > total) {
            definition.truncated_tail = Some(TruncatedTail {
                tag,
                declared: size,
                available: total - at,
            });
            break;
        }
        let body = &content[at + 8..at + size_usize];
        let residue = &mut definition.residue;
        match tag {
            TAG_SUCCESS | TAG_FAILURE => {
                let list = names(body, tag, residue)?;
                if list.len() > SUCCESSOR_CAPACITY {
                    return Err(CampaignError::TooManySuccessors {
                        tag,
                        count: list.len(),
                    });
                }
                if tag == TAG_SUCCESS {
                    definition.success_successors = list;
                } else {
                    definition.failure_successors = list;
                }
            }
            TAG_NEWS => definition.news = text(body, tag)?,
            TAG_BODY => definition.body = text(body, tag)?,
            TAG_MECHS => {
                definition
                    .mechs_for_sale
                    .extend(records(body, 0x18, tag, residue, |r| {
                        Ok(MechForSale {
                            mek_name: name_at(r, 0, tag)?,
                            scalar_998: i32_at(r, 0x10),
                            era_year: i32_at(r, 0x14),
                        })
                    })?);
            }
            TAG_WEAPONS => {
                definition
                    .weapons_for_sale
                    .extend(records(body, 0x0C, tag, residue, |r| {
                        Ok(WeaponForSale {
                            weapon_row: i32_at(r, 0),
                            value: i32_at(r, 4),
                            year: i32_at(r, 8),
                        })
                    })?);
            }
            TAG_EQUIPMENT => {
                definition
                    .equipment_for_sale
                    .extend(records(body, 0x14, tag, residue, |r| {
                        Ok(EquipmentForSale {
                            refit_action: i32_at(r, 0),
                            value: i32_at(r, 4),
                            words: [i32_at(r, 8), i32_at(r, 12), i32_at(r, 16)],
                        })
                    })?);
            }
            TAG_AMMUNITION => {
                definition
                    .ammunition_for_sale
                    .extend(records(body, 0x10, tag, residue, |r| {
                        Ok(AmmunitionForSale {
                            weapon_row: i32_at(r, 0),
                            count: i32_at(r, 4),
                            value: i32_at(r, 8),
                            year: i32_at(r, 12),
                        })
                    })?);
            }
            TAG_CREW => definition.crew_offered.extend(names(body, tag, residue)?),
            TAG_SUPPORT => definition
                .support_offered
                .extend(names(body, tag, residue)?),
            TAG_STARTING_MECHS => {
                definition
                    .starting_mechs
                    .extend(records(body, 0x1C, tag, residue, |r| {
                        Ok(StartingMech {
                            mek_name: name_at(r, 0, tag)?,
                            chance: i32_at(r, 0x10),
                            scalar_998: i32_at(r, 0x14),
                            era_year: i32_at(r, 0x18),
                        })
                    })?);
            }
            TAG_STARTING_ITEMS => {
                definition
                    .starting_items
                    .extend(records(body, 0x10, tag, residue, |r| {
                        Ok(StartingItem {
                            code: i32_at(r, 0),
                            chance: i32_at(r, 4),
                            value: i32_at(r, 8),
                            year: i32_at(r, 12),
                        })
                    })?);
            }
            _ => definition.unknown.push(UnknownChunk {
                tag,
                body: body.to_vec(),
            }),
        }
        at += size_usize;
    }
    if definition.header.is_none() {
        return Err(CampaignError::NoHeader);
    }
    Ok(definition)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = tag.to_vec();
        out.extend_from_slice(&u32::try_from(body.len() + 8).unwrap().to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    fn name(text: &str) -> [u8; 16] {
        let mut field = [0u8; 16];
        field[..text.len()].copy_from_slice(text.as_bytes());
        field
    }

    fn header_chunk(declared_size: u32) -> Vec<u8> {
        // The chunk as it lies: tag, size, then the body the loader reads by
        // dword from the chunk's start.
        let mut chunk = vec![0u8; HEADER_ADVANCE];
        chunk[..4].copy_from_slice(&TAG_HEADER);
        chunk[4..8].copy_from_slice(&declared_size.to_le_bytes());
        let word = |chunk: &mut Vec<u8>, dword: usize, value: i32| {
            chunk[dword * 4..dword * 4 + 4].copy_from_slice(&value.to_le_bytes());
        };
        word(&mut chunk, 2, 2);
        word(&mut chunk, 3, 3050);
        word(&mut chunk, 4, 7);
        chunk[0x14..0x24].copy_from_slice(&name("bet1scn1"));
        chunk[0x24..0x34].copy_from_slice(&name("p0"));
        chunk[0x34..0x44].copy_from_slice(&name("p1"));
        chunk[0x44..0x54].copy_from_slice(&name("p2"));
        chunk[0x54..0x64].copy_from_slice(&name("p3"));
        chunk[0x74..0x84].copy_from_slice(&name("p5"));
        chunk[0x90..0xA0].copy_from_slice(&name("FEDCOM"));
        word(&mut chunk, 0x19, 250_000);
        word(&mut chunk, 0x1A, 50_000);
        word(&mut chunk, 0x1C, 3);
        word(&mut chunk, 0x21, 100_000);
        word(&mut chunk, 0x22, 50_000);
        word(&mut chunk, 0x23, 25_000);
        chunk
    }

    fn resource(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut body = Vec::new();
        for c in chunks {
            body.extend_from_slice(c);
        }
        let total = u32::try_from(body.len() + RESOURCE_HEAD).unwrap();
        let mut out = b"BWD\0".to_vec();
        out.extend_from_slice(&total.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&body);
        out
    }

    fn i32s(values: &[i32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn full_definition() -> Vec<u8> {
        let mut mech = name("Cmd00std").to_vec();
        mech.extend_from_slice(&i32s(&[1_000_000, 3044]));
        let mut starting = name("ply00std").to_vec();
        starting.extend_from_slice(&i32s(&[100, 2_000_000, 3039]));
        let mut slst = name("bet2cam1").to_vec();
        slst.extend_from_slice(&name("ran1cam1"));
        resource(&[
            chunk(b"REV\0", &[1, 0, 0, 0]),
            // A header that declares far more than the advance, as shipped
            // definitions do.
            header_chunk(0x2000),
            chunk(&TAG_SUCCESS, &slst),
            chunk(&TAG_FAILURE, &name("DEATH")),
            chunk(&TAG_NEWS, b"News.\0"),
            chunk(&TAG_BODY, b"The body."),
            chunk(&TAG_MECHS, &mech),
            chunk(&TAG_WEAPONS, &i32s(&[51, 7500, 3044, 55, 100_000, 3044])),
            chunk(&TAG_EQUIPMENT, &i32s(&[6, 10_000, 0, 0, 0])),
            chunk(&TAG_AMMUNITION, &i32s(&[38, 20, 30_000, 3044])),
            chunk(&TAG_CREW, &name("pilot")),
            chunk(&TAG_SUPPORT, &[]),
            chunk(&TAG_STARTING_MECHS, &starting),
            chunk(&TAG_STARTING_ITEMS, &i32s(&[400_000, 100, 27_000, 3039])),
            chunk(b"ZZZZ", &[9, 9, 9]),
        ])
    }

    #[test]
    fn a_full_definition_reads_every_chunk() {
        let definition = parse(&full_definition()).expect("parses");
        let header = definition.header.as_ref().expect("a header");
        assert_eq!(header.campaign_type_selector, 2);
        assert_eq!(header.campaign_year, 3050);
        assert_eq!(header.scenario, "bet1scn1");
        assert_eq!(header.faction(), "FEDCOM");
        assert_eq!(header.presentation_names[3], "p3");
        assert_eq!(header.presentation_names[5], "p5");
        assert_eq!((header.award_a, header.award_b), (250_000, 50_000));
        assert_eq!(header.expense_period_multiplier, 3);
        assert_eq!(header.objective_rates, [100_000, 50_000, 25_000]);
        assert_eq!(definition.success_successors, ["bet2cam1", "ran1cam1"]);
        assert_eq!(definition.failure_successors, ["DEATH"]);
        assert_eq!(definition.news, b"News.");
        assert_eq!(definition.body, b"The body.");
        assert_eq!(definition.mechs_for_sale[0].mek_name, "Cmd00std");
        assert_eq!(definition.mechs_for_sale[0].scalar_998, 1_000_000);
        assert_eq!(definition.weapons_for_sale.len(), 2);
        assert_eq!(definition.weapons_for_sale[1].weapon_row, 55);
        assert_eq!(definition.equipment_for_sale[0].refit_action, 6);
        assert_eq!(definition.ammunition_for_sale[0].count, 20);
        assert_eq!(definition.crew_offered, ["pilot"]);
        assert!(definition.support_offered.is_empty());
        assert_eq!(definition.starting_mechs[0].chance, 100);
        assert_eq!(definition.starting_items[0].code, 400_000);
        assert_eq!(definition.unknown.len(), 2, "REV and ZZZZ are kept");
        assert_eq!(definition.unknown[1].tag, *b"ZZZZ");
        assert!(definition.residue.is_empty());
    }

    /// The header's declared size is ignored in favour of the fixed advance,
    /// and one shorter than the advance is refused.
    #[test]
    fn the_header_advance_is_fixed() {
        let short = resource(&[header_chunk(0x40)]);
        assert_eq!(
            parse(&short),
            Err(CampaignError::HeaderShort { size: 0x40 })
        );
        let mut exact = header_chunk(0xA0);
        exact.extend_from_slice(&chunk(&TAG_SUCCESS, &name("x")));
        let definition = parse(&resource(&[exact])).expect("parses");
        assert_eq!(definition.success_successors, ["x"]);
    }

    /// A last chunk that declares past the resource ends the walk with the
    /// tail reported and everything before it kept, as BET4CAM1 needs.
    #[test]
    fn a_chunk_declaring_past_the_resource_ends_the_walk() {
        let mut over = resource(&[
            header_chunk(0xA0),
            chunk(&TAG_WEAPONS, &i32s(&[51, 7500, 3044])),
            chunk(&TAG_EQUIPMENT, &i32s(&[6, 10_000, 0, 0, 0])),
        ]);
        let at = RESOURCE_HEAD + HEADER_ADVANCE + 8 + 12;
        over[at + 4..at + 8].copy_from_slice(&308u32.to_le_bytes());
        let definition = parse(&over).expect("parses with a truncated tail");
        assert_eq!(definition.weapons_for_sale.len(), 1);
        assert!(definition.equipment_for_sale.is_empty());
        assert_eq!(
            definition.truncated_tail,
            Some(TruncatedTail {
                tag: TAG_EQUIPMENT,
                declared: 308,
                available: 28
            })
        );
    }

    /// A repeated record chunk appends, as the loader appends to its lists;
    /// a repeated successor list replaces, as the loader rewrites the
    /// record's list and count.
    #[test]
    fn repeated_chunks_append_records_and_replace_lists() {
        let definition = parse(&resource(&[
            header_chunk(0xA0),
            chunk(&TAG_EQUIPMENT, &i32s(&[6, 10_000, 0, 0, 0])),
            chunk(&TAG_EQUIPMENT, &[]),
            chunk(&TAG_EQUIPMENT, &i32s(&[5, 50_000, 0, 0, 0])),
            chunk(&TAG_SUCCESS, &name("a")),
            chunk(&TAG_SUCCESS, &name("b")),
        ]))
        .expect("parses");
        assert_eq!(definition.equipment_for_sale.len(), 2);
        assert_eq!(definition.success_successors, ["b"]);
    }

    #[test]
    fn a_partial_record_is_reported_as_residue() {
        let definition = parse(&resource(&[
            header_chunk(0xA0),
            chunk(&TAG_WEAPONS, &i32s(&[51, 7500, 3044, 55])),
        ]))
        .expect("parses");
        assert_eq!(definition.weapons_for_sale.len(), 1);
        assert_eq!(
            definition.residue,
            [Residue {
                tag: TAG_WEAPONS,
                bytes: 4
            }]
        );
    }

    #[test]
    fn malformed_definitions_are_refused_by_name() {
        assert_eq!(parse(b"BWD\0"), Err(CampaignError::Truncated));
        let mut too_long = resource(&[header_chunk(0xA0)]);
        too_long[4..8].copy_from_slice(&999u32.to_le_bytes());
        assert!(matches!(
            parse(&too_long),
            Err(CampaignError::BadTotal { .. })
        ));
        assert_eq!(
            parse(&resource(&[chunk(&TAG_SUCCESS, &name("x"))])),
            Err(CampaignError::NoHeader)
        );
        let mut bad = resource(&[header_chunk(0xA0), chunk(&TAG_NEWS, b"n")]);
        let at = RESOURCE_HEAD + HEADER_ADVANCE;
        bad[at + 4..at + 8].copy_from_slice(&3u32.to_le_bytes());
        assert!(matches!(
            parse(&bad),
            Err(CampaignError::BadChunk { tag: TAG_NEWS, .. })
        ));
        let long_text = vec![b'x'; TEXT_CAPACITY];
        assert!(matches!(
            parse(&resource(&[
                header_chunk(0xA0),
                chunk(&TAG_BODY, &long_text)
            ])),
            Err(CampaignError::TextTooLong { tag: TAG_BODY, .. })
        ));
        let mut eleven = Vec::new();
        for _ in 0..11 {
            eleven.extend_from_slice(&name("x"));
        }
        assert_eq!(
            parse(&resource(&[
                header_chunk(0xA0),
                chunk(&TAG_FAILURE, &eleven)
            ])),
            Err(CampaignError::TooManySuccessors {
                tag: TAG_FAILURE,
                count: 11
            })
        );
        let mut binary = name("x");
        binary[0] = 0xFF;
        assert_eq!(
            parse(&resource(&[header_chunk(0xA0), chunk(&TAG_CREW, &binary)])),
            Err(CampaignError::BadName { tag: TAG_CREW })
        );
    }
}
