//! The sprite tool's corner marks, cleared on request
//! ([ADR 0042](../../../docs/decisions/0042-the-sprite-corner-marks-are-cleared.md)).
//!
//! 121 of the archive's 711 distinct mission images stamp all four corners,
//! and 500 corner texels on 128 images carry the mark: a lone black texel at
//! transparency 238 with nothing visible beside it. The shipped device keeps
//! the high nibble of the transparency, so it draws each one at one level in
//! fifteen, a faint dark dot at every corner of the sprite; the PPC bolt,
//! whose model stacks two sprite tags, shows them most. See `docs/formats/cel.md`,
//! *Four corner texels just short of clear*.
//!
//! **Only the corners.** Transparency 238 is also the art's own faintest level:
//! one explosion frame draws 130 texels at it in its glow, and a stray fringe
//! texel inside a drawing cannot be told from a mark. A corner texel alone at
//! that value, with every neighbour clear on the device, is the tool's.
//!
//! This runs on the mission's decoded images, above the recovered decoders,
//! which keep producing exactly what the archive holds.

use mercs_render::texture::{Texture, device_alpha};

/// The mark's transparency, as the `CEL` record stores it: `255 - alpha`.
pub const MARK_TRANSPARENCY: u8 = 238;

/// Clear every corner mark in `images`, returning how many texels it cleared.
///
/// A corner texel is a mark when its transparency is [`MARK_TRANSPARENCY`] and
/// each of its three neighbours inside the image draws nothing on the device.
pub fn clear(images: &mut [Texture]) -> usize {
    images.iter_mut().map(clear_one).sum()
}

fn clear_one(image: &mut Texture) -> usize {
    let (w, h) = (usize::from(image.width), usize::from(image.height));
    if w < 2 || h < 2 || image.texels.len() != w * h {
        return 0;
    }
    let mut cleared = 0;
    // Each corner, and the step inwards along each axis.
    for (x, y, dx, dy) in [
        (0, 0, 1isize, 1isize),
        (w - 1, 0, -1, 1),
        (0, h - 1, 1, -1),
        (w - 1, h - 1, -1, -1),
    ] {
        let at = |x: usize, y: usize| y * w + x;
        let inward = |v: usize, d: isize| v.wrapping_add_signed(d);
        let texel = image.texels[at(x, y)];
        if 255 - texel[3] != MARK_TRANSPARENCY {
            continue;
        }
        let beside = [
            at(inward(x, dx), y),
            at(x, inward(y, dy)),
            at(inward(x, dx), inward(y, dy)),
        ];
        if beside
            .iter()
            .all(|&i| device_alpha(image.texels[i][3]) == 0)
        {
            image.texels[at(x, y)] = [0, 0, 0, 0];
            cleared += 1;
        }
    }
    cleared
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: [u8; 4] = [0, 0, 0, 255 - MARK_TRANSPARENCY];

    fn image(w: u16, h: u16) -> Texture {
        Texture {
            width: w,
            height: h,
            mode_word: 3,
            texels: vec![[0; 4]; usize::from(w) * usize::from(h)],
        }
    }

    #[test]
    fn the_four_stamped_corners_are_cleared() {
        let mut t = image(4, 3);
        for i in [0, 3, 8, 11] {
            t.texels[i] = MARK;
        }
        assert_eq!(clear(std::slice::from_mut(&mut t)), 4);
        assert!(t.texels.iter().all(|p| *p == [0; 4]));
    }

    /// A corner the art reaches is drawing, not a mark, and a faint texel
    /// anywhere else is left: the art uses the same transparency.
    #[test]
    fn a_drawn_corner_and_an_inner_texel_are_kept() {
        let mut t = image(4, 4);
        t.texels[0] = MARK;
        t.texels[1] = [200, 200, 255, 255];
        t.texels[5] = MARK;
        t.texels[15] = [10, 10, 10, 250];
        assert_eq!(clear(std::slice::from_mut(&mut t)), 0);
        assert_eq!(t.texels[0], MARK);
        assert_eq!(t.texels[5], MARK);
        assert_eq!(t.texels[15], [10, 10, 10, 250]);
    }

    /// A neighbour the device would not draw does not make the corner art:
    /// transparency 240 and above is nothing on the shipped device.
    #[test]
    fn a_neighbour_the_device_drops_does_not_count() {
        let mut t = image(3, 3);
        t.texels[0] = MARK;
        t.texels[1] = [0, 0, 0, 15];
        assert_eq!(clear(std::slice::from_mut(&mut t)), 1);
    }
}
