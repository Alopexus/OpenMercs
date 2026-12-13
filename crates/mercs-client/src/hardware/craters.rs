//! **The craters' buffer the ground's look reads** (ADR 0125,
//! `craters.wgsl`): the mission's craters about a pass's eye, found by the
//! fragment through a grid so a fragment with none near reads one word.
//!
//! **One storage buffer of words**: [`MOST`] records of [`RECORD_WORDS`]
//! (the centre's `x` and `z` from the grid's origin, the radius and the
//! depth, as `f32` bits, then the seed, the scorch's strength, the light's
//! bend, the cavity's shade, the ground's height, world `y`, which the
//! world's faces read, and the dirt's share in the bowl), then the grid's
//! [`FINE_GRID`]²
//! headers from [`HEADERS`] (a cell's first list word `<< 8`, its count in
//! the low byte), then the cells' lists (record numbers). A crater's cell
//! is [`FINE_CELL`] world units square (4 m since 2026-11-04, ADR 0125's
//! "Cost": a ground fragment walks only the craters listed in its cell,
//! and at 16 m an Arrow IV field listed twelve where two reach); the
//! grid's origin is a whole number of the coarser [`CELL`]s, which the
//! building holes keep (`holes.rs`), half the grid back from the eye, so
//! it reaches 512 m each way, where the relief's finest level ends and a
//! crater is a pixel or two. A crater is listed in every cell its reach
//! ([`REACH`] radii, the scorch's farthest) touches.

use mercs_render::device::{SOLE_MASK_SIDE, SoleMask, TerrainCrater};

/// The most craters a mission keeps.
pub const CRATERS_MOST: usize = 512;
/// **The most footprints the buffer holds besides** (ADR 0200), the
/// craters handed first.
pub const PRINTS_MOST: usize = 1_024;
/// The most records the buffer holds.
pub const MOST: usize = CRATERS_MOST + PRINTS_MOST;
/// **A footprint's record** (ADR 0200): this bit of its depth's word (a
/// crater's depth is never below zero), the mask's slot in its seed
/// word's high 16 bits, and the way along the sole in the scorch's word
/// as two signed 16-bit shares (`unpack2x16snorm`); a scrape's drag (ADR
/// 0200's *Scrapes*) in the dirt's word as two more, shares of
/// [`SCRAPE_MOST`] (zero for a print: its words as before).
pub const PRINT_FLAG: u32 = 1 << 31;
/// **The longest half of a scrape's drag** the words hold, world units: a
/// record's farthest reach (`WIDEST * REACH`, 8 m).
pub const SCRAPE_MOST: f32 = WIDEST * REACH;
/// **The steps a scrape's sole is read in** along its drag, over the
/// sole's length that way (`craters.wgsl`'s `crater_print_at`): the deepest
/// reading is the swept sole's, so a joint between two pieces is seamless;
/// twelve steps read a 3 m sole every 25 cm, about its edge's softening.
pub const SCRAPE_STEPS: u32 = 12;
/// The most soles' masks the buffer holds (two a chassis).
pub const MASK_SLOTS: usize = 24;
/// The words of one mask: its half length and half width (`f32` bits),
/// two unread, then its coverage bytes, four to a word, the first in the
/// lowest byte.
pub const MASK_WORDS: usize = 4 + SOLE_MASK_SIDE * SOLE_MASK_SIDE / 4;
/// **The deepest the ground is pressed anywhere**, however craters
/// overlap (world units, half a metre): shallow, so a Mech's planted feet,
/// which stand on the simulation's undented ground, still look right.
pub const DEEPEST: f32 = 50.0;
/// The words of one record.
pub const RECORD_WORDS: usize = 10;
/// The coarse grid's cells along each side, which the grid's origin is a
/// whole number of and the building holes list in (`holes.rs`).
pub const GRID: usize = 64;
/// A coarse cell's side, in world units (16 m).
pub const CELL: f64 = 1_600.0;
/// **A crater cell's share of a coarse cell's side**: four, so 4 m.
pub const FINE: usize = 4;
/// The craters' cells along each side.
pub const FINE_GRID: usize = GRID * FINE;
/// A crater cell's side, in world units (4 m).
pub const FINE_CELL: f64 = CELL / FINE as f64;
/// Where the headers start, in words.
pub const HEADERS: usize = MOST * RECORD_WORDS;
/// A crater's reach in its radii: the scorch's rays at their longest.
pub const REACH: f32 = 1.8;
/// The widest radius listed: a reach within one coarse cell across (as
/// it was with 16 m cells), so a crater is listed in five crater cells
/// each way at most.
pub const WIDEST: f32 = (CELL as f32) * 0.5 / REACH;
/// The most crater cells a crater is listed in.
pub const MOST_CELLS: usize = (FINE + 1) * (FINE + 1);
/// The most a cell lists.
pub const MOST_IN_CELL: usize = 255;
/// Where the soles' masks start, in words: past the most lists
/// [`pack`] writes, so its words never reach them.
pub const MASKS: usize = HEADERS + FINE_GRID * FINE_GRID + MOST_CELLS * MOST;
/// The buffer's words: the records, the headers, the most cells' lists
/// a crater, then the soles' masks.
pub const WORDS: usize = MASKS + MASK_SLOTS * MASK_WORDS;

/// **`MERCS_FOOTPRINTS_FAR`**: the prints past the craters' bake's window
/// (32 to 48 m from the eye), where the relief ground walks the records:
/// `flat` (the default) drawn at the look alone, with no parallax; `walk`
/// walked at the parallax's every step as the craters are (the first
/// build's); `none` not drawn (ADR 0200's "Cost"; `footprints.rs`).
pub const FAR_LEVER: &str = "MERCS_FOOTPRINTS_FAR";

/// **What [`FAR_LEVER`] says**, as `craters.wgsl`'s `CRATER_FAR_PRINTS`
/// takes it: 0 none, 1 flat, 2 walked (read once).
#[must_use]
pub fn far_prints() -> u32 {
    static FAR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *FAR.get_or_init(|| {
        match std::env::var(FAR_LEVER)
            .map(|v| v.trim().to_ascii_lowercase())
            .as_deref()
        {
            Ok("none" | "off") => 0,
            Ok("walk") => 2,
            _ => 1,
        }
    })
}

/// **How high the soil a sole pushes aside stands about its print**, as
/// a share of the print's depth (ADR 0200): a ridge that catches the light
/// on one side of the print and shades on the other.
pub const PRINT_RIM: f32 = 0.3;
/// How far the ridge reaches from the sole's edge, texels of a mask.
pub const PRINT_RIM_TEXELS: i32 = 3;

/// **A sole's profile** from its coverage (ADR 0200): each texel's share
/// of the print's depth, 1 where the sole is whole, falling to 0 over its
/// edge (the coverage softened by a binomial of five texels, so a print's
/// edge is a slope, not a step the texels' filtering draws as a staircase),
/// and up to [`PRINT_RIM`] below 0 (pushed up) in a ridge about it, where
/// that blurred over [`PRINT_RIM_TEXELS`] exceeds its own.
#[must_use]
pub fn profile(texels: &[u8]) -> Vec<f32> {
    let side = SOLE_MASK_SIDE as i32;
    let n = SOLE_MASK_SIDE * SOLE_MASK_SIDE;
    let raw = |i: i32, j: i32| {
        if i < 0 || j < 0 || i >= side || j >= side {
            0.0
        } else {
            f32::from(texels.get((j * side + i) as usize).copied().unwrap_or(0)) / 255.0
        }
    };
    // The binomial, along the rows and then the columns.
    const SOFT: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let across: Vec<f32> = (0..n as i32)
        .map(|k| {
            let (i, j) = (k % side, k / side);
            (0..5).map(|t| SOFT[t as usize] * raw(i + t - 2, j)).sum()
        })
        .collect();
    let soft: Vec<f32> = (0..n as i32)
        .map(|k| {
            let (i, j) = (k % side, k / side);
            (0..5)
                .map(|t| {
                    let jj = j + t - 2;
                    if jj < 0 || jj >= side {
                        0.0
                    } else {
                        SOFT[t as usize] * across[(jj * side + i) as usize]
                    }
                })
                .sum()
        })
        .collect();
    let at = |i: i32, j: i32| {
        if i < 0 || j < 0 || i >= side || j >= side {
            0.0
        } else {
            soft[(j * side + i) as usize]
        }
    };
    let r = PRINT_RIM_TEXELS;
    let taps = ((2 * r + 1) * (2 * r + 1)) as f32;
    (0..side * side)
        .map(|k| {
            let (i, j) = (k % side, k / side);
            let own = at(i, j);
            let mut wide = 0.0;
            for dj in -r..=r {
                for di in -r..=r {
                    wide += at(i + di, j + dj);
                }
            }
            let ridge = (2.0 * (wide / taps - own)).clamp(0.0, 1.0);
            own - PRINT_RIM * ridge
        })
        .collect()
}

/// **The soles' masks' words** (ADR 0200), from [`MASKS`]: the first
/// [`MASK_SLOTS`], each [`MASK_WORDS`] long, each texel its [`profile`]
/// as `craters.wgsl`'s `crater_mask_texel` reads it.
#[must_use]
pub fn mask_words(masks: &[SoleMask]) -> Vec<u32> {
    let mut words = Vec::with_capacity(masks.len().min(MASK_SLOTS) * MASK_WORDS);
    for mask in masks.iter().take(MASK_SLOTS) {
        words.extend([mask.half[0].to_bits(), mask.half[1].to_bits(), 0, 0]);
        let bytes: Vec<u32> = profile(&mask.texels)
            .into_iter()
            .map(|s| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let b = ((s + PRINT_RIM) / (1.0 + PRINT_RIM) * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u32;
                b
            })
            .collect();
        words.extend(bytes.chunks_exact(4).map(|four| {
            four.iter()
                .enumerate()
                .fold(0, |w, (b, v)| w | (v << (8 * b)))
        }));
    }
    words
}

/// A share from -1 to 1 as a signed 16-bit one, as `unpack2x16snorm`
/// reads it.
fn snorm16(v: f32) -> u32 {
    #[allow(clippy::cast_possible_truncation)]
    let s = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    #[allow(clippy::cast_sign_loss)]
    let bits = s as u16;
    u32::from(bits)
}

/// **The grid's origin about an eye** at world `(x, z)`: a whole number of
/// cells, half the grid back.
#[must_use]
pub fn origin_about(eye: [f64; 2]) -> [f64; 2] {
    let half = (GRID / 2) as f64;
    eye.map(|c| ((c / CELL).floor() - half) * CELL)
}

/// **The words for `craters` about the grid's `origin`**, in world
/// coordinates: those whose reach touches the grid, the first [`MOST`],
/// listed in each cell they touch; empty when none does.
#[must_use]
pub fn pack(craters: &[TerrainCrater], origin: [f64; 2]) -> Vec<u32> {
    let side = GRID as f64 * CELL;
    let mut records: Vec<[u32; RECORD_WORDS]> = Vec::new();
    // Each listing a (cell, record) pair, put in the cells' order below:
    // packed every frame, so no list a cell.
    let mut listed: Vec<(u32, u32)> = Vec::new();
    for crater in craters {
        if records.len() >= MOST {
            break;
        }
        // A footprint reaches its corners: its record's radius is that
        // over the reach every reader multiplies it by.
        let radius = if crater.print.is_some() {
            crater.radius / REACH
        } else {
            crater.radius
        }
        .clamp(1.0, WIDEST);
        let reach = f64::from(radius * REACH);
        let (x, z) = (crater.at[0] - origin[0], crater.at[1] - origin[1]);
        if x + reach < 0.0 || z + reach < 0.0 || x - reach >= side || z - reach >= side {
            continue;
        }
        let number = records.len() as u32;
        // A footprint's depth carries its flag, its seed word its mask's
        // slot, and the scorch's word its sole's way along the ground; a
        // crater's words are as they were.
        let depth = crater.depth.max(0.0).to_bits();
        // A scrape's drag in the dirt's word, unread for a print (ADR
        // 0200's *Scrapes*): a print's is zero, its words as before.
        let (depth, seed, scorch, dirt) = match crater.print {
            Some(print) => (
                depth | PRINT_FLAG,
                (u32::from(print.mask) << 16) | (crater.seed & 0xffff),
                snorm16(print.along[0]) | (snorm16(print.along[1]) << 16),
                snorm16(print.drag[0] / SCRAPE_MOST) | (snorm16(print.drag[1] / SCRAPE_MOST) << 16),
            ),
            None => (
                depth,
                crater.seed,
                crater.scorch.clamp(0.0, 1.0).to_bits(),
                crater.dirt.clamp(0.0, 1.0).to_bits(),
            ),
        };
        records.push([
            (x as f32).to_bits(),
            (z as f32).to_bits(),
            radius.to_bits(),
            depth,
            seed,
            scorch,
            crater.bend.max(0.0).to_bits(),
            crater.cavity.clamp(0.0, 1.0).to_bits(),
            crater.height.to_bits(),
            dirt,
        ]);
        let span = |c: f64| {
            let low = ((c - reach) / FINE_CELL).floor().max(0.0) as usize;
            let high = (((c + reach) / FINE_CELL).floor() as usize).min(FINE_GRID - 1);
            low..=high
        };
        for j in span(z) {
            for i in span(x) {
                listed.push(((j * FINE_GRID + i) as u32, number));
            }
        }
    }
    if records.is_empty() {
        return Vec::new();
    }
    // In the cells' order, each cell's in the records' (a stable sort).
    listed.sort_by_key(|&(cell, _)| cell);
    let mut words = vec![0u32; HEADERS + FINE_GRID * FINE_GRID];
    words.reserve(listed.len());
    for (k, record) in records.iter().enumerate() {
        words[k * RECORD_WORDS..(k + 1) * RECORD_WORDS].copy_from_slice(record);
    }
    for run in listed.chunk_by(|a, b| a.0 == b.0) {
        let count = run.len().min(MOST_IN_CELL);
        words[HEADERS + run[0].0 as usize] = ((words.len() as u32) << 8) | count as u32;
        words.extend(run[..count].iter().map(|&(_, number)| number));
    }
    debug_assert!(words.len() <= MASKS);
    words
}

/// **`MERCS_FOOTPRINTS_SHEETS`**: the footprints on the remade terrain
/// sheets (ADR 0200's *On the remade sheets*; `footprints::Sheets`).
pub const SHEETS_LEVER: &str = "MERCS_FOOTPRINTS_SHEETS";

/// What the mission being flown draws on the sheets, set when its prints
/// are made (`footprints::Footprints::new`): 0 none, 1 the floor's look, 2
/// toward rock's by the sheet's slope.
static SHEET_PRINTS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Set what the mission draws on the sheets ([`sheet_prints`]).
pub fn set_sheet_prints(mode: u8) {
    SHEET_PRINTS.store(mode, std::sync::atomic::Ordering::Relaxed);
}

/// **What the mission being flown draws on the remade sheets**: 0 none (the
/// world's text as it was, its faces handed the craters alone), 1 or 2 the
/// prints read by a terrain sheet's faces ([`sheet_prints_patched`]).
#[must_use]
pub fn sheet_prints() -> u8 {
    SHEET_PRINTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// **The line of `world.wgsl`'s `cratered_face` that reads the craters**
/// on a world face that faces up, the footprints none (ADR 0200's *Where
/// it does not reach*).
const FACE_FIELD: &str = "    let field = crater_hit_at(p.xz - frame.craters.xy, p, CRATER_CELL, frame.craters.z + p.y, true, CRATER_PRINTS_NONE).field;\n";

/// **The same where the remade terrain sheets draw the prints** (ADR 0200's
/// *On the remade sheets*): a draw of a terrain sheet's run (its word's low
/// byte M9's 1 or 2, [`is_terrain_sheet`]) reads them as the relief ground
/// reads them past its bake, at the look alone: the parallax's steps find
/// whether one reaches, not its height; every other face reads none, as
/// before.
const FACE_FIELD_SHEETS: &str = "    // **The footprints on a remade terrain sheet** (ADR 0200's *On the
    // remade sheets*, `MERCS_FOOTPRINTS_SHEETS`): a terrain sheet's run (its
    // word's low byte 1 or 2) reads them at the look alone; every other face
    // none.
    let printed_word = draws[in.ids.y].gate.w & 255u;
    let printed = select(CRATER_PRINTS_NONE, CRATER_PRINTS_NEAR, printed_word == 1u || printed_word == 2u);
    let field = crater_hit_at(p.xz - frame.craters.xy, p, CRATER_CELL, frame.craters.z + p.y, true, printed).field;
";

/// **Whether a draw's word marks a remade terrain sheet's run** (M9's
/// `sheet_variety`: 1 draws the variety, 2 marks it; the horizon's 3 and
/// every other draw's 0 do not), by its low byte.
#[must_use]
pub fn is_terrain_sheet(word: u32) -> bool {
    matches!(word & 0xFF, 1 | 2)
}

/// **The world's Enhanced text with the remade terrain sheets reading the
/// footprints** (ADR 0200's *On the remade sheets*), or `None` where the
/// text holds no `cratered_face` to patch (a plain variant).
#[must_use]
pub fn sheet_prints_patched(source: &str) -> Option<String> {
    (source.matches(FACE_FIELD).count() == 1)
        .then(|| source.replacen(FACE_FIELD, FACE_FIELD_SHEETS, 1))
}

/// **The shader's block** (`craters.wgsl`), its constants filled.
#[must_use]
pub fn shader_block() -> String {
    include_str!("craters.wgsl")
        .replace("{{CRATER_HEADERS}}", &format!("{HEADERS}u"))
        .replace("{{CRATER_RECORD}}", &format!("{RECORD_WORDS}u"))
        .replace("{{CRATER_CELL}}", &format!("{:?}", FINE_CELL as f32))
        .replace("{{CRATER_GRID}}", &format!("{FINE_GRID}"))
        .replace("{{CRATER_REACH}}", &format!("{REACH:?}"))
        .replace("{{CRATER_DEEPEST}}", &format!("{DEEPEST:?}"))
        .replace("{{CRATER_PRINT}}", &format!("{PRINT_FLAG}u"))
        .replace("{{CRATER_MASKS}}", &format!("{MASKS}u"))
        .replace("{{CRATER_MASK_WORDS}}", &format!("{MASK_WORDS}u"))
        .replace("{{CRATER_MASK_SIDE}}", &format!("{SOLE_MASK_SIDE}"))
        .replace("{{CRATER_PRINT_RIM}}", &format!("{PRINT_RIM:?}"))
        .replace("{{CRATER_SCRAPE_MOST}}", &format!("{SCRAPE_MOST:?}"))
        .replace("{{CRATER_SCRAPE_STEPS}}", &format!("{SCRAPE_STEPS}"))
        .replace("{{CRATER_FAR_PRINTS}}", &format!("{}u", far_prints()))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn crater(x: f64, z: f64, radius: f32) -> TerrainCrater {
        TerrainCrater {
            at: [x, z],
            height: -120.0,
            radius,
            depth: 30.0,
            seed: 7,
            scorch: 0.5,
            bend: 2.0,
            cavity: 0.25,
            dirt: 1.0,
            print: None,
        }
    }

    /// **A footprint's record** (ADR 0200): its flag in the depth's sign,
    /// its mask's slot over its seed's low half, its way along the sole as
    /// two signed shares, its radius its corners' reach over [`REACH`]; a
    /// crater's words are as before, whatever its seed.
    #[test]
    fn a_footprint_is_flagged_in_its_depth() {
        let origin = origin_about([0.0, 0.0]);
        let mut print = crater(100.0, 100.0, 180.0);
        print.seed = 0xdead_beef;
        print.depth = 6.0;
        print.print = Some(mercs_render::device::SolePrint {
            mask: 3,
            along: [0.6, -0.8],
            drag: [0.0, 0.0],
        });
        let words = pack(&[print], origin);
        assert_eq!(words[3], 6.0f32.to_bits() | PRINT_FLAG);
        assert_eq!(words[4], (3 << 16) | 0xbeef);
        let a = (words[5] & 0xffff) as u16 as i16;
        let b = (words[5] >> 16) as u16 as i16;
        assert_eq!((a, b), (19_660, -26_214));
        assert!((f32::from_bits(words[2]) * REACH - 180.0).abs() < 1e-3);
        // A print's drag is none: its dirt's word as before (zero).
        assert_eq!(words[9], 0);
        // **A scrape** (ADR 0200's *Scrapes*): its drag in the dirt's word,
        // two signed shares of the longest.
        print.print = Some(mercs_render::device::SolePrint {
            mask: 3,
            along: [0.6, -0.8],
            drag: [SCRAPE_MOST * 0.25, -SCRAPE_MOST * 0.5],
        });
        let words = pack(&[print], origin);
        let a = (words[9] & 0xffff) as u16 as i16;
        let b = (words[9] >> 16) as u16 as i16;
        assert_eq!((a, b), (8_192, -16_384));
        let mut plain = crater(100.0, 100.0, 180.0);
        plain.seed = 0xdead_beef;
        let words = pack(&[plain], origin);
        assert_eq!((words[3], words[4]), (30.0f32.to_bits(), 0xdead_beef));
        assert_eq!(f32::from_bits(words[2]), 180.0);
    }

    /// **The masks' words** (ADR 0200): the halves, then the profile's
    /// bytes four to a word, the first lowest: the bare ground away from
    /// the sole, 255 inside it, a ridge (below the bare ground's byte)
    /// just outside its edge; past [`MASK_SLOTS`] none; and they lie past
    /// every word [`pack`] writes.
    #[test]
    fn the_masks_lie_past_the_lists() {
        let side = SOLE_MASK_SIDE;
        // A square sole 20 texels across in the middle.
        let texels: Vec<u8> = (0..side * side)
            .map(|k| {
                let (i, j) = (k % side, k / side);
                if (22..42).contains(&i) && (22..42).contains(&j) {
                    255
                } else {
                    0
                }
            })
            .collect();
        let mask = SoleMask {
            half: [150.0, 60.0],
            texels,
        };
        let words = mask_words(&[mask.clone(), mask.clone()]);
        assert_eq!(words.len(), 2 * MASK_WORDS);
        assert_eq!(f32::from_bits(words[0]), 150.0);
        assert_eq!(f32::from_bits(words[1]), 60.0);
        let byte = |k: usize| (words[4 + k / 4] >> (8 * (k % 4))) & 255;
        let bare = ((PRINT_RIM / (1.0 + PRINT_RIM)) * 255.0).round() as u32;
        assert_eq!(byte(0), bare);
        assert_eq!(byte(32 * side + 32), 255);
        // Just outside the sole's edge, the ridge: pushed up.
        assert!(byte(32 * side + 20) < bare, "{}", byte(32 * side + 20));
        assert_eq!(byte(32 * side + 16), bare);
        assert_eq!(words[MASK_WORDS + 4], words[4]);
        let many = vec![mask; MASK_SLOTS + 3];
        assert_eq!(mask_words(&many).len(), MASK_SLOTS * MASK_WORDS);
        assert_eq!(WORDS, MASKS + MASK_SLOTS * MASK_WORDS);
    }

    /// **A crater is listed in each cell its reach touches**, and only
    /// there; its record is about the grid's origin.
    #[test]
    fn a_crater_is_listed_where_it_reaches() {
        let origin = origin_about([10_000.0, -5_000.0]);
        assert_eq!(origin, [9_600.0 - 32.0 * CELL, -6_400.0 - 32.0 * CELL]);
        // In the middle of a cell, reaching none of its neighbours.
        let middle = [origin[0] + 10.5 * FINE_CELL, origin[1] + 20.5 * FINE_CELL];
        let words = pack(&[crater(middle[0], middle[1], 100.0)], origin);
        assert_eq!(words.len(), HEADERS + FINE_GRID * FINE_GRID + 1);
        let listed: Vec<usize> = (0..FINE_GRID * FINE_GRID)
            .filter(|c| words[HEADERS + c] != 0)
            .collect();
        assert_eq!(listed, vec![20 * FINE_GRID + 10]);
        let header = words[HEADERS + 20 * FINE_GRID + 10];
        assert_eq!(header & 255, 1);
        assert_eq!(words[(header >> 8) as usize], 0);
        assert_eq!(f32::from_bits(words[0]), (10.5 * FINE_CELL) as f32);
        assert_eq!(f32::from_bits(words[1]), (20.5 * FINE_CELL) as f32);
        assert_eq!(f32::from_bits(words[2]), 100.0);
        assert_eq!(words[4], 7);
        assert_eq!(f32::from_bits(words[5]), 0.5);
        assert_eq!(f32::from_bits(words[6]), 2.0);
        assert_eq!(f32::from_bits(words[7]), 0.25);
        assert_eq!(f32::from_bits(words[8]), -120.0);
        // The dirt's share in the bowl (2026-11-04).
        assert_eq!(f32::from_bits(words[9]), 1.0);
        // On a corner of four cells: in all four.
        let corner = [origin[0] + 5.0 * FINE_CELL, origin[1] + 5.0 * FINE_CELL];
        let words = pack(&[crater(corner[0], corner[1], 100.0)], origin);
        let listed: Vec<usize> = (0..FINE_GRID * FINE_GRID)
            .filter(|c| words[HEADERS + c] != 0)
            .collect();
        assert_eq!(
            listed,
            vec![
                4 * FINE_GRID + 4,
                4 * FINE_GRID + 5,
                5 * FINE_GRID + 4,
                5 * FINE_GRID + 5
            ]
        );
    }

    /// **Beyond the grid, nothing**; the widest is held to one cell's
    /// reach; past [`MOST`], no more records.
    #[test]
    fn the_grid_holds_what_it_can() {
        let origin = [0.0, 0.0];
        let side = GRID as f64 * CELL;
        assert!(pack(&[crater(-2_000.0, 100.0, 300.0)], origin).is_empty());
        assert!(pack(&[crater(side + 2_000.0, 100.0, 300.0)], origin).is_empty());
        let wide = pack(&[crater(side * 0.5, side * 0.5, 5_000.0)], origin);
        assert_eq!(f32::from_bits(wide[2]), WIDEST);
        let listed = (0..FINE_GRID * FINE_GRID)
            .filter(|c| wide[HEADERS + c] != 0)
            .count();
        assert!(listed <= MOST_CELLS, "{listed}");
        let many: Vec<TerrainCrater> = (0..MOST + 10)
            .map(|k| {
                // In the middle of a cell each, so each is listed once.
                let (i, j) = ((k % 60) as f64 + 0.5, (k / 60) as f64 + 0.5);
                crater(i * FINE_CELL, j * FINE_CELL, 100.0)
            })
            .collect();
        let words = pack(&many, origin);
        assert!(words.len() <= MASKS);
        let counted: u32 = (0..FINE_GRID * FINE_GRID)
            .map(|c| words[HEADERS + c] & 255)
            .sum();
        assert_eq!(counted as usize, MOST);
    }

    /// **Every crater reaching a point is listed in its cell** (the 4 m
    /// cells, ADR 0125's "Cost"), in the records' order, as the shader's
    /// sum reads them: an Arrow IV stress's field and mixed radii, every
    /// 37 cm across it.
    #[test]
    fn every_crater_reaching_a_point_is_in_its_cell() {
        let origin = origin_about([0.0, 0.0]);
        let mut list: Vec<TerrainCrater> = (0..144)
            .map(|k| {
                crater(
                    f64::from(k % 12 - 6) * 800.0,
                    f64::from(k / 12 - 6) * 800.0,
                    340.0,
                )
            })
            .collect();
        list.extend((0..40).map(|k| {
            let r = 100.0 + 40.0 * (k % 9) as f32;
            crater(
                f64::from(k * 173 % 9_000) - 4_500.0,
                f64::from(k * 311 % 9_000) - 4_500.0,
                r,
            )
        }));
        let words = pack(&list, origin);
        let mut x = -5_500.0;
        while x < 5_500.0 {
            let mut z = -5_500.0;
            while z < 5_500.0 {
                let q = [x - origin[0], z - origin[1]];
                let cell = (q[1] / FINE_CELL) as usize * FINE_GRID + (q[0] / FINE_CELL) as usize;
                let header = words[HEADERS + cell];
                let listed = &words[(header >> 8) as usize..][..(header & 255) as usize];
                let reaching: Vec<u32> = (0..list.len() as u32)
                    .filter(|&k| {
                        let record = k as usize * RECORD_WORDS;
                        let d = [
                            q[0] as f32 - f32::from_bits(words[record]),
                            q[1] as f32 - f32::from_bits(words[record + 1]),
                        ];
                        let reach = f32::from_bits(words[record + 2]) * REACH;
                        d[0] * d[0] + d[1] * d[1] < reach * reach
                    })
                    .collect();
                let found: Vec<u32> = listed
                    .iter()
                    .copied()
                    .filter(|k| reaching.contains(k))
                    .collect();
                assert_eq!(found, reaching, "at {x}, {z}");
                assert!(listed.windows(2).all(|w| w[0] < w[1]));
                z += 37.0;
            }
            x += 37.0;
        }
    }

    /// **The ground's shader with the craters parses and validates with
    /// no device** (naga), every variant and both depth forms: a WGSL
    /// error would refuse the ground's pipeline and draw no ground. Only
    /// the Enhanced look presses them.
    pub(crate) fn the_cratered_ground_validates() {
        use super::super::terrain::ground_source;
        let validate = |source: &str, what: &str| {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        };
        for (variant, materials, mips, linear) in [
            ("nearest", false, false, false),
            ("linear", false, true, false),
            ("enhanced", false, true, false),
            ("enhanced", true, true, true),
            ("enhanced", true, false, false),
        ] {
            let source = ground_source(variant, materials, mips, linear);
            assert!(!source.contains("{{"), "{variant}");
            assert!(source.contains("@binding(5) var<storage, read> crater_words"));
            assert_eq!(
                source.contains("let pressed = cratered(in);"),
                variant == "enhanced",
                "{variant}"
            );
            assert_eq!(
                source.contains("colour = crater_dirt_over(colour, albedo, crater_seen"),
                variant == "enhanced",
                "{variant}"
            );
            // The bake read where it holds the fragment (ADR 0125's "Cost").
            assert_eq!(
                source.contains("hit = crater_hit_baked(q, view);"),
                variant == "enhanced",
                "{variant}"
            );
            validate(&source, variant);
        }
        // **The world's faces too** (a terrain sheet, a road): the Enhanced
        // variant reads the words, in either light space.
        for linear in [false, true] {
            let source = super::super::world::shader_source("enhanced")
                .replace("{{MIPS}}", "true")
                .replace("{{LINEAR_LIGHT}}", if linear { "true" } else { "false" })
                .replace("{{EXPOSURE}}", "0.0")
                .replace("{{SHADING_DEBUG}}", "0u");
            assert!(!source.contains("{{"), "world {linear}");
            assert!(source.contains("@binding(5) var<storage, read> crater_words"));
            assert!(source.contains("cratered_face(in, colour.rgb, "));
            // The dirt in the bowl (2026-11-04), read where the ray meets it.
            assert!(source.contains("crater_dirt_over(colour, debug_albedo"));
            assert!(source.contains("crater_hit_at(p.xz - frame.craters.xy"));
            validate(&source, if linear { "world, linear" } else { "world" });
        }
        for filter in ["nearest", "linear"] {
            let source = super::super::world::shader_source(filter);
            assert!(!source.contains("crater_words"), "{filter}");
        }
    }

    /// **The remade terrain sheets read the prints only by the lever** (ADR
    /// 0200's *On the remade sheets*): the world's Enhanced text, as every
    /// upload without the lever builds it, reads none on any face and holds
    /// the one line the patch replaces; the patch adds the sheets' reading
    /// (no binding: the draws and the words are the group's already), the
    /// text validates (alone, over a sheet's band, and as the indexed
    /// meshes' module), and taking the patch back gives the text to the
    /// byte. A plain variant has nothing to patch.
    #[test]
    fn the_sheets_read_the_prints_only_by_the_lever() {
        let validate = |source: &str, what: &str| {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        };
        for linear in [false, true] {
            let source = super::super::world::shader_source("enhanced")
                .replace("{{MIPS}}", "true")
                .replace("{{LINEAR_LIGHT}}", if linear { "true" } else { "false" })
                .replace("{{EXPOSURE}}", "0.0")
                .replace("{{SHADING_DEBUG}}", "0u");
            // Off: the text as it was, reading no print on a face.
            assert_eq!(source.matches(FACE_FIELD).count(), 1);
            assert!(!source.contains("printed_word"));
            assert!(!source.contains("CRATER_PRINTS_NEAR).field"));
            let patched = sheet_prints_patched(&source).expect("cratered_face's line");
            assert!(patched.contains("let printed_word = draws[in.ids.y].gate.w & 255u;"));
            assert!(!patched.contains(FACE_FIELD));
            assert_eq!(patched.replacen(FACE_FIELD_SHEETS, FACE_FIELD, 1), source);
            validate(&patched, if linear { "sheets, linear" } else { "sheets" });
            let banded = super::super::sheet_surface::patched(&source, &[[0.1, 0.3]], None)
                .expect("the band's anchors");
            let banded = sheet_prints_patched(&banded).expect("cratered_face's line");
            validate(&banded, "sheets over a band");
            let meshes = super::super::world::mesh::shader(&banded, false, false)
                .expect("the Enhanced text");
            assert!(meshes.contains("let printed_word = draws[in.ids.y].gate.w & 255u;"));
            validate(&meshes, "sheets, the indexed meshes");
        }
        for filter in ["nearest", "linear"] {
            let source = super::super::world::shader_source(filter);
            assert_eq!(sheet_prints_patched(&source), None, "{filter}");
        }
        // The words: a terrain sheet's run by its low byte, M9's 1 or 2,
        // whatever its band and cover bits; the horizon's and the rest not.
        assert!(is_terrain_sheet(1));
        assert!(is_terrain_sheet(2));
        assert!(is_terrain_sheet(1 | (1 << 9) | (3 << 16)));
        assert!(!is_terrain_sheet(0));
        assert!(!is_terrain_sheet(3));
        assert!(!is_terrain_sheet(1 << 8));
    }
}
