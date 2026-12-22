//! **The city towers' crown bands** (W9, the owner's flight note of
//! 2026-10-16: "the roofs of buildings being higher than the highest outer
//! wall level of the building textures ... the outer walls need the texture
//! to conclude correctly at the top of the building geometry").
//!
//! **What the archive builds.** Every city tower of `bet1`-`bet5`, `lut1`,
//! `lut2`, `lut5`, `mcc4` and `mcc7` (912 placements, 3,648 crown faces; the census is
//! `mercs-client`'s `crown_census`) is a `FLOORn` ground storey (6 m), its
//! `WINDOWn` walls up to the tower's height, then a **6 m crown band of
//! four faces bound to `ROOFn`**, then a `ROOFTOP0` cap. `ROOF1`-`ROOF6`
//! are 64 by 64, mode word 3 (the alpha-carrying upload), and 4,092 of
//! their 4,096 texels sit at a transparency of 240 or more: a one-texel rim
//! and black inside, which every 16-bit device draws clear (the sixteen
//! alpha levels of `mercs_render::texture::device_alpha`; Glide's whole
//! byte keeps the rim at 15 in 255). **So the original draws the band as
//! nothing**: the window walls end 6 m under the cap, and from above the
//! cap floats over a gap through which the street shows. This project draws
//! it the same, in both presets. The 8-bit build reads an archive of its
//! own whose towers are other models: `BET1ARE2#1` there is a single box,
//! four walls and a top, with no crown band (its image group holds no
//! `ROOFn`, `WINDOWn` or `FLOORn` at all).
//!
//! **What this does, in both presets** (a correction since W10, the
//! owner's Q8 of stage 4: "yes, this was a mistake on the part of the
//! developers. Classic gets the fix too."; W9 built it for Enhanced alone):
//! each crown face takes the image
//! and channel of the tower's own `WINDOWn` wall, with its texels carried
//! on from the wall's top corner beneath each of its corners, so the wall's
//! texture ends at the top of the geometry:
//!
//! - [`Crowns::Window`] (the default): the wall's texture tiled on up, its
//!   window grid running one more storey to the cap;
//! - [`Crowns::Wall`]: the wall's last row stretched up the band, a plain
//!   parapet in the wall's own colour;
//! - [`Crowns::Clear`]: the archive's band, as the original draws it.
//!
//! Drawing only: the faces' images and texels move, nothing the simulation
//! reads.

use mercs_maths::Maths;
use std::collections::HashMap;

use mercs_formats::prj_directory;
use mercs_render::raster::Face;

use crate::world::MissionWorld;

/// `MERCS_TOWER_CROWNS`: `window`, `wall` or `clear` (the original's), over
/// the preset's choice.
pub const LEVER: &str = "MERCS_TOWER_CROWNS";

/// What a tower's crown band draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Crowns {
    /// The archive's `ROOFn`, clear on the device: the original's.
    #[default]
    Clear,
    /// The tower's window wall tiled on up to the cap.
    Window,
    /// The tower's window wall's last row stretched up to the cap.
    Wall,
}

impl Crowns {
    /// The lever's word, if it names one.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "window" | "windows" | "tile" | "tiled" => Some(Self::Window),
            "wall" | "stretch" | "stretched" | "parapet" => Some(Self::Wall),
            "clear" | "original" | "classic" | "off" => Some(Self::Clear),
            _ => None,
        }
    }

    /// The lever's word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Window => "window",
            Self::Wall => "wall",
        }
    }
}

/// What [`apply`] did, for the log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub crowns: Crowns,
    /// Placements with a crown band, and its faces.
    pub towers: usize,
    pub faces: usize,
    /// Crown faces left as the archive has them: no `WINDOWn` wall in the
    /// tower, or a corner with no wall corner beneath it.
    pub kept: usize,
}

impl Report {
    /// The line a mission logs, where it has a crown band.
    #[must_use]
    pub fn describe(&self) -> Option<String> {
        if self.towers == 0 {
            return None;
        }
        Some(format!(
            "tower crowns: {} towers' {} crown faces {}{} ({LEVER}=window|wall|clear)",
            self.towers,
            self.faces,
            match self.crowns {
                Crowns::Clear => "drawn as the archive binds them, clear as in the original",
                Crowns::Window => "take their tower's window wall, tiled on up to the cap (W9)",
                Crowns::Wall =>
                    "take their tower's window wall's last row, stretched up to the cap (W9)",
            },
            if self.kept > 0 {
                format!(", {} kept as authored", self.kept)
            } else {
                String::new()
            }
        ))
    }
}

/// Whether `name` is `prefix` followed by digits only.
fn is_family(name: &str, prefix: &str) -> bool {
    name.len() > prefix.len()
        && name.starts_with(prefix)
        && name[prefix.len()..].chars().all(|c| c.is_ascii_digit())
}

/// Each world image's `CEL` name, upper-cased, where its binding names one.
pub(crate) fn image_names(archive: &[u8], world: &MissionWorld) -> Vec<Option<String>> {
    let names: HashMap<u16, String> =
        prj_directory::parse_group(archive, mercs_assets::face_images::IMAGE_GROUP)
            .map(|group| {
                group
                    .symbols
                    .iter()
                    .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
                    .collect()
            })
            .unwrap_or_default();
    let mut out = vec![None; world.images.len()];
    for (slot, bound) in world.bindings.images().iter().enumerate() {
        if let Some(Some(index)) = world.image_index.get(slot)
            && let Some(name) = names.get(&bound.image_id)
            && let Some(cell) = out.get_mut(*index)
        {
            *cell = Some(name.clone());
        }
    }
    out
}

/// A wall corner at the wall's top: where it stands on the map, its texels,
/// and how fast its face's `V` climbs with height.
#[derive(Debug, Clone, Copy)]
struct Top {
    x: f32,
    z: f32,
    u: f32,
    v: f32,
    v_per_unit: f32,
}

/// The crown band's faces of one placement's range, and its wall's tops.
fn tops_of(faces: &[Face], walls: &[usize]) -> (f32, Vec<Top>) {
    let top_y = walls
        .iter()
        .flat_map(|&i| faces[i].positions[..faces[i].corners].iter().map(|p| p.y))
        .fold(f32::MIN, f32::max);
    let mut tops = Vec::new();
    for &i in walls {
        let face = &faces[i];
        let corners = &face.positions[..face.corners];
        let (lo, hi) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p.y), hi.max(p.y))
        });
        if hi - lo < 1.0 {
            continue;
        }
        // V at the face's lowest and highest corners: the climb per unit.
        let v_at = |y: f32| {
            corners
                .iter()
                .zip(&face.texels)
                .filter(|(p, _)| (p.y - y).abs() < 0.5)
                .map(|(_, t)| t[1])
                .fold(f32::NAN, f32::max)
        };
        let v_per_unit = (v_at(hi) - v_at(lo)) / (hi - lo);
        for (p, t) in corners.iter().zip(&face.texels) {
            if (p.y - top_y).abs() < 0.5 && v_per_unit.is_finite() {
                tops.push(Top {
                    x: p.x,
                    z: p.z,
                    u: t[0],
                    v: t[1],
                    v_per_unit,
                });
            }
        }
    }
    (top_y, tops)
}

/// **Give every crown band its tower's wall** as `crowns` asks; the world's
/// faces change in place. See the module documentation.
pub fn apply(world: &mut MissionWorld, archive: &[u8], crowns: Crowns) -> Report {
    let mut report = Report {
        crowns,
        ..Report::default()
    };
    let names = image_names(archive, world);
    let named = |face: &Face, prefix: &str| {
        face.image
            .and_then(|i| names.get(i))
            .and_then(Option::as_deref)
            .is_some_and(|n| is_family(n, prefix))
    };
    // Each crown face's smallest placement: its tower.
    let mut towers: HashMap<(String, i16), Vec<usize>> = HashMap::new();
    for (index, face) in world.faces.iter().enumerate() {
        if !named(face, "ROOF") {
            continue;
        }
        if let Some((key, _)) = world
            .placement_faces
            .iter()
            .filter(|(_, range)| range.contains(&index))
            .min_by_key(|(key, range)| (range.len(), (*key).clone()))
        {
            towers.entry(key.clone()).or_default().push(index);
        }
    }
    let mut keys: Vec<_> = towers.keys().cloned().collect();
    keys.sort();
    for key in keys {
        let crown = &towers[&key];
        report.towers += 1;
        report.faces += crown.len();
        if crowns == Crowns::Clear {
            continue;
        }
        let range = world.placement_faces[&key].clone();
        let walls: Vec<usize> = range
            .clone()
            .filter(|&i| named(&world.faces[i], "WINDOW"))
            .collect();
        let Some(&wall) = walls.first() else {
            report.kept += crown.len();
            continue;
        };
        let (image, channel) = (world.faces[wall].image, world.faces[wall].channel);
        let (top_y, tops) = tops_of(&world.faces, &walls);
        for &i in crown {
            let face = world.faces[i];
            let mut texels = face.texels;
            let mut whole = true;
            for (p, t) in face.positions[..face.corners].iter().zip(texels.iter_mut()) {
                let beneath = tops
                    .iter()
                    .map(|top| ((top.x - p.x).hypotenuse(top.z - p.z), top))
                    .filter(|(d, _)| *d < 1.0)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, top)| *top);
                let Some(top) = beneath else {
                    whole = false;
                    break;
                };
                *t = match crowns {
                    Crowns::Window => [top.u, top.v + (p.y - top_y) * top.v_per_unit],
                    // Half a texel inside the wall's last row.
                    _ => [top.u, top.v - 0.5 * top.v_per_unit.signum()],
                };
            }
            if !whole {
                report.kept += 1;
                continue;
            }
            let face = &mut world.faces[i];
            face.texels = texels;
            face.image = image;
            face.channel = channel;
        }
    }
    report
}

/// Generated cities use single boxes, without the separate wall beneath
/// a crown that campaign towers have. Some boxes bind a transparent ROOF
/// strip over the entire wall. TRANCITY carries palette values as UVs.
/// Keep the correction local to those faces, including their remade channel.
pub(crate) fn generated_facades(world: &mut MissionWorld) {
    let mut materials = HashMap::new();
    for channel in 0x100..=0x1ff {
        if let Ok(slot) = world.bindings.resolve_registry_id(channel)
            && let Some(&Some(image)) = world.image_index.get(slot)
            && let Some(Some(name)) = world.image_names.get(image)
            && (is_family(name, "WINDOW") || name == "ROOFTOP0")
        {
            materials.entry(name.as_str()).or_insert((image, channel));
        }
    }
    for ((resource, key), range) in &world.placement_faces {
        if !matches!(resource.as_str(), "CITY1" | "CITY2" | "TRANCITY") || range.len() != 5 {
            continue;
        }
        for face in &mut world.faces[range.clone()] {
            let plain = resource == "TRANCITY" && face.image.is_none() && face.channel == 0x1f0;
            let name = face
                .image
                .and_then(|id| world.image_names[id].as_deref())
                .unwrap_or("");
            if !plain && !is_family(name, "ROOF") && name != "ROOFTOP0" {
                continue;
            }
            let points = face.live_positions();
            let horizontal = points.iter().all(|p| (p.y - points[0].y).abs() < 1.);
            if horizontal && !plain {
                continue;
            }
            let material = if horizontal {
                "ROOFTOP0".to_owned()
            } else if is_family(name, "ROOF") {
                format!("WINDOW{}", &name[4..])
            } else {
                format!("WINDOW{}", key.rem_euclid(6) + 1)
            };
            let Some(&(image, channel)) = materials.get(material.as_str()) else {
                continue;
            };
            if plain {
                // Match the tile scale of CITY1's authored 64-pixel window walls.
                let origin = points[0];
                let mut uv = face.texels;
                for (texel, p) in uv.iter_mut().zip(points) {
                    let dx = p.x - origin.x;
                    let dz = p.z - origin.z;
                    *texel = if horizontal {
                        [dx / 40., dz / 40.]
                    } else {
                        [dx.hypotenuse(dz) / 40., p.y / 40.]
                    };
                }
                face.texels = uv;
            }
            face.image = Some(image);
            face.channel = channel;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::math::Vec3;

    fn quad(corners: [[f32; 3]; 4], texels: [[f32; 2]; 4], image: usize) -> Face {
        let mut face = Face::triangle(
            [
                Vec3::new(corners[0][0], corners[0][1], corners[0][2]),
                Vec3::new(corners[1][0], corners[1][1], corners[1][2]),
                Vec3::new(corners[2][0], corners[2][1], corners[2][2]),
            ],
            [0, 0, 0],
        );
        face.positions[3] = Vec3::new(corners[3][0], corners[3][1], corners[3][2]);
        face.corners = 4;
        face.texels[..4].copy_from_slice(&texels);
        face.image = Some(image);
        face.channel = 0x100 + image as u16;
        face
    }

    /// The lever's words, and the preset-free default.
    #[test]
    fn the_lever_reads_its_three_words() {
        assert_eq!(Crowns::from_word("Window"), Some(Crowns::Window));
        assert_eq!(Crowns::from_word(" wall "), Some(Crowns::Wall));
        assert_eq!(Crowns::from_word("original"), Some(Crowns::Clear));
        assert_eq!(Crowns::from_word("roof"), None);
        assert_eq!(Crowns::default(), Crowns::Clear);
    }

    /// **The texels carried up from the wall**: a wall 0..6000 high with V
    /// 0..630 and U 0..629, a crown 6000..6600 authored with its own U
    /// (126..630) and V (567..630); tiled, the crown takes the wall's U at
    /// each corner and V running on from 630 to 693; stretched, V holds
    /// half a texel under the wall's top.
    #[test]
    fn the_crown_takes_the_walls_texels_from_beneath_each_corner() {
        let wall = quad(
            [
                [0.0, 0.0, 0.0],
                [0.0, 6000.0, 0.0],
                [1000.0, 6000.0, 0.0],
                [1000.0, 0.0, 0.0],
            ],
            [[0.0, 0.0], [0.0, 630.0], [629.0, 630.0], [629.0, 0.0]],
            1,
        );
        let crown = quad(
            [
                [0.0, 6000.0, 0.0],
                [0.0, 6600.0, 0.0],
                [1000.0, 6600.0, 0.0],
                [1000.0, 6000.0, 0.0],
            ],
            [
                [126.0, 567.0],
                [126.0, 630.0],
                [630.0, 630.0],
                [630.0, 567.0],
            ],
            2,
        );
        let faces = [wall, crown];
        let (top_y, tops) = tops_of(&faces, &[0]);
        assert_eq!(top_y, 6000.0);
        assert_eq!(tops.len(), 2);
        assert!((tops[0].v_per_unit - 0.105).abs() < 1e-6);
        let carried = |crowns: Crowns| -> Vec<[f32; 2]> {
            crown.positions[..4]
                .iter()
                .map(|p| {
                    let top = tops
                        .iter()
                        .find(|t| (t.x - p.x).abs() < 1.0 && (t.z - p.z).abs() < 1.0)
                        .expect("a top beneath");
                    match crowns {
                        Crowns::Window => [top.u, top.v + (p.y - top_y) * top.v_per_unit],
                        _ => [top.u, top.v - 0.5],
                    }
                })
                .collect()
        };
        let tiled = carried(Crowns::Window);
        assert_eq!(tiled[0], [0.0, 630.0]);
        assert!((tiled[1][1] - 693.0).abs() < 1e-3 && tiled[1][0] == 0.0);
        assert_eq!(tiled[3], [629.0, 630.0]);
        let stretched = carried(Crowns::Wall);
        assert!(stretched.iter().all(|t| t[1] == 629.5));
    }

    /// Only a name of the family and digits counts.
    #[test]
    fn a_family_is_its_prefix_and_digits() {
        assert!(is_family("ROOF3", "ROOF"));
        assert!(!is_family("ROOFTOP0", "ROOF"));
        assert!(!is_family("ROOF", "ROOF"));
        assert!(is_family("WINDOW12", "WINDOW"));
    }
}
