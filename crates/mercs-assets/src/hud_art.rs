//! The cockpit HUD's art, opened from the archive: the `SHP` shapes in the
//! frame's resolution variant, the 6×7 font in the same variant, the two
//! layout records, and the mission palette's HUD block.
//!
//! **Which variant is the original's rule.** `0x1005B5DA` picks the last row
//! of the table `(319,199) (639,479) (1023,767)` that the display still
//! equals or exceeds, and every fetch adds that index to a base identifier;
//! the `SHP` and `FONT` groups author each shape thrice at consecutive
//! identifiers — plain, `6` and `K`. See `docs/behavior/hud.md`.

use std::collections::HashMap;

use mercs_formats::hud_layout;
// Re-exported for the renderer, which takes no dependency on the formats
// crate of its own.
pub use mercs_formats::hud_layout::{CockpitLayout, HudLayout, OVERLAY_SECTIONS};
use mercs_formats::palette::Palette;
use mercs_formats::prj_directory::{self, PrjGroupIndex};
pub use mercs_formats::sprite::DecodedFrame;
use mercs_formats::{font, sprite};

/// The three display sizes the shapes are authored for, as the table at
/// `0x1009EEC0` holds them: the last pixel of each axis.
pub const RESOLUTION_TABLE: [(u32, u32); 3] = [(319, 199), (639, 479), (1023, 767)];

/// The resolution index for a frame: the last row of [`RESOLUTION_TABLE`]
/// the frame equals or exceeds on both axes (`0x1005B5F0`–`0x1005B622`).
#[must_use]
pub fn resolution_index(width: u32, height: u32) -> usize {
    let mut index = 0;
    for (row, &(last_x, last_y)) in RESOLUTION_TABLE.iter().enumerate() {
        if width.saturating_sub(1) >= last_x && height.saturating_sub(1) >= last_y {
            index = row;
        }
    }
    index
}

/// **The second resolution index**, `[0x100E2960]`, which only the damage
/// wireframe is fetched by (`0x100609BD`).
///
/// `0x1005B628` is a different rule from [`resolution_index`]'s: zero for
/// 400 columns or fewer, and otherwise the **first** row at least as wide
/// as the frame, taken and broken out of. So at 960 columns it is 2 where
/// the shapes' index is 1 — the wireframe is drawn from the 1024×768
/// variant on a frame the rest of the HUD draws at 640×480.
///
/// **Above the last row it selects nothing**, leaving the index at zero,
/// which no display the original could open would reach. This client
/// clamps to the largest variant instead, because a 320×200 wireframe on
/// a 1920×1080 frame is plainly not what the rule is for; that is the one
/// host choice here.
#[must_use]
pub fn wireframe_resolution_index(width: u32, height: u32) -> usize {
    if width <= 400 {
        return 0;
    }
    for (row, &(last_x, _)) in RESOLUTION_TABLE.iter().enumerate() {
        if last_x >= width.saturating_sub(1) {
            return row;
        }
    }
    let _ = height;
    RESOLUTION_TABLE.len() - 1
}

/// One shape's first frame, decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub frame: sprite::DecodedFrame,
}

impl Shape {
    #[must_use]
    pub fn width(&self) -> i32 {
        self.frame.width as i32
    }

    #[must_use]
    pub fn height(&self) -> i32 {
        self.frame.height as i32
    }
}

/// The 6×7 font, decoded to per-glyph ink masks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HudFont {
    pub height: u32,
    /// Per character code: width and row-major ink (`true` where the glyph
    /// carries a value other than `0xFF`).
    pub glyphs: Vec<(u32, Vec<bool>)>,
}

impl HudFont {
    /// Width of a string as the original advances it: each glyph's width,
    /// with no extra spacing (`0x1007FBE4` adds the blit's return, the
    /// glyph width).
    #[must_use]
    pub fn text_width(&self, text: &str) -> i32 {
        text.bytes()
            .filter_map(|byte| self.glyphs.get(usize::from(byte)))
            .map(|(width, _)| *width as i32)
            .sum()
    }
}

/// Everything the HUD renderer needs from the archive.
#[derive(Debug, Clone)]
pub struct HudArt {
    /// 0, 1 or 2; see [`resolution_index`].
    pub resolution: usize,
    /// The wireframe's own variant; see [`wireframe_resolution_index`].
    pub wireframe_index: usize,
    /// The **base** variant's wireframe size, which the `HUD` record's
    /// overlay rectangles are measured in; see [`HudArt::load`].
    pub wireframe_base: (u32, u32),
    pub font: HudFont,
    /// Shapes by their base identifier (the plain variant's), already in
    /// this resolution's variant.
    pub shapes: HashMap<u16, Shape>,
    /// **The blank pane's static**, `SNOWCLR`, every frame of it, in the
    /// variant the second resolution index picks: the image table's entry
    /// 0, which the cockpit world's one `ANM2` registers and the blank blits
    /// (`0x10025987`, fetching at `0x100259DB` with `[0x100E2960]`). Empty
    /// when the archive has none. See `docs/behavior/hud.md`, *What a blank
    /// pane shows*.
    pub snow: Vec<Shape>,
    pub layout: HudLayout,
    pub cockpit: CockpitLayout,
}

/// `SNOWCLR`'s base identifier: the blank pane's static, which the
/// cockpit world's `ANM2` names rather than the module. See [`HudArt::snow`].
pub const SNOWCLR: u16 = 148;

/// The static's ticks a frame, from the same `ANM2` record (`MW2PIT.BWD`,
/// `MW2.PRJ` offset `0x2A28`: flags 0, 18, type 1, shape 148): about ten
/// frames a second at the mission clock's 181.
pub const SNOWCLR_TICKS_PER_FRAME: i32 = 18;

/// The base identifiers of every shape the renderer draws.
pub const SHAPES_DRAWN: &[u16] = &[
    13, 16, 19, 22, 25, 28, 31, 34, 37, // compass markers and arrows, the strip
    52, // MSGBAR, the message bar's own plate
    61, 64, // NULLOBJ, NULLSEG
    // Each base is a triple, a shape a resolution, so 91's takes 91 to 93
    // (`RETICLEK` its third); 93 was listed as a base, loading into the radar
    // blips' triple, until 2026-10-02.
    70, 76, 79, 82, 85, 88, 91, // reticle states
    94, 97, 100, 103, 106, 109, 115, 118, 121, 124, 127, 130, 133, 136, 139, 142,
    145, // radar blips
    151, 154, 157, 160, 163, 166, 169, 172, 175, 178, 181, 184, // target box corners
    196, 199, 202, 205, // nav point and off-screen markers
    211, 214, 217, // pane labels
    220, 223, // VTGT_NP and VTGT_NR, the target pane's nav-point shapes
    238, // WIREDM, the damage wireframe
];

impl HudArt {
    /// Open the HUD's art for a frame of this size.
    pub fn load(archive: &[u8], width: u32, height: u32) -> Result<Self, String> {
        let resolution = resolution_index(width, height);
        let shp = prj_directory::parse_group(archive, "SHP").map_err(|e| format!("SHP: {e}"))?;
        let fonts =
            prj_directory::parse_group(archive, "FONT").map_err(|e| format!("FONT: {e}"))?;
        let hud = prj_directory::parse_group(archive, "HUD").map_err(|e| format!("HUD: {e}"))?;
        let cpit = prj_directory::parse_group(archive, "CPIT").map_err(|e| format!("CPIT: {e}"))?;

        let font = load_font(archive, &fonts, 1 + resolution as u16)?;
        let layout = hud_layout::scan(content_by_name(archive, &hud, "MW2HUD")?)
            .map_err(|e| format!("MW2HUD: {e}"))?;
        let cockpit = hud_layout::scan_cockpit(content_by_name(archive, &cpit, "MW2MECH")?)
            .map_err(|e| format!("MW2MECH: {e}"))?;

        let mut shapes = HashMap::new();
        for &base in SHAPES_DRAWN {
            let id = base + resolution as u16;
            if let Some(shape) = load_shape(archive, &shp, id)? {
                shapes.insert(base, shape);
            }
        }
        // The wireframe's identifier comes from the layout, not the list,
        // and it takes the **second** resolution index
        // ([`wireframe_resolution_index`], `0x100609BD`).
        let wireframe = u16::try_from(layout.wireframe_sprite()).unwrap_or(238);
        let wireframe_index = wireframe_resolution_index(width, height);
        if let Some(shape) = load_shape(archive, &shp, wireframe + wireframe_index as u16)? {
            shapes.insert(wireframe, shape);
        }
        // **The base variant's size, which the overlays are measured in.**
        // `0x1006095C` opens the wireframe at its bare identifier purely to
        // divide the `HUD` record's overlay values by it; those values are
        // pixels of the 320×200 wireframe, not percentages, and the layout
        // rescales them to whichever variant is drawn. Without this the
        // overlays land at a third of their size in the corner of the
        // figure.
        let wireframe_base = load_shape(archive, &shp, wireframe)?
            .map(|shape| (shape.frame.width, shape.frame.height))
            .unwrap_or((1, 1));
        let snow = load_frames(archive, &shp, SNOWCLR + wireframe_index as u16)?;
        Ok(Self {
            resolution,
            wireframe_index,
            wireframe_base,
            font,
            shapes,
            snow,
            layout,
            cockpit,
        })
    }

    /// The shape for a base identifier, in this resolution's variant.
    #[must_use]
    pub fn shape(&self, base: u16) -> Option<&Shape> {
        self.shapes.get(&base)
    }

    /// The damage wireframe.
    #[must_use]
    pub fn wireframe(&self) -> Option<&Shape> {
        let id = u16::try_from(self.layout.wireframe_sprite()).unwrap_or(238);
        self.shapes.get(&id)
    }
}

fn content_by_name<'a>(
    archive: &'a [u8],
    group: &PrjGroupIndex,
    name: &str,
) -> Result<&'a [u8], String> {
    let symbol = group
        .symbols
        .iter()
        .find(|symbol| symbol.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("{}: no resource named {name}", group.tag))?;
    let entry = group
        .resources
        .iter()
        .find(|entry| entry.id == symbol.resource_id)
        .ok_or_else(|| format!("{}: {name} names a missing resource", group.tag))?;
    prj_directory::resource_content(archive, entry).map_err(|e| format!("{name}: {e}"))
}

fn load_shape(archive: &[u8], group: &PrjGroupIndex, id: u16) -> Result<Option<Shape>, String> {
    let Some(entry) = group.resources.iter().find(|entry| entry.id == id) else {
        return Ok(None);
    };
    let bytes =
        prj_directory::resource_content(archive, entry).map_err(|e| format!("SHP {id}: {e}"))?;
    let resource = sprite::scan(bytes).map_err(|e| format!("SHP {id}: {e}"))?;
    let Some(first) = resource.frames.first() else {
        return Ok(None);
    };
    let frame = sprite::decode_frame(bytes, first).map_err(|e| format!("SHP {id}: {e}"))?;
    Ok(Some(Shape { frame }))
}

/// Every frame of a shape, decoded; empty when the archive has no such
/// shape.
fn load_frames(archive: &[u8], group: &PrjGroupIndex, id: u16) -> Result<Vec<Shape>, String> {
    let Some(entry) = group.resources.iter().find(|entry| entry.id == id) else {
        return Ok(Vec::new());
    };
    let bytes =
        prj_directory::resource_content(archive, entry).map_err(|e| format!("SHP {id}: {e}"))?;
    let resource = sprite::scan(bytes).map_err(|e| format!("SHP {id}: {e}"))?;
    resource
        .frames
        .iter()
        .map(|frame| {
            sprite::decode_frame(bytes, frame)
                .map(|frame| Shape { frame })
                .map_err(|e| format!("SHP {id}: {e}"))
        })
        .collect()
}

fn load_font(archive: &[u8], group: &PrjGroupIndex, id: u16) -> Result<HudFont, String> {
    let entry = group
        .resources
        .iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| format!("FONT {id}: no such resource"))?;
    let bytes =
        prj_directory::resource_content(archive, entry).map_err(|e| format!("FONT {id}: {e}"))?;
    let resource = font::scan(bytes).map_err(|e| format!("FONT {id}: {e}"))?;
    let mut glyphs = Vec::with_capacity(resource.glyphs.len());
    for glyph in &resource.glyphs {
        let pixels = font::glyph_pixels(bytes, glyph).map_err(|e| format!("FONT {id}: {e}"))?;
        glyphs.push((glyph.width, pixels.iter().map(|&v| v != 0xFF).collect()));
    }
    Ok(HudFont {
        height: resource.height,
        glyphs,
    })
}

/// The HUD's colours: the palette's 256 entries widened to eight bits.
///
/// Sprites and text are palette indices — the reticle 13 to 15, the target
/// corners 9 to 11, the wireframe 240 to 253 — and the original writes them
/// through the device colour table `0x100A4630`, which is the palette on the
/// device. Entries 0 to 15 and 240 to 255 are the HUD's block in every
/// shipped palette.
#[must_use]
pub fn hud_colours(palette: &Palette) -> [[u8; 3]; 256] {
    palette.widened_table()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resolution_index_is_the_last_row_the_frame_reaches() {
        assert_eq!(resolution_index(320, 200), 0);
        assert_eq!(resolution_index(400, 300), 0);
        assert_eq!(resolution_index(640, 480), 1);
        assert_eq!(resolution_index(960, 600), 1);
        assert_eq!(resolution_index(1024, 768), 2);
        assert_eq!(resolution_index(1920, 1080), 2);
        assert_eq!(resolution_index(0, 0), 0);
    }

    #[test]
    fn a_font_measures_text_by_its_glyph_widths_alone() {
        let font = HudFont {
            height: 7,
            glyphs: (0..128)
                .map(|code| (if code == b'i' as usize { 2 } else { 5 }, vec![true; 35]))
                .collect(),
        };
        assert_eq!(font.text_width("Hi"), 7);
        assert_eq!(font.text_width(""), 0);
    }
}
