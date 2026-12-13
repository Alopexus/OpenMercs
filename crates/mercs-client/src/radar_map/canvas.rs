//! **The dash radar's canvas drawn for less** (K8; the owner's Q17 of stage
//! 11: "Worth it, measure it and see how it performs").
//!
//! The dash's centre display drew its radar page as about eleven layers of
//! its 512 by 384 pixels every frame, about 2.2 M pixels shaded (K7). Most
//! of them were quads far larger than what they draw: the page's black and
//! the field's ground, each the whole page; the contours' map twice, a
//! channel each; the pulse's seven rings, each a square round its circle;
//! the frame's outline, a rectangle for a line round its edge; the reach's
//! rings. [`LEVER`] draws it in three parts, each its own word:
//!
//! - **`still`, the ground kept**: the page's black and the field's ground,
//!   which stand from frame to frame, drawn once into a canvas of their own
//!   (`hardware/instrument.rs`, the device's still canvas) and copied under
//!   the rest each frame; drawn again only when their bytes change. Exact.
//! - **`tiles`, the quads cut**: an arc's, a stroked rectangle's and a long
//!   line's quad cut into the rows of tiles its shape can reach
//!   (`crate::instrument::Canvas::trim`), and the contours' map into the
//!   tiles where it holds a line. The shader covers each pixel by its own
//!   place and the instance's numbers alone, and a pixel a shape cannot
//!   reach is covered by none, so the pixels are the same. Exact.
//! - **`one-map`, the map in one**: the contours' two channels, the minor
//!   lines and the major, read by one instance in place of two, the major
//!   over the minor in the shader rather than in the blend. A pixel where
//!   both channels hold a line rounds once instead of twice: some of the
//!   radar's pixels move by a level.
//!
//! `MERCS_RADAR_CANVAS=off` draws the page as before; `on` (the default)
//! all three; a list (`still,tiles`) the parts named.
//!
//! **The census** ([`CENSUS`]): every frame the radar page is drawn, each of
//! its layers' instances and the pixels their quads cover (what the device
//! shades), whether the layer's bytes changed from the frame before, the
//! still ground and whether the device kept it, and how the player moved.
//! `tools/world-review/radar_census_table.py` summarises the file.

use crate::instrument::{Canvas, Instance};
use std::io::Write;

/// The lever: `off`, `on`, or the parts named, `still`, `tiles`, `one-map`.
pub const LEVER: &str = "MERCS_RADAR_CANVAS";

/// **`MERCS_RADAR_CENSUS=<file>`**: a JSON line a frame the radar page is
/// drawn ([`Census`]).
pub const CENSUS: &str = "MERCS_RADAR_CENSUS";

/// Which of the savings [`LEVER`] draws with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Parts {
    pub still: bool,
    pub tiles: bool,
    pub one_map: bool,
}

impl Parts {
    pub const ALL: Parts = Parts {
        still: true,
        tiles: true,
        one_map: true,
    };
    pub const NONE: Parts = Parts {
        still: false,
        tiles: false,
        one_map: false,
    };

    /// The parts a lever's word names: none for `off`, all for none or
    /// `on`, else each word of a list (an unknown word adds nothing).
    #[must_use]
    pub fn of(word: Option<&str>) -> Parts {
        let Some(word) = word.map(|w| w.trim().to_ascii_lowercase()) else {
            return Parts::ALL;
        };
        match word.as_str() {
            "" | "on" | "1" | "all" => Parts::ALL,
            "off" | "0" | "none" | "before" => Parts::NONE,
            list => {
                let mut parts = Parts::NONE;
                for part in list.split(',').map(str::trim) {
                    match part {
                        "still" => parts.still = true,
                        "tiles" => parts.tiles = true,
                        "one-map" | "one_map" | "onemap" => parts.one_map = true,
                        _ => {}
                    }
                }
                parts
            }
        }
    }
}

/// The parts this process draws with ([`LEVER`]), read once.
#[must_use]
pub fn parts() -> Parts {
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    *PARTS.get_or_init(|| {
        let parts = Parts::of(std::env::var(LEVER).ok().as_deref());
        println!(
            "radar canvas: the ground kept {}, the quads cut {}, the map in one {} ({LEVER}, K8)",
            parts.still, parts.tiles, parts.one_map
        );
        parts
    })
}

/// **Where the player stood** for the census: the plan's `x` and `z`, the
/// heading, the torso's twist and the radar's range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Player {
    pub at: [f32; 2],
    pub heading: f32,
    pub twist: f32,
    pub range: f32,
}

/// **The census's state**: its file, its frames, each layer's last bytes'
/// hash, the still ground's, and where the player last stood.
pub struct Census {
    out: std::io::BufWriter<std::fs::File>,
    frame: u64,
    last: Vec<(&'static str, u64)>,
    last_still: Option<u64>,
    last_player: Option<Player>,
}

impl Census {
    /// The census [`CENSUS`] asks for, if it does and its file opens.
    #[must_use]
    pub fn of_environment() -> Option<Census> {
        let path = std::env::var(CENSUS)
            .ok()
            .filter(|p| !p.trim().is_empty())?;
        match std::fs::File::create(path.trim()) {
            Ok(file) => Some(Census {
                out: std::io::BufWriter::new(file),
                frame: 0,
                last: Vec::new(),
                last_still: None,
                last_player: None,
            }),
            Err(e) => {
                eprintln!("radar canvas: the census's file {path} would not open ({e})");
                None
            }
        }
    }

    /// **One frame of the radar page**: `canvas` as drawn, `still` the
    /// instances of its still ground the device is handed (0 for none),
    /// `player` where the player stood, `tick` the mission's.
    pub fn record(&mut self, canvas: &Canvas<'_>, still: usize, player: Player, tick: i32) {
        let instances = &canvas.instances;
        let mut starts: Vec<(usize, &'static str)> = canvas.layers.clone();
        starts.retain(|(at, _)| *at <= instances.len());
        let mut rows = Vec::new();
        let mut hashes = Vec::new();
        for (k, &(from, name)) in starts.iter().enumerate() {
            let to = starts.get(k + 1).map_or(instances.len(), |n| n.0).max(from);
            let layer = &instances[from..to];
            let hash = hash_of(canvas, layer);
            let changed = self
                .last
                .iter()
                .find(|(n, _)| *n == name)
                .is_none_or(|(_, h)| *h != hash);
            rows.push(format!(
                "{{\"name\":\"{name}\",\"n\":{},\"px\":{},\"changed\":{changed}}}",
                layer.len(),
                pixels(layer)
            ));
            hashes.push((name, hash));
        }
        let held = &instances[..still.min(instances.len())];
        let still_hash = (!held.is_empty()).then(|| hash_of(canvas, held));
        let kept = still_hash.is_some() && still_hash == self.last_still;
        let still_px = pixels(held);
        let all_px = pixels(instances);
        let drawn = if kept { all_px - still_px } else { all_px };
        let copied = if held.is_empty() {
            0
        } else {
            4 * u64::from(canvas.size.0) * u64::from(canvas.size.1)
        };
        let (moved, turned, twisted, ranged) = match self.last_player {
            Some(last) => (
                (player.at[0] - last.at[0]).hypot(player.at[1] - last.at[1]),
                (player.heading - last.heading).abs(),
                (player.twist - last.twist).abs(),
                player.range != last.range,
            ),
            None => (0.0, 0.0, 0.0, false),
        };
        let pulse = starts
            .iter()
            .enumerate()
            .find(|(_, (_, n))| *n == "pulse")
            .is_some_and(|(k, &(from, _))| {
                starts.get(k + 1).map_or(instances.len(), |n| n.0) > from
            });
        let line = format!(
            "{{\"frame\":{},\"tick\":{tick},\"w\":{},\"h\":{},\"player\":{{\"moved\":{moved},\"turned\":{turned},\"twisted\":{twisted},\"ranged\":{ranged}}},\"pulse\":{pulse},\"layers\":[{}],\"still\":{{\"n\":{},\"px\":{still_px},\"kept\":{kept}}},\"drawn_px\":{drawn},\"copied_bytes\":{copied}}}",
            self.frame,
            canvas.size.0,
            canvas.size.1,
            rows.join(","),
            held.len(),
        );
        if writeln!(self.out, "{line}").is_err() {
            eprintln!("radar canvas: the census could not be written");
        }
        if self.frame % 600 == 0 {
            let _ = self.out.flush();
        }
        self.frame += 1;
        self.last = hashes;
        self.last_still = still_hash;
        self.last_player = Some(player);
    }
}

impl Drop for Census {
    fn drop(&mut self) {
        let _ = self.out.flush();
    }
}

/// The pixels the quads of `instances` cover: what the device shades.
#[must_use]
pub fn pixels(instances: &[Instance]) -> u64 {
    instances
        .iter()
        .map(|i| ((i.quad[2] - i.quad[0]).max(0.0) * (i.quad[3] - i.quad[1]).max(0.0)) as u64)
        .sum()
}

/// A hash of `instances`' bytes and the panels they are drawn on, which is
/// all a device draws them from but the glyphs and the map's texels.
fn hash_of(canvas: &Canvas<'_>, instances: &[Instance]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::instrument::pack(instances).hash(&mut h);
    let mut panels: Vec<u32> = instances.iter().map(|i| i.panel).collect();
    panels.sort_unstable();
    panels.dedup();
    for p in panels {
        if let Some(panel) = canvas.panels.get(p as usize) {
            crate::instrument::pack_panels(std::slice::from_ref(panel)).hash(&mut h);
        }
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_names_its_parts() {
        assert_eq!(Parts::of(None), Parts::ALL);
        assert_eq!(Parts::of(Some(" On ")), Parts::ALL);
        assert_eq!(Parts::of(Some("off")), Parts::NONE);
        assert_eq!(
            Parts::of(Some("still,tiles")),
            Parts {
                still: true,
                tiles: true,
                one_map: false
            }
        );
        assert_eq!(
            Parts::of(Some("one-map")),
            Parts {
                still: false,
                tiles: false,
                one_map: true
            }
        );
    }
}
