//! Contact sheets: every image at an integer scale, nearest neighbour, with
//! its identifier, name and a line of facts under it.
//!
//! An image whose alpha is drawn is shown twice: composited over a
//! checkerboard at the device's sixteen alpha levels, and beside it the
//! stored alpha byte as grey, because a keyed texel keeps whatever colour it
//! was authored with and the composite alone hides it. A tile may also ask
//! for a third panel, the stored colour with the alpha ignored, which shows
//! what an image that is almost wholly clear carries under its alpha, and
//! for a swatch of one colour beside its label.

use mercs_render::texture::device_alpha;

/// The longest side an image is scaled up to, in sheet pixels.
pub const TILE_EXTENT: u32 = 256;
/// Images per sheet page.
pub const PAGE_SIZE: usize = 24;

const PAD: u32 = 12;
const PANEL_GAP: u32 = 6;
const LABEL_SCALE: u32 = 2;
const TITLE_SCALE: u32 = 3;
const GLYPH_W: u32 = 5;
const GLYPH_H: u32 = 7;
const LINE_H: u32 = (GLYPH_H + 2) * LABEL_SCALE;
/// The label lines a cell always leaves room for.
const LABEL_LINES: u32 = 3;
const SWATCH: u32 = 3 * LINE_H - 4;
const BACKGROUND: [u8; 4] = [24, 24, 28, 255];
const INK: [u8; 4] = [232, 232, 232, 255];
const CHECKER: [[u8; 3]; 2] = [[96, 96, 104], [152, 152, 160]];
const CHECKER_SQUARE: u32 = 8;

/// One image to place on a sheet.
#[derive(Debug, Clone)]
pub struct Tile<'a> {
    /// The label, a line each: the census's three are the identifier, the
    /// name and the facts. A page leaves room for its longest label.
    pub lines: Vec<String>,
    pub width: u16,
    pub height: u16,
    /// Straight RGBA, row-major from the top.
    pub rgba: &'a [u8],
    /// Whether the device draws the alpha (`mode != 0`).
    pub alpha_drawn: bool,
    /// Whether to add the stored colour, alpha ignored, as a third panel.
    pub colour_panel: bool,
    /// A colour to draw as a square at the right of the label.
    pub swatch: Option<[u8; 3]>,
}

/// A rendered sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

impl Sheet {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![BACKGROUND; (width * height) as usize],
        }
    }

    fn put(&mut self, x: u32, y: u32, colour: [u8; 4]) {
        if x < self.width && y < self.height {
            self.pixels[(y * self.width + x) as usize] = colour;
        }
    }

    #[cfg(test)]
    fn get(&self, x: u32, y: u32) -> [u8; 4] {
        self.pixels[(y * self.width + x) as usize]
    }
}

/// The integer scale an image of this size is drawn at: as large as fits in
/// [`TILE_EXTENT`], and never below one.
#[must_use]
pub fn scale_for(width: u16, height: u16) -> u32 {
    let longest = u32::from(width.max(height)).max(1);
    (TILE_EXTENT / longest).max(1)
}

/// Render a page of tiles under a title.
#[must_use]
pub fn render(title: &str, tiles: &[Tile]) -> Sheet {
    let masked = tiles.iter().any(|tile| tile.alpha_drawn);
    let coloured = tiles
        .iter()
        .any(|tile| tile.alpha_drawn && tile.colour_panel);
    let panels = 1 + u32::from(masked) + u32::from(coloured);
    let columns: u32 = match panels {
        1 => 6,
        2 => 4,
        _ => 3,
    };
    let cell_w = panels * TILE_EXTENT + (panels - 1) * PANEL_GAP;
    // A tile with a swatch has its label wrapped beside the swatch; any
    // other is drawn as given.
    let labels: Vec<Vec<String>> = tiles
        .iter()
        .map(|tile| {
            if tile.swatch.is_some() {
                let room = ((cell_w - SWATCH - 6) / ((GLYPH_W + 1) * LABEL_SCALE)) as usize;
                tile.lines
                    .iter()
                    .flat_map(|line| wrap(line, room))
                    .collect()
            } else {
                tile.lines.clone()
            }
        })
        .collect();
    let label_lines = labels
        .iter()
        .map(|lines| lines.len() as u32)
        .max()
        .unwrap_or(0)
        .max(LABEL_LINES);
    let cell_h = TILE_EXTENT + 4 + label_lines * LINE_H;
    let title_h = (GLYPH_H + 4) * TITLE_SCALE;
    let rows = (tiles.len() as u32).div_ceil(columns).max(1);
    let width = PAD + columns * (cell_w + PAD);
    let height = PAD + title_h + PAD + rows * (cell_h + PAD);
    let mut sheet = Sheet::new(width, height);
    text(&mut sheet, PAD, PAD, title, TITLE_SCALE);
    for (index, (tile, lines)) in tiles.iter().zip(&labels).enumerate() {
        let column = index as u32 % columns;
        let row = index as u32 / columns;
        let ox = PAD + column * (cell_w + PAD);
        let oy = PAD + title_h + PAD + row * (cell_h + PAD);
        draw_tile(&mut sheet, ox, oy, tile, masked);
        let label_y = oy + TILE_EXTENT + 4;
        for (line, label) in lines.iter().enumerate() {
            text(
                &mut sheet,
                ox,
                label_y + line as u32 * LINE_H,
                label,
                LABEL_SCALE,
            );
        }
        if let Some([r, g, b]) = tile.swatch {
            let sx = ox + cell_w - SWATCH;
            for y in 0..SWATCH {
                for x in 0..SWATCH {
                    let edge = x == 0 || y == 0 || x == SWATCH - 1 || y == SWATCH - 1;
                    sheet.put(sx + x, label_y + y, if edge { INK } else { [r, g, b, 255] });
                }
            }
        }
    }
    sheet
}

/// Break `line` into lines of at most `room` characters, at spaces where it
/// can, mid-word where a word is longer than the room.
fn wrap(line: &str, room: usize) -> Vec<String> {
    let room = room.max(1);
    let mut out = Vec::new();
    let mut current = String::new();
    for word in line.split(' ') {
        let mut word: Vec<char> = word.chars().collect();
        let used = current.chars().count();
        if used > 0 && used + 1 + word.len() <= room {
            current.push(' ');
            current.extend(&word);
            continue;
        }
        if used > 0 {
            out.push(std::mem::take(&mut current));
        }
        while word.len() > room {
            out.push(word.drain(..room).collect());
        }
        current.extend(&word);
    }
    if !current.is_empty() || out.is_empty() {
        out.push(current);
    }
    out
}

fn draw_tile(sheet: &mut Sheet, ox: u32, oy: u32, tile: &Tile, masked: bool) {
    let scale = scale_for(tile.width, tile.height);
    let (w, h) = (u32::from(tile.width), u32::from(tile.height));
    if tile.rgba.len() < (w * h * 4) as usize {
        return;
    }
    for y in 0..h * scale {
        for x in 0..w * scale {
            let texel = ((y / scale) * w + x / scale) as usize * 4;
            let [r, g, b, a] = [
                tile.rgba[texel],
                tile.rgba[texel + 1],
                tile.rgba[texel + 2],
                tile.rgba[texel + 3],
            ];
            let colour = if tile.alpha_drawn {
                let under = CHECKER[((x / CHECKER_SQUARE + y / CHECKER_SQUARE) % 2) as usize];
                let alpha = u32::from(device_alpha(a));
                let mix = |over: u8, under: u8| {
                    ((u32::from(over) * alpha + u32::from(under) * (255 - alpha) + 127) / 255) as u8
                };
                [mix(r, under[0]), mix(g, under[1]), mix(b, under[2]), 255]
            } else {
                [r, g, b, 255]
            };
            sheet.put(ox + x, oy + y, colour);
            if masked && tile.alpha_drawn {
                sheet.put(ox + TILE_EXTENT + PANEL_GAP + x, oy + y, [a, a, a, 255]);
                if tile.colour_panel {
                    sheet.put(
                        ox + 2 * (TILE_EXTENT + PANEL_GAP) + x,
                        oy + y,
                        [r, g, b, 255],
                    );
                }
            }
        }
    }
}

/// Draw `label` with its top-left corner at `(x, y)`.
pub fn text(sheet: &mut Sheet, x: u32, y: u32, label: &str, scale: u32) {
    for (index, character) in label.chars().enumerate() {
        let rows = glyph(character);
        let gx = x + index as u32 * (GLYPH_W + 1) * scale;
        for (row, bits) in rows.iter().enumerate() {
            for column in 0..GLYPH_W {
                if bits & (1 << (GLYPH_W - 1 - column)) == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        sheet.put(gx + column * scale + dx, y + row as u32 * scale + dy, INK);
                    }
                }
            }
        }
    }
}

/// A 5 by 7 glyph, one byte per row, the leftmost column in bit 4. Lower
/// case draws as upper case; anything not here draws as a box.
#[must_use]
pub fn glyph(character: char) -> [u8; 7] {
    match character.to_ascii_uppercase() {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x11, 0x0A, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        ' ' => [0; 7],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 0x1F],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        ',' => [0, 0, 0, 0, 0x0C, 0x04, 0x08],
        '/' => [0, 0x01, 0x02, 0x04, 0x08, 0x10, 0],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '+' => [0, 0x04, 0x04, 0x1F, 0x04, 0x04, 0],
        '\'' => [0x04, 0x04, 0x08, 0, 0, 0, 0],
        _ => [0x1F, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1F],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_the_largest_integer_that_fits() {
        assert_eq!(scale_for(64, 64), 4);
        assert_eq!(scale_for(128, 128), 2);
        assert_eq!(scale_for(32, 32), 8);
        assert_eq!(scale_for(120, 128), 2);
        assert_eq!(scale_for(64, 67), 3);
        assert_eq!(scale_for(512, 16), 1);
    }

    /// Nearest neighbour: each texel becomes a solid square of the scale, with
    /// no blend across a texel boundary.
    #[test]
    fn a_tile_is_drawn_nearest_neighbour_at_its_scale() {
        // 2 by 2: red, green / blue, white, all opaque. Scale 128.
        let rgba = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let tile = Tile {
            lines: vec!["#1".into(), "TEST".into(), "2X2 O".into()],
            width: 2,
            height: 2,
            rgba: &rgba,
            alpha_drawn: false,
            colour_panel: false,
            swatch: None,
        };
        let sheet = render("T", &[tile]);
        let title_h = (GLYPH_H + 4) * TITLE_SCALE;
        let (ox, oy) = (PAD, PAD + title_h + PAD);
        assert_eq!(sheet.get(ox, oy), [255, 0, 0, 255]);
        assert_eq!(sheet.get(ox + 127, oy + 127), [255, 0, 0, 255]);
        assert_eq!(sheet.get(ox + 128, oy), [0, 255, 0, 255]);
        assert_eq!(sheet.get(ox, oy + 128), [0, 0, 255, 255]);
        assert_eq!(sheet.get(ox + 255, oy + 255), [255, 255, 255, 255]);
        // Opaque pages are six cells across.
        assert_eq!(sheet.width, PAD + 6 * (TILE_EXTENT + PAD));
    }

    /// A drawn alpha shows the composite at the device's levels and the
    /// stored byte beside it.
    #[test]
    fn a_keyed_tile_shows_its_composite_and_its_mask() {
        // One clear texel whose stored colour is pure red.
        let rgba = [255, 0, 0, 0];
        let tile = Tile {
            lines: Default::default(),
            width: 1,
            height: 1,
            rgba: &rgba,
            alpha_drawn: true,
            colour_panel: false,
            swatch: None,
        };
        let sheet = render("", &[tile]);
        let title_h = (GLYPH_H + 4) * TITLE_SCALE;
        let (ox, oy) = (PAD, PAD + title_h + PAD);
        let composite = sheet.get(ox, oy);
        assert_eq!(&composite[..3], &CHECKER[0], "clear shows the checker");
        let mask = sheet.get(ox + TILE_EXTENT + PANEL_GAP, oy);
        assert_eq!(mask, [0, 0, 0, 255], "the mask shows alpha zero as black");
        assert_eq!(sheet.width, PAD + 4 * (2 * TILE_EXTENT + PANEL_GAP + PAD));
    }

    /// The third panel shows the colour a clear texel stores, and the swatch
    /// sits at the right of the label.
    #[test]
    fn a_colour_panel_shows_what_the_alpha_hides() {
        let rgba = [200, 100, 50, 0];
        let tile = Tile {
            lines: vec!["#1".into(); 4],
            width: 1,
            height: 1,
            rgba: &rgba,
            alpha_drawn: true,
            colour_panel: true,
            swatch: Some([10, 20, 30]),
        };
        let sheet = render("", &[tile]);
        let title_h = (GLYPH_H + 4) * TITLE_SCALE;
        let (ox, oy) = (PAD, PAD + title_h + PAD);
        let cell_w = 3 * TILE_EXTENT + 2 * PANEL_GAP;
        assert_eq!(
            sheet.width,
            PAD + 3 * (cell_w + PAD),
            "three panels, three across"
        );
        assert_eq!(&sheet.get(ox, oy)[..3], &CHECKER[0]);
        assert_eq!(
            sheet.get(ox + 2 * (TILE_EXTENT + PANEL_GAP), oy),
            [200, 100, 50, 255]
        );
        let swatch = (ox + cell_w - SWATCH / 2, oy + TILE_EXTENT + 4 + SWATCH / 2);
        assert_eq!(sheet.get(swatch.0, swatch.1), [10, 20, 30, 255]);
        let four_lines = TILE_EXTENT + 4 + 4 * LINE_H;
        assert_eq!(sheet.height, PAD + title_h + PAD + four_lines + PAD);
    }

    #[test]
    fn a_label_wraps_at_spaces_and_breaks_a_long_word() {
        assert_eq!(
            wrap("arctic blue camo plate", 11),
            ["arctic blue", "camo plate"]
        );
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), [""]);
        assert_eq!(wrap("a b", 10), ["a b"]);
    }

    #[test]
    fn a_label_draws_its_glyphs_in_ink() {
        let mut sheet = Sheet::new(40, 20);
        text(&mut sheet, 0, 0, "1", 1);
        // '1' row 0 is 0x04: only the middle column is set.
        assert_eq!(sheet.get(2, 0), INK);
        assert_eq!(sheet.get(0, 0), BACKGROUND);
        // Row 6 is 0x0E: columns 1 to 3.
        assert_eq!(sheet.get(1, 6), INK);
        assert_eq!(sheet.get(3, 6), INK);
        assert_eq!(sheet.get(4, 6), BACKGROUND);
    }

    #[test]
    fn every_glyph_fits_five_columns_and_lower_case_draws_as_upper() {
        for character in (b' '..=b'~').map(char::from) {
            assert!(glyph(character).iter().all(|row| *row < 0x20));
        }
        assert_eq!(glyph('x'), glyph('X'));
        assert_ne!(glyph('X'), glyph('?'), "X is a glyph of its own");
    }

    #[test]
    fn rows_grow_with_the_tile_count() {
        let rgba = [0u8; 4];
        let tile = Tile {
            lines: Default::default(),
            width: 1,
            height: 1,
            rgba: &rgba,
            alpha_drawn: false,
            colour_panel: false,
            swatch: None,
        };
        let one = render("", std::slice::from_ref(&tile));
        let seven = render("", &vec![tile; 7]);
        assert!(seven.height > one.height);
    }
}
