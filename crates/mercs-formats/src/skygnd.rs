//! `SKYGND.PAR`: the per-mission sky and ground parameters, from the install
//! root rather than from the archive.
//!
//! **This is the one input the renderer needs that does not live in `MW2.PRJ`.**
//! It is a plain-text file beside the archive, and the original's parser is at
//! `0x100538A0`. Everything about the record shape below is described in
//! `docs/formats/environment-parameters.md`; what this module adds is a reader,
//! and the reason it exists now is that the sky's *background colour* is
//! authored here and nowhere else.
//!
//! # Why the file, and not a constant
//!
//! The engine paints the whole viewport with a flat colour at the top of every
//! frame — `0x10004DBA` from `0x100473C5`, four screen-space vertices and no
//! texture — and that colour is this file's `sky` key. The backdrop geometry is
//! then blended over it: the panorama ring's own alpha fades to nothing going
//! up, the cloud sheet is a soft mask, and both are pictures *of* something in
//! front of a sky rather than pictures of a sky. **Without this file there is
//! nothing behind them**, which is exactly what the black patches through the
//! clouds were.
//!
//! The compiled fallback does not supply a colour. The three globals live in
//! `.bss` and the fallback branch at `0x10053E67` does not write them, so a
//! missing file or a missing key really does leave the background black in the
//! original too. That is reproduced rather than papered over: [`Sky`] is an
//! `Option` on the record and a caller that has none must decide for itself.
//!
//! # What is parsed and what is only retained
//!
//! Fourteen keys occur across the shipped file's 94 records. Three have traced
//! consumers this project implements — `sky`, `skyAnim` and the ground pair —
//! and the rest are kept as raw text on [`MissionParameters::other`] rather
//! than dropped, because a key that is unread today is not a key that is
//! absent. See `docs/formats/environment-parameters.md` for which of them the
//! original itself never reads.

use serde::Serialize;
use std::collections::BTreeMap;

/// How the original divides an authored `skyAnim` rate into a per-tick one.
///
/// **181, not the 182 the clock runs at.** The divide is at `0x10053E39` on the
/// parsed path and at `0x10053EC1` on the fallback one, against `0x1008822C`.
/// It must not be tidied into the real tick rate: the discrepancy is the
/// original's and reproducing the scroll speed means reproducing it.
pub const SCROLL_RATE_DIVISOR: f32 = 181.0;

/// What the parser divides `tile_ground` by before anything else uses it.
///
/// `tile_scaled = tile_ground / 128`, and the quotient is what the global at
/// `0x1009E808` holds. The compiled fallback stores `39.0625` there directly,
/// which is a `tile_ground` of 5,000 — neither of the two values any shipped
/// record authors.
pub const TILE_DIVISOR: f32 = 128.0;

/// How the ground quad's half-extent is built out of `ground_max`.
///
/// The original evaluates it as two separate doublings — the parser stores
/// `plane_max = ground_max * 2` at `0x1009E80C` and the quad builder multiplies
/// that by the `2.0` at `0x10088220` — so the composite is four. It is written
/// as one constant here and named for what it is, because a reimplementation
/// that keeps the two halves apart has two places to get a factor wrong.
pub const HALF_EXTENT_PER_GROUND_MAX: f32 = 4.0;

/// The ground quad's arithmetic: how far it reaches, and how often its image
/// repeats across that reach.
///
/// **The whole ground path is these two numbers.** The chain is written in the
/// order `0x1005521B` evaluates it, because the intermediate names are what make
/// the final relation legible:
///
/// ```text
/// tile_scaled = tile_ground / 128
/// half_extent = ground_max * 4
/// repeat_span = half_extent / tile_scaled     = 512 * ground_max / tile_ground
/// ```
///
/// **`repeat_span` is inverse to the parameter named for the tile.** A larger
/// authored `tile_ground` gives a *smaller* world tile and a more densely
/// repeated floor. That is counter-intuitive enough to be the likeliest place
/// for a silent factor error, which is why [`GroundExtent::FALLBACK`] exists to
/// check against.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GroundExtent {
    /// Half the quad's side, in world units, about the camera. `640,000` in
    /// every shipped configuration, because `ground_max` is `160,000` in all 94.
    pub half_extent: f32,
    /// The world distance over which the ground image repeats once.
    pub repeat_span: f32,
}

impl GroundExtent {
    /// What the compiled fallback at `0x10053E67` installs, for a mission whose
    /// key the file does not carry.
    ///
    /// **It is a self-check as much as a fallback.** Its `repeat_span` is
    /// `16,384.0` *exactly*, and a reimplementation of the chain that does not
    /// reproduce that from these inputs has the chain wrong. The fallback is
    /// also a distinct configuration rather than a copy of a shipped record: its
    /// `tile_scaled` of `39.0625` is a `tile_ground` of 5,000, which nothing
    /// ships.
    pub const FALLBACK: Self = Self {
        half_extent: 640_000.0,
        repeat_span: 16_384.0,
    };

    /// The chain, from a record's two authored values.
    ///
    /// `None` where either is absent or where `tile_ground` is non-positive —
    /// the original guards the same case from the other end, clearing the
    /// renderer's gate at `0x10053E2F` when the scaled tile is at or below zero,
    /// so a floor that cannot be measured is a floor that is not drawn.
    #[must_use]
    pub fn new(ground_max: f32, tile_ground: f32) -> Option<Self> {
        let tile_scaled = tile_ground / TILE_DIVISOR;
        if !tile_scaled.is_finite() || tile_scaled <= 0.0 || !ground_max.is_finite() {
            return None;
        }
        let half_extent = ground_max * HALF_EXTENT_PER_GROUND_MAX;
        Some(Self {
            half_extent,
            repeat_span: half_extent / tile_scaled,
        })
    }
}

/// The whole file: mission key to record, in the order the file lists them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Parameters {
    pub missions: Vec<MissionParameters>,
}

impl Parameters {
    /// The record for a **four-character mission key**.
    ///
    /// The key gate is exact: a mission whose key is absent gets no record, and
    /// the original installs its compiled fallbacks rather than the previous
    /// mission's values. Matching is case-insensitive because the archive's
    /// resource names and this file's keys are not authored by the same tool.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&MissionParameters> {
        self.missions
            .iter()
            .find(|record| record.mission.eq_ignore_ascii_case(key))
    }

    /// The record for a **scene name**, which carries its mission key in its
    /// first four characters — `bet1scn1` is mission `bet1`.
    ///
    /// Measured rather than assumed: all 94 keys in the shipped file are the
    /// leading four characters of scene names in the archive.
    #[must_use]
    pub fn for_scene(&self, scene: &str) -> Option<&MissionParameters> {
        let key = scene.get(..MISSION_KEY_LEN)?;
        self.get(key)
    }
}

/// A mission key is exactly four characters.
pub const MISSION_KEY_LEN: usize = 4;

/// One mission's record.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MissionParameters {
    pub mission: String,
    /// The flat colour the whole viewport is filled with before the frame is
    /// drawn. `None` for the 14 shipped records that author no `sky` key.
    pub sky: Option<Sky>,
    /// The sky texture's scroll rates, **as authored** — per second, not per
    /// tick. Divide by [`SCROLL_RATE_DIVISOR`].
    pub sky_animation: Option<[f32; 2]>,
    /// The ground image's tiling parameter. Inverse to the tile it names; see
    /// `docs/formats/environment-parameters.md`.
    pub tile_ground: Option<f32>,
    /// The ground quad's authored extent.
    pub ground_max: Option<f32>,
    /// Every other key, verbatim, in the file's own spelling.
    pub other: BTreeMap<String, String>,
}

/// One of the two authored fixed lights (RGB over 255, direction or position).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuthoredLight {
    pub colour: [f32; 3],
    pub vector: [f32; 3],
    pub point: bool,
}

impl MissionParameters {
    /// The ambient and two fixed lights, present only when all three keys parse.
    #[must_use]
    pub fn scene_lights(&self) -> Option<([f32; 3], [AuthoredLight; 2])> {
        fn triple(fields: &mut std::str::Split<'_, char>) -> Option<[f32; 3]> {
            let mut next = || {
                let v: f32 = fields.next()?.trim().parse().ok()?;
                v.is_finite().then_some(v)
            };
            Some([next()?, next()?, next()?])
        }
        let ambient = triple(&mut self.other.get("amb")?.split(','))?.map(|c| c / 255.);
        let light = |key: &str| -> Option<AuthoredLight> {
            let mut fields = self.other.get(key)?.split(',');
            let colour = triple(&mut fields)?.map(|c| c / 255.);
            let point = fields.next()?.trim() == "P";
            let vector = triple(&mut fields)?;
            Some(AuthoredLight {
                colour,
                vector,
                point,
            })
        };
        Some((ambient, [light("wa")?, light("wb")?]))
    }

    /// The ground quad's extent and tiling, or [`GroundExtent::FALLBACK`] where
    /// this record authors neither value.
    ///
    /// **A record with one of the two and not the other gets the fallback for
    /// both**, rather than a mixture. The original's two selection gates are
    /// per *record*, not per field: a mission whose key is absent installs the
    /// whole compiled set, and no shipped record is missing either value, so a
    /// half-authored record is a case the original never meets and any handling
    /// of it is invented. Taking the fallback whole is the invention that keeps
    /// the chain's two inputs from coming from two different configurations.
    #[must_use]
    pub fn ground_extent(&self) -> GroundExtent {
        match (self.ground_max, self.tile_ground) {
            (Some(ground_max), Some(tile_ground)) => {
                GroundExtent::new(ground_max, tile_ground).unwrap_or(GroundExtent::FALLBACK)
            }
            _ => GroundExtent::FALLBACK,
        }
    }

    /// The two scroll rates converted to the per-tick quantity the accumulator
    /// adds, or `None` where the record authors none.
    #[must_use]
    pub fn scroll_per_tick(&self) -> Option<[f32; 2]> {
        self.sky_animation
            .map(|rates| rates.map(|rate| rate / SCROLL_RATE_DIVISOR))
    }

    /// The `fog=r,g,b` key: the colour the device fogs the world towards.
    ///
    /// **Its consumer is the plugin configuration block.** The parser stores
    /// the three fields at `0x1010822C`, `0x10108228` and `0x10108224`, and
    /// the device start-up at `0x1004718A` packs them as
    /// `0x40000000 | first << 16 | second << 8 | third` into the block's
    /// `+0x14`, the packed fog colour of
    /// `docs/reverse-engineering/renderer-plugin-interface.md`. The same
    /// order the `sky` key takes, so the first field is red. `None` for a
    /// record that authors no key; the compiled fallback leaves the three
    /// globals at zero, which is black.
    #[must_use]
    pub fn fog_colour(&self) -> Option<[u8; 3]> {
        let value = self.other.get("fog")?;
        let mut fields = value.split(',');
        let mut next = || -> Option<u8> {
            let field: i32 = fields.next()?.trim().parse().ok()?;
            Some(field.clamp(0, 255) as u8)
        };
        Some([next()?, next()?, next()?])
    }

    /// The `density=a,b,c` key, **as authored**, whose three fields the frame's
    /// fog law reads: see [`MissionParameters::fog_distance`] and
    /// [`MissionParameters::fog_scale`] for what each does.
    #[must_use]
    pub fn density(&self) -> Option<[f32; 3]> {
        let value = self.other.get("density")?;
        let mut fields = value.split(',');
        let mut next = || -> Option<f32> { fields.next()?.trim().parse().ok() };
        Some([next()?, next()?, next()?])
    }

    /// The depth at which the fog is complete, in world units: **twice the
    /// third `density` field.**
    ///
    /// The parser stores that field at `0x1010821C` and `0x10053ADC` doubles
    /// it in place (`fmul [0x10088220]`, a `2.0`). Every device vertex's fog
    /// byte is then `ftol((1 − min(depth / this, 1)) × scale × 255)` at
    /// `0x1005657E`–`0x100565F2` (the model path) and again in the sprite
    /// dispatcher's arms, and the device reads the byte as visibility —
    /// `alpha = 255 − fog` in `docs/formats/render-vertex.md`. `Some(0.0)`
    /// is a real authored case (the five `-0.005,0.1,0` records): at zero the
    /// depth term is skipped and the byte is the scale alone. `None` where
    /// the key is absent, which the compiled fallback (`0x10053EE5`) also
    /// leaves at zero.
    #[must_use]
    pub fn fog_distance(&self) -> Option<f32> {
        self.density().map(|d| d[2] * 2.0)
    }

    /// The fog byte's scale, `0..=1`, from the first two `density` fields
    /// and the camera's height, as `0x1006A594`–`0x1006A63D` computes it into
    /// the view block's `+0xE0` at every view set-up:
    ///
    /// ```text
    /// scale = 1
    /// if a != 0:
    ///     if camera_y > 0:
    ///         s = a / camera_y        if a > 0
    ///         s = -a * camera_y       otherwise
    ///         if s < b: scale = b  else if s < 1: scale = s
    ///     else if a < 0:
    ///         scale = b
    /// ```
    ///
    /// So on the twenty-two `24000,0,128000` maps the fog is at full strength
    /// below 24,000 units and thins nothing above it — a scale below one makes
    /// **more** fog, not less, because the byte it scales is visibility. No
    /// shipped record puts a camera where the branch matters in ordinary play;
    /// it is carried so a jump reads as the original's would.
    #[must_use]
    pub fn fog_scale(&self, camera_y: f32) -> f32 {
        let Some([a, b, _]) = self.density() else {
            return 1.0;
        };
        if a == 0.0 {
            return 1.0;
        }
        if camera_y > 0.0 {
            let s = if a > 0.0 { a / camera_y } else { -a * camera_y };
            if s < b {
                b
            } else if s < 1.0 {
                s
            } else {
                1.0
            }
        } else if a < 0.0 {
            b
        } else {
            1.0
        }
    }
}

/// The background colour, in the channel order the fill call submits.
///
/// **The order is read rather than assumed.** The parser stores the three
/// authored fields into globals that the packer at `0x10053D3A` combines as
/// `(first << 16) | (second << 8) | third`, and the frame's fill at
/// `0x100473B4` pushes them into a vertex whose colour bytes run R, G, B, A in
/// ascending memory order. So the first authored field is red. The shipped data
/// agrees: 61 of the 94 records author `64,64,255`, which is a blue sky under
/// this reading and a red one under the other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Sky {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Sky {
    #[must_use]
    pub fn rgb(self) -> [u8; 3] {
        [self.red, self.green, self.blue]
    }
}

/// Parse the file.
///
/// **Nothing here can fail on shipped data and nothing here rejects a line.**
/// The original's parser skips what it does not recognise and this does the
/// same: a line that opens no `mission=` record contributes nothing, and a key
/// whose value does not convert is retained as text on [`MissionParameters::other`]
/// rather than discarded. A stricter reader would turn a comment or a future
/// key into a hard failure on a file this project does not own.
///
/// The text is decoded as Latin-1 rather than UTF-8 for the same reason: the
/// shipped file is ASCII, but a reader that panics or truncates on one high
/// byte in a comment would be trading a real failure for an imagined one.
#[must_use]
pub fn parse(bytes: &[u8]) -> Parameters {
    let mut missions = Vec::new();
    for line in bytes.split(|byte| *byte == b'\n') {
        let text: String = line
            .iter()
            .map(|byte| char::from(*byte))
            .filter(|c| *c != '\r')
            .collect();
        // A comment, a blank line, or anything that is not a record.
        let trimmed = text.trim_start();
        if !trimmed.starts_with("mission=") {
            continue;
        }
        let mut record = MissionParameters::default();
        for token in trimmed.split_ascii_whitespace() {
            let Some((key, value)) = token.split_once('=') else {
                continue;
            };
            match key {
                "mission" => record.mission = value.to_ascii_lowercase(),
                "sky" => record.sky = parse_sky(value),
                "skyAnim" => record.sky_animation = parse_pair(value),
                "tile_ground" => record.tile_ground = value.parse().ok(),
                "ground_max" => record.ground_max = value.parse().ok(),
                _ => {
                    record.other.insert(key.to_owned(), value.to_owned());
                }
            }
        }
        if !record.mission.is_empty() {
            missions.push(record);
        }
    }
    Parameters { missions }
}

/// `r,g,b`, each clamped to a byte.
///
/// Clamped rather than refused: the fill submits these as vertex colour bytes,
/// so a value outside `0..=255` has a defined destination and no way to signal
/// an error to. No shipped record needs the clamp.
fn parse_sky(value: &str) -> Option<Sky> {
    let mut fields = value.split(',');
    let mut next = || -> Option<u8> {
        let field: i32 = fields.next()?.trim().parse().ok()?;
        Some(field.clamp(0, 255) as u8)
    };
    let (red, green, blue) = (next()?, next()?, next()?);
    Some(Sky { red, green, blue })
}

/// `a,b` as floats. The shipped values are written `.01` with no leading zero,
/// which Rust's own float parser accepts.
fn parse_pair(value: &str) -> Option<[f32; 2]> {
    let mut fields = value.split(',');
    let mut next = || -> Option<f32> { fields.next()?.trim().parse().ok() };
    Some([next()?, next()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    /// The fog keys read as the frame's law reads them: the colour in `sky`
    /// order, the distance doubled, and the scale from the first two density
    /// fields against the camera's height.
    #[test]
    fn the_fog_keys_read_as_the_frame_reads_them() {
        let parsed = parse(b"mission=lut4 fog=40,5,0 density=4000,0,128000 sky=64,64,255\n");
        let record = parsed.get("lut4").expect("the record");
        assert_eq!(record.fog_colour(), Some([40, 5, 0]));
        assert_eq!(record.density(), Some([4000.0, 0.0, 128_000.0]));
        assert_eq!(record.fog_distance(), Some(256_000.0));
        // Below the first field's height the scale is one.
        assert_eq!(record.fog_scale(300.0), 1.0);
        // Above it the scale is the ratio, floored at the second field.
        assert_eq!(record.fog_scale(8000.0), 0.5);
        let floored = parse(b"mission=aaaa density=-0.005,0.1,0\n");
        let floored = floored.get("aaaa").expect("the record");
        assert_eq!(floored.fog_distance(), Some(0.0));
        assert_eq!(floored.fog_scale(10.0), 0.1);
        assert_eq!(floored.fog_scale(100.0), 0.5);
        let bare = parse(b"mission=bbbb sky=1,2,3\n");
        let bare = bare.get("bbbb").expect("the record");
        assert_eq!(bare.fog_colour(), None);
        assert_eq!(bare.fog_distance(), None);
        assert_eq!(bare.fog_scale(1.0), 1.0);
    }

    const SAMPLE: &str = "\
#***********************#
#       A COMMENT       #

mission=aaa1 tile_ground=7000 ground_max=160000 sky=64,64,255 skyAnim=.01,.05 fog=234,213,193
mission=aaa2 tile_ground=15000 ground_max=160000 skyAnim=0,0
  mission=aaa3 sky=251,113,45
not a record at all sky=1,2,3
";

    fn sample() -> Parameters {
        parse(SAMPLE.as_bytes())
    }

    /// Audit step: 4 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_sample_records_hold() {
        // only_a_line_that_opens_a_mission_becomes_a_record
        // A line that opens no record contributes nothing, and neither does a
        // comment. The trailing line is the one that matters: it carries a `sky`
        // key and must not become a record, or a stray line in a file this project
        // does not own would author the sky.
        {
            let parsed = sample();
            let keys: Vec<&str> = parsed.missions.iter().map(|m| m.mission.as_str()).collect();
            assert_eq!(
                keys,
                ["aaa1", "aaa2", "aaa3"],
                "only_a_line_that_opens_a_mission_becomes_a_record"
            );
        }
        // the_first_authored_colour_field_is_red
        // The first authored field is red. Under the other reading `64,64,255`
        // would be a red sky, which is why the asymmetric record is the one
        // asserted rather than the common one.
        {
            let parsed = sample();
            assert_eq!(
                parsed.get("aaa3").and_then(|m| m.sky).map(Sky::rgb),
                Some([251, 113, 45]),
                "the_first_authored_colour_field_is_red"
            );
        }
        // a_record_with_no_sky_key_authors_no_background
        // A record with no `sky` key authors no background, and that is a real
        // case: 14 of the 94 shipped records are in it. It must not silently
        // become black, because black is a colour a record *can* author and the
        // two want different handling from a caller.
        {
            let parsed = sample();
            assert_eq!(
                parsed.get("aaa2").and_then(|m| m.sky),
                None,
                "a_record_with_no_sky_key_authors_no_background"
            );
            assert!(
                parsed.get("aaa2").is_some(),
                "a_record_with_no_sky_key_authors_no_background: the record itself is there"
            );
        }
        // a_scene_name_resolves_through_its_first_four_characters
        // A scene name carries its mission key in its first four characters, and a
        // name too short to hold one asks for nothing rather than panicking.
        {
            let parsed = sample();
            assert_eq!(
                parsed.for_scene("aaa1scn1").map(|m| m.mission.as_str()),
                Some("aaa1"),
                "a_scene_name_resolves_through_its_first_four_characters"
            );
            assert!(
                parsed.for_scene("aa").is_none(),
                "a_scene_name_resolves_through_its_first_four_characters"
            );
            assert!(
                parsed.for_scene("").is_none(),
                "a_scene_name_resolves_through_its_first_four_characters"
            );
        }
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_sample_fields_hold() {
        // the_scroll_rates_convert_on_the_originals_divisor
        // The rates are authored per second and consumed per tick, and the divisor
        // is the original's 181 rather than the clock's 182.
        {
            let parsed = sample();
            let per_tick = parsed
                .get("aaa1")
                .and_then(MissionParameters::scroll_per_tick)
                .expect("aaa1 authors a rate");
            assert!(
                (per_tick[0] - 0.01 / 181.0).abs() < 1e-9,
                "the_scroll_rates_convert_on_the_originals_divisor"
            );
            assert!(
                (per_tick[1] - 0.05 / 181.0).abs() < 1e-9,
                "the_scroll_rates_convert_on_the_originals_divisor"
            );
        }
        // an_unconsumed_key_is_kept_as_text
        // Keys with no consumer yet are retained rather than dropped.
        {
            let parsed = sample();
            assert_eq!(
                parsed.get("aaa1").and_then(|m| m.other.get("fog")),
                Some(&"234,213,193".to_owned()),
                "an_unconsumed_key_is_kept_as_text"
            );
            // The keys with readers are not also duplicated into the bag, or a
            // caller could read one value from two places and get two answers.
            assert!(
                !parsed.get("aaa1").unwrap().other.contains_key("sky"),
                "an_unconsumed_key_is_kept_as_text"
            );
        }
        // a_record_without_the_pair_falls_back_whole
        // A record authoring both values gets its own chain; one authoring neither
        // gets the compiled fallback whole.
        {
            let parsed = sample();
            let authored = parsed.get("aaa1").expect("aaa1").ground_extent();
            assert!(
                (authored.repeat_span - 11_702.857).abs() < 0.01,
                "a_record_without_the_pair_falls_back_whole"
            );
            assert_eq!(
                parsed.get("aaa3").expect("aaa3").ground_extent(),
                GroundExtent::FALLBACK,
                "a_record_without_the_pair_falls_back_whole: aaa3 authors neither value"
            );
        }
    }

    /// Matching is case-insensitive on both sides.
    fn a_mission_key_matches_whatever_case_it_is_asked_in() {
        let parsed = parse(b"mission=BeT1 sky=1,2,3\n");
        assert_eq!(
            parsed.get("bet1").and_then(|m| m.sky).map(Sky::rgb),
            Some([1, 2, 3])
        );
        assert_eq!(
            parsed.get("BET1").and_then(|m| m.sky).map(Sky::rgb),
            Some([1, 2, 3])
        );
    }

    /// A malformed value keeps the record rather than losing it. The original's
    /// parser has no way to report one either.
    fn a_value_that_does_not_convert_does_not_lose_the_record() {
        let parsed = parse(b"mission=aaa1 sky=64,64 tile_ground=nonsense\n");
        let record = parsed.get("aaa1").expect("the record survives");
        assert_eq!(record.sky, None, "two fields is not a colour");
        assert_eq!(record.tile_ground, None);
    }

    /// Empty input is an empty file, not an error.
    fn an_empty_file_parses_to_no_missions() {
        assert_eq!(parse(b""), Parameters::default());
    }

    /// **The self-check the specification names.** The compiled fallback's two
    /// inputs produce a `repeat_span` of exactly `16,384.0`, and a chain that
    /// does not reproduce that is wrong somewhere. Asserted bit-exactly rather
    /// than within a tolerance, because a power of two is what makes the check
    /// worth having.
    fn the_compiled_fallbacks_repeat_span_is_exactly_sixteen_kilo() {
        // `tile_scaled` 39.0625 is a `tile_ground` of 5,000; `plane_max` 320,000
        // is a `ground_max` of 160,000.
        let chain = GroundExtent::new(160_000.0, 5_000.0).expect("a positive tile");
        assert_eq!(chain.repeat_span, 16_384.0);
        assert_eq!(chain.half_extent, 640_000.0);
        assert_eq!(chain, GroundExtent::FALLBACK);
    }

    /// **The quad is the same size in every shipped mission**, because
    /// `ground_max` is 160,000 in all 94 records. The only authored variation in
    /// the whole ground path is the two-valued `tile_ground`, and it moves the
    /// tiling alone.
    fn every_shipped_configuration_reaches_the_same_extent() {
        let dense = GroundExtent::new(160_000.0, 15_000.0).expect("86 records");
        let sparse = GroundExtent::new(160_000.0, 7_000.0).expect("8 records");
        assert_eq!(dense.half_extent, 640_000.0);
        assert_eq!(sparse.half_extent, 640_000.0);
        assert!((dense.repeat_span - 5_461.333).abs() < 0.01);
        assert!((sparse.repeat_span - 11_702.857).abs() < 0.01);
    }

    /// **The parameter named for the tile is inverse to the tile.** The larger
    /// authored value gives the smaller world tile, and a reimplementation that
    /// gets this the right way round only by accident would pass every other
    /// test here.
    fn a_larger_authored_tile_repeats_more_densely() {
        let dense = GroundExtent::new(160_000.0, 15_000.0).expect("a positive tile");
        let sparse = GroundExtent::new(160_000.0, 7_000.0).expect("a positive tile");
        assert!(
            dense.repeat_span < sparse.repeat_span,
            "tile_ground 15,000 spans {} and 7,000 spans {}",
            dense.repeat_span,
            sparse.repeat_span
        );
    }

    /// A tile that cannot be divided by is no chain at all, which is the same
    /// answer the original reaches by clearing its own gate.
    fn a_non_positive_tile_yields_no_chain() {
        assert_eq!(GroundExtent::new(160_000.0, 0.0), None);
        assert_eq!(GroundExtent::new(160_000.0, -1.0), None);
    }

    /// **The tests' audit, 2026-12-09: 7 tests folded into one table** of
    /// independent rows (the facts of `parse` and `GroundExtent`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_parameters_file_and_the_ground_extent_read_as_these_rows_say() {
        run_rows(&[
            (
                "a_mission_key_matches_whatever_case_it_is_asked_in",
                a_mission_key_matches_whatever_case_it_is_asked_in,
            ),
            (
                "a_value_that_does_not_convert_does_not_lose_the_record",
                a_value_that_does_not_convert_does_not_lose_the_record,
            ),
            (
                "an_empty_file_parses_to_no_missions",
                an_empty_file_parses_to_no_missions,
            ),
            (
                "the_compiled_fallbacks_repeat_span_is_exactly_sixteen_kilo",
                the_compiled_fallbacks_repeat_span_is_exactly_sixteen_kilo,
            ),
            (
                "every_shipped_configuration_reaches_the_same_extent",
                every_shipped_configuration_reaches_the_same_extent,
            ),
            (
                "a_larger_authored_tile_repeats_more_densely",
                a_larger_authored_tile_repeats_more_densely,
            ),
            (
                "a_non_positive_tile_yields_no_chain",
                a_non_positive_tile_yields_no_chain,
            ),
        ]);
    }
}
