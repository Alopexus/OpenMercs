//! **The title's live backdrop, its CPU half**: the owner's title picture as
//! painted planes over a sky drawn in code, moved a little against the
//! pointer, with smoke, embers, burning tatters, ash, distant gunfire and
//! lightning. Owner-asked (2026-09-25); nothing here is recovered.
//!
//! **The planes are the owner's**, in `assets/Menu_Background_3D_2`: five of
//! the six layers of `Menu_Background.png`, each on a canvas widened where
//! its content runs off the frame so it can travel. `Anchors.txt` there says
//! where the original 1672 by 941 frame sits on each widened canvas, and a
//! crop at that anchor reproduces the old unwidened layer exactly.
//! Composited back to front, 05 to 01, over the sky, they are the picture.
//!
//! **The sky is not the sixth layer.** `06_Background.png` is one frozen
//! frame of cloud and smoke, and warping it could only make it shimmer in
//! place; the owner asked for it to be made again in code so the smoke rises
//! and the clouds move (2026-09-25). The shader draws it
//! (`hardware/title_backdrop.wgsl`), matched to the picture's composition:
//! a saturated red field, the sun, and the dark smoke mass down the left
//! whose edge runs from about x 1100 at the top of the frame to 700 at the
//! foot, where the menu sits.
//!
//! **Everything that moves is a pure function of time.** Each particle's
//! life is found from the clock and its own index, never stepped, so a frame
//! at a given second is always the same frame, the screen self-test's
//! picture is repeatable, and nothing accumulates. The GPU half is
//! `hardware/title_backdrop.rs`; a machine without a device keeps the still
//! (`branding::paint_title_background`), framed identically.

use std::f32::consts::TAU;

/// **The still**: `Menu_Background.png` as supplied, which the title shows
/// where there is no device and which fades into the live scene where there
/// is. Kept here rather than in `crate::branding`, which draws it, so the
/// device's half (`hardware/title_backdrop.rs`) needs nothing else of the
/// client's.
pub const STILL: &[u8] = include_bytes!("../../../assets/Menu_Background.png");

/// The original frame, in image pixels. Every position below is in it: `x`
/// right and `y` down from the frame's top left.
pub const FRAME: [f32; 2] = [1672.0, 941.0];

/// **The scene is drawn this much larger than a cover fit**, so a plane has
/// room to travel before the frame's edge. The still is framed the same, so
/// the two agree at rest. About what the still's old 64-point bleed gave.
pub const ZOOM: f32 = 1.08;

/// The depths things move at: a plane, and everything drawn with it.
pub const SKY: usize = 0;
pub const RIGHT_REAR: usize = 1;
pub const CITY: usize = 2;
pub const CLIFF: usize = 3;
pub const MECH: usize = 4;
pub const GROUND: usize = 5;
/// Nearer than any plane: the closest ash and embers.
pub const NEAR: usize = 6;
/// Pinned at rest: the still, while it fades out over the live scene.
pub const PINNED: usize = 7;
pub const SLOTS: usize = 8;

/// **How far each depth travels** with the pointer at the frame's edge, in
/// image pixels, `[x, y]`. Nearer is further, and up and down is less than
/// across. The test `no_plane_shows_a_cut_edge` holds these against the
/// planes' margins: the foreground's left edge and the Mech's top are cut
/// with no margin at all, so the zoom's 4 per cent is what they spend.
pub const TRAVEL: [[f32; 2]; SLOTS] = [
    [8.0, 4.0],
    [14.0, 6.0],
    [18.0, 8.0],
    [24.0, 10.0],
    [34.0, 14.0],
    [46.0, 18.0],
    [64.0, 24.0],
    [0.0, 0.0],
];

/// Where the original frame sits on a widened canvas (`Anchors.txt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    TopLeft,
    TopRight,
}

/// How a plane is shaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain = 0,
    /// The flag on the right city, cut from its plane to wave.
    Flag = 1,
    /// The still picture, fading out as the live scene arrives.
    Still = 2,
}

struct Spec {
    png: &'static [u8],
    anchor: Anchor,
    slot: usize,
}

/// The owner's planes, back to front.
const PLANES: [Spec; 5] = [
    Spec {
        png: include_bytes!("../../../assets/Menu_Background_3D_2/05_Background_Right_Rear.png"),
        anchor: Anchor::TopLeft,
        slot: RIGHT_REAR,
    },
    Spec {
        png: include_bytes!("../../../assets/Menu_Background_3D_2/04_Background_Left_Layer_2.png"),
        anchor: Anchor::TopLeft,
        slot: CITY,
    },
    Spec {
        png: include_bytes!("../../../assets/Menu_Background_3D_2/03_Background_Left_Layer_1.png"),
        anchor: Anchor::TopRight,
        slot: CLIFF,
    },
    Spec {
        // The owner's head fix (2026-09-25): 570 pixels about the cockpit
        // that the first cut of this plane had lost.
        png: include_bytes!("../../../assets/Menu_Background_3D_2/02_Foreground_Mech_headfix.png"),
        anchor: Anchor::TopLeft,
        slot: MECH,
    },
    Spec {
        png: include_bytes!("../../../assets/Menu_Background_3D_2/01_Foreground_Right.png"),
        anchor: Anchor::TopLeft,
        slot: GROUND,
    },
];

/// One plane ready to upload: **premultiplied** RGBA, where its top left
/// sits in the frame, its depth and its shading.
pub struct Plane {
    pub image: image::RgbaImage,
    pub origin: [f32; 2],
    pub slot: usize,
    pub kind: Kind,
}

/// The planes in drawing order, the flag after the plane it was cut from.
pub struct Planes {
    pub planes: Vec<Plane>,
}

/// Where a canvas of this width puts its top left in the frame.
fn origin(anchor: Anchor, width: u32) -> [f32; 2] {
    match anchor {
        Anchor::TopLeft => [0.0, 0.0],
        Anchor::TopRight => [FRAME[0] - width as f32, 0.0],
    }
}

/// **The flag's pole**: the left edge of the pole on the right city, per
/// frame row, measured from the plane's alpha (2026-09-25). The flag is
/// everything left of it, down to the posts at its foot; the pole stays in
/// the plane.
pub fn pole_left(y: f32) -> f32 {
    1606.0 + (y - 435.0) * 0.107
}

/// The box the flag is cut from, in frame pixels: `[left, top, right,
/// bottom)`.
pub const FLAG_BOX: [u32; 4] = [1496, 408, 1612, 592];

/// Whether a pixel of the right city's plane is the flag's.
fn in_flag(x: u32, y: u32) -> bool {
    let [left, top, right, bottom] = FLAG_BOX;
    if x < left || x >= right || y < top || y >= bottom {
        return false;
    }
    // The posts at the pole's foot are not the flag.
    if x > 1596 && y > 548 {
        return false;
    }
    (x as f32) < pole_left(y as f32) - 1.0
}

/// Take the flag out of the right city's plane, whose top left is the
/// frame's, into an image of its own over [`FLAG_BOX`].
fn cut_flag(rear: &mut image::RgbaImage) -> image::RgbaImage {
    let [left, top, right, bottom] = FLAG_BOX;
    let mut flag = image::RgbaImage::new(right - left, bottom - top);
    for y in top..bottom.min(rear.height()) {
        for x in left..right.min(rear.width()) {
            if in_flag(x, y) {
                flag.put_pixel(x - left, y - top, *rear.get_pixel(x, y));
                rear.put_pixel(x, y, image::Rgba([0; 4]));
            }
        }
    }
    flag
}

fn premultiply(image: &mut image::RgbaImage) {
    for pixel in image.pixels_mut() {
        let a = u16::from(pixel[3]);
        for c in 0..3 {
            pixel[c] = ((u16::from(pixel[c]) * a + 127) / 255) as u8;
        }
    }
}

fn decode(png: &[u8]) -> Result<image::RgbaImage, String> {
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map(image::DynamicImage::into_rgba8)
        .map_err(|e| e.to_string())
}

/// **Decode every plane**, cut the flag and premultiply: the slow half of
/// making the backdrop, a few hundred milliseconds in a release build, done
/// off the window's thread.
pub fn load() -> Result<Planes, String> {
    let mut planes = Vec::new();
    for spec in &PLANES {
        let mut image = decode(spec.png)?;
        let at = origin(spec.anchor, image.width());
        let flag = (spec.slot == RIGHT_REAR).then(|| cut_flag(&mut image));
        premultiply(&mut image);
        planes.push(Plane {
            image,
            origin: at,
            slot: spec.slot,
            kind: Kind::Plain,
        });
        if let Some(mut flag) = flag {
            premultiply(&mut flag);
            planes.push(Plane {
                image: flag,
                origin: [FLAG_BOX[0] as f32, FLAG_BOX[1] as f32],
                slot: spec.slot,
                kind: Kind::Flag,
            });
        }
    }
    // The still, last: drawn over everything while it fades.
    let mut still = decode(STILL)?;
    premultiply(&mut still);
    planes.push(Plane {
        image: still,
        origin: [0.0, 0.0],
        slot: PINNED,
        kind: Kind::Still,
    });
    Ok(Planes { planes })
}

/// **The sky's light map**: how bright the sky is across the frame, a 48 by
/// 27 grid of the red level (0 to 255) over the widened sky's canvas, which
/// runs from frame `(-167, -94)` for 2006 by 1129 pixels (the shader's
/// `sky` reads it there). Measured from
/// `06_Background.png`, box-averaged and blurred (2026-09-25), and nothing
/// finer: it says only where the smoke is dark and the cloud red, so the
/// sky the shader draws keeps the picture's composition while every cloud,
/// wisp and billow in it is made there and moves.
pub const SKY_LIGHT_SIZE: [u32; 2] = [48, 27];
#[rustfmt::skip]
pub const SKY_LIGHT: [u8; 48 * 27] = [
    3, 3, 2, 1, 2, 4, 3, 4, 4, 5, 8, 12, 13, 12, 13, 16, 15, 17, 23, 32, 43, 60, 87, 121, 141, 148, 147, 139, 135, 139, 146, 172, 197, 202, 188, 171, 162, 156, 155, 154, 160, 177, 189, 192, 195, 197, 190, 180,
    3, 3, 2, 2, 3, 4, 4, 4, 4, 5, 8, 11, 11, 12, 12, 13, 14, 15, 20, 28, 41, 56, 81, 114, 137, 146, 147, 143, 137, 137, 143, 160, 180, 190, 184, 174, 165, 158, 153, 151, 162, 178, 185, 183, 182, 186, 187, 180,
    3, 3, 3, 3, 4, 4, 5, 5, 4, 4, 7, 9, 12, 13, 12, 14, 15, 15, 19, 27, 36, 51, 73, 104, 131, 142, 150, 147, 144, 147, 152, 160, 170, 180, 182, 174, 165, 160, 156, 154, 165, 178, 181, 178, 179, 186, 189, 182,
    3, 3, 3, 3, 4, 4, 4, 3, 3, 4, 5, 8, 11, 10, 10, 11, 13, 12, 16, 23, 35, 51, 70, 95, 118, 133, 151, 155, 157, 166, 172, 171, 172, 178, 182, 173, 166, 169, 173, 173, 181, 191, 191, 185, 178, 178, 182, 180,
    2, 2, 3, 3, 4, 3, 3, 2, 3, 4, 4, 6, 8, 9, 8, 8, 11, 12, 15, 21, 33, 46, 57, 71, 88, 112, 148, 166, 173, 183, 187, 177, 165, 165, 172, 168, 165, 174, 191, 198, 201, 205, 200, 187, 174, 167, 170, 171,
    3, 3, 3, 3, 3, 3, 2, 3, 3, 2, 2, 3, 6, 6, 5, 6, 9, 11, 15, 23, 32, 42, 49, 57, 72, 101, 141, 166, 183, 196, 199, 186, 167, 161, 165, 166, 163, 174, 195, 207, 208, 202, 189, 178, 172, 169, 169, 169,
    3, 3, 4, 3, 3, 2, 2, 3, 4, 3, 2, 3, 4, 4, 5, 7, 9, 13, 19, 22, 26, 32, 39, 51, 74, 106, 136, 153, 173, 196, 205, 197, 181, 173, 170, 167, 165, 171, 190, 203, 208, 201, 186, 175, 173, 175, 175, 170,
    4, 4, 3, 3, 4, 3, 3, 3, 3, 4, 3, 2, 3, 4, 6, 8, 10, 14, 19, 21, 23, 28, 37, 51, 70, 103, 134, 150, 166, 184, 197, 198, 190, 183, 176, 168, 167, 174, 191, 202, 204, 194, 184, 176, 177, 178, 173, 165,
    4, 4, 3, 3, 4, 3, 3, 4, 3, 3, 3, 2, 2, 3, 6, 7, 8, 11, 18, 22, 25, 32, 42, 58, 70, 95, 131, 157, 172, 182, 188, 188, 186, 179, 171, 168, 175, 183, 191, 201, 205, 198, 188, 183, 179, 173, 165, 165,
    5, 4, 3, 3, 4, 4, 4, 3, 3, 2, 2, 2, 1, 3, 4, 7, 10, 11, 16, 22, 30, 44, 61, 72, 83, 105, 139, 160, 171, 183, 184, 182, 180, 173, 169, 183, 197, 200, 201, 210, 214, 211, 205, 198, 188, 178, 172, 180,
    5, 4, 4, 4, 5, 4, 4, 3, 3, 2, 2, 2, 2, 3, 4, 6, 10, 14, 17, 26, 38, 61, 89, 97, 100, 124, 155, 167, 173, 186, 191, 188, 184, 179, 181, 195, 206, 207, 207, 209, 211, 206, 198, 195, 190, 186, 186, 191,
    4, 4, 5, 5, 5, 5, 4, 3, 3, 2, 3, 2, 2, 3, 5, 6, 9, 14, 22, 35, 51, 73, 102, 110, 108, 129, 162, 178, 185, 193, 199, 198, 193, 189, 190, 193, 194, 193, 195, 195, 197, 194, 187, 186, 185, 186, 190, 193,
    3, 4, 3, 4, 5, 5, 4, 4, 3, 2, 3, 4, 4, 4, 6, 7, 11, 18, 27, 42, 61, 81, 99, 110, 118, 139, 165, 179, 190, 198, 202, 199, 191, 183, 188, 192, 191, 190, 192, 195, 201, 199, 195, 190, 182, 176, 181, 191,
    4, 4, 4, 5, 9, 9, 6, 6, 7, 4, 5, 7, 6, 7, 7, 9, 14, 18, 27, 46, 67, 87, 101, 114, 131, 152, 172, 184, 191, 198, 201, 194, 182, 173, 179, 194, 200, 201, 204, 207, 211, 210, 205, 198, 189, 180, 183, 194,
    4, 4, 4, 7, 9, 9, 7, 8, 10, 9, 8, 8, 7, 7, 8, 11, 15, 20, 29, 45, 64, 83, 102, 124, 142, 156, 176, 185, 187, 189, 194, 193, 187, 182, 189, 201, 209, 214, 217, 220, 219, 216, 210, 206, 202, 197, 200, 205,
    3, 3, 3, 5, 6, 6, 7, 10, 14, 14, 11, 9, 10, 11, 12, 16, 21, 27, 34, 47, 63, 82, 101, 124, 144, 159, 172, 169, 165, 171, 185, 197, 201, 201, 205, 211, 215, 218, 221, 224, 221, 217, 211, 210, 211, 209, 212, 214,
    3, 2, 3, 4, 3, 4, 7, 15, 19, 19, 15, 14, 17, 19, 20, 24, 31, 38, 44, 53, 67, 88, 105, 122, 139, 159, 167, 149, 134, 146, 166, 187, 201, 209, 214, 218, 221, 226, 231, 230, 225, 219, 213, 209, 206, 211, 219, 222,
    2, 2, 2, 3, 4, 5, 9, 16, 20, 20, 19, 22, 26, 25, 27, 34, 45, 55, 61, 62, 75, 99, 121, 138, 147, 156, 156, 136, 122, 135, 157, 182, 193, 206, 218, 222, 224, 230, 238, 235, 225, 215, 203, 198, 197, 207, 219, 225,
    3, 3, 3, 3, 3, 4, 8, 14, 18, 19, 23, 29, 31, 32, 34, 43, 55, 69, 75, 73, 85, 113, 139, 156, 163, 164, 158, 143, 128, 131, 152, 181, 191, 203, 215, 218, 216, 221, 230, 227, 214, 198, 188, 191, 196, 202, 212, 221,
    3, 3, 4, 3, 3, 3, 5, 8, 12, 15, 21, 27, 31, 35, 43, 55, 66, 77, 80, 81, 93, 124, 153, 168, 175, 177, 173, 163, 150, 146, 160, 184, 194, 200, 210, 218, 217, 214, 214, 210, 199, 186, 188, 204, 208, 208, 215, 222,
    4, 4, 3, 3, 2, 2, 3, 4, 7, 9, 14, 21, 26, 34, 49, 62, 75, 90, 93, 93, 112, 139, 159, 168, 181, 186, 183, 177, 165, 162, 180, 200, 206, 208, 215, 221, 222, 216, 209, 203, 195, 189, 198, 213, 215, 214, 214, 218,
    5, 4, 4, 3, 2, 2, 2, 3, 4, 6, 9, 14, 20, 30, 45, 59, 78, 105, 112, 107, 126, 156, 169, 174, 185, 192, 188, 181, 176, 178, 192, 204, 207, 208, 209, 212, 214, 212, 210, 206, 199, 196, 199, 202, 200, 203, 200, 204,
    5, 4, 3, 3, 3, 3, 3, 3, 4, 6, 8, 11, 18, 29, 44, 62, 83, 106, 115, 113, 129, 161, 179, 186, 192, 197, 192, 185, 182, 185, 189, 191, 190, 193, 192, 197, 204, 207, 208, 201, 192, 193, 196, 195, 193, 194, 195, 201,
    6, 4, 4, 4, 3, 3, 5, 5, 4, 7, 8, 12, 20, 30, 46, 67, 87, 103, 113, 121, 141, 165, 178, 188, 195, 198, 190, 179, 171, 180, 188, 191, 192, 192, 193, 195, 201, 205, 202, 190, 177, 180, 192, 201, 203, 202, 205, 208,
    9, 6, 6, 7, 5, 5, 7, 6, 7, 6, 8, 13, 19, 28, 44, 68, 88, 103, 117, 134, 153, 173, 186, 191, 194, 195, 185, 172, 165, 173, 189, 198, 202, 204, 202, 199, 200, 200, 197, 190, 182, 184, 198, 209, 213, 215, 219, 219,
    9, 7, 8, 11, 10, 9, 8, 7, 7, 7, 11, 14, 20, 29, 44, 65, 82, 101, 124, 143, 156, 174, 184, 185, 185, 188, 188, 182, 178, 185, 199, 207, 212, 214, 213, 207, 204, 201, 200, 200, 199, 202, 209, 215, 217, 220, 224, 225,
    5, 7, 10, 14, 14, 12, 10, 10, 10, 11, 14, 18, 24, 33, 48, 65, 80, 97, 122, 146, 161, 174, 172, 168, 172, 184, 195, 196, 195, 198, 207, 211, 212, 214, 216, 212, 205, 201, 202, 206, 208, 211, 214, 218, 221, 224, 228, 227,
];

/// How the frame lands on a screen of `size` pixels: pixels per image pixel,
/// and where the frame's top left falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub scale: f32,
    pub origin: [f32; 2],
}

/// Cover the screen, then [`ZOOM`], about its centre.
#[must_use]
pub fn view(size: [f32; 2]) -> View {
    let scale = (size[0] / FRAME[0]).max(size[1] / FRAME[1]) * ZOOM;
    View {
        scale,
        origin: [
            size[0] * 0.5 - FRAME[0] * 0.5 * scale,
            size[1] * 0.5 - FRAME[1] * 0.5 * scale,
        ],
    }
}

/// **Where the scene is looking**: the pointer, eased, plus a slow drift of
/// its own so the scene is never quite still with no mouse on it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Parallax {
    /// Eased, `-1` to `1` across the screen, `y` down.
    pub cursor: [f32; 2],
}

/// How quickly the scene follows the pointer: the time constant, seconds.
const FOLLOW_SECONDS: f32 = 0.45;
/// The drift's reach, as a share of full deflection.
pub(crate) const DRIFT: f32 = 0.14;

impl Parallax {
    /// Follow `target`, the pointer across the screen from `-1` to `1`, or
    /// the centre when there is none, for `dt` seconds.
    pub fn follow(&mut self, target: Option<[f32; 2]>, dt: f32) {
        let target = target.map_or([0.0, 0.0], |t| {
            [t[0].clamp(-1.0, 1.0), t[1].clamp(-1.0, 1.0)]
        });
        let k = 1.0 - (-dt.max(0.0) / FOLLOW_SECONDS).exp();
        self.cursor[0] += (target[0] - self.cursor[0]) * k;
        self.cursor[1] += (target[1] - self.cursor[1]) * k;
    }

    /// Each depth's travel at `time`, in image pixels. The planes move
    /// against the pointer, the near ones furthest.
    #[must_use]
    pub fn offsets(&self, time: f64) -> [[f32; 2]; SLOTS] {
        let drift = drift(time);
        let look = [
            (self.cursor[0] * (1.0 - DRIFT) + drift[0]).clamp(-1.0, 1.0),
            (self.cursor[1] * (1.0 - DRIFT) + drift[1]).clamp(-1.0, 1.0),
        ];
        std::array::from_fn(|slot| [-look[0] * TRAVEL[slot][0], -look[1] * TRAVEL[slot][1]])
    }
}

fn drift(time: f64) -> [f32; 2] {
    let t = time as f32;
    [
        DRIFT * (0.11 * t).sin() * (0.043 * t + 1.0).cos(),
        DRIFT * 0.7 * (0.083 * t + 2.0).sin(),
    ]
}

// ---------------------------------------------------------------------------
// The effects.

/// The shapes a sprite can be (`title_backdrop.wgsl` draws each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A soft light: embers, fire, muzzle flashes, flak. Adds.
    Glow = 0,
    /// A light drawn out along the sprite's length: tracers and the bolt.
    Streak = 1,
    /// A flake of ash, blended over.
    Ash = 2,
    /// A scrap of burning cloth, blended over with its burning edge added.
    Tatter = 3,
}

/// Which pass a sprite is drawn in, back to front between the planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Over the sky, behind every plane: the gunfire, the bolt, flashes.
    Far = 0,
    /// Over the cliff: its fires and their embers.
    Cliff = 1,
    /// Over the Mech: the light in its guns.
    Mech = 2,
    /// Over the ground, in front of everything.
    Front = 3,
}
pub const STAGES: usize = 4;

/// One sprite: a quad centred at `at` in frame pixels, `size` across (its
/// length along `angle`, then its width), moving with depth `slot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub at: [f32; 2],
    pub size: [f32; 2],
    /// Straight colour, `0..1`, and its opacity or, for a light, its
    /// strength.
    pub colour: [f32; 4],
    pub angle: f32,
    pub shape: Shape,
    pub slot: usize,
    /// Per-sprite variety for the shader: a seed, then shape-specific.
    pub extra: [f32; 4],
}

/// A lightning stroke's light in the clouds: where, how bright now, how far
/// it reaches. `strength` 0 is none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strike {
    pub at: [f32; 2],
    pub strength: f32,
    pub reach: f32,
}

/// Everything that moves, at one instant.
#[derive(Default)]
pub struct Effects {
    pub stages: [Vec<Sprite>; STAGES],
    pub strike: Strike,
}

impl Effects {
    fn push(&mut self, stage: Stage, sprite: Sprite) {
        self.stages[stage as usize].push(sprite);
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.stages.iter().map(Vec::len).sum()
    }
}

fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_add(0x7F4A_7C15).wrapping_mul(0x85EB_CA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    x
}

/// A number in `[0, 1)` from three keys.
fn rand(a: u32, b: u32, c: u32) -> f32 {
    (hash(hash(a, b), c) >> 8) as f32 / 16_777_216.0
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// **The wind blows right to left**, as the flag streams, in gusts. This is
/// its run: the integral of its strength over time, so a particle's drift
/// is the run between its birth and now and a gust moves every particle
/// alike rather than jolting the old ones.
fn wind_run(t: f64) -> f64 {
    t - (0.3 / 0.21) * (0.21 * t).cos() - (0.15 / 0.53) * (0.53 * t + 2.0).cos()
}

fn gust(t: f64) -> f32 {
    (1.0 + 0.3 * (0.21 * t).sin() + 0.15 * (0.53 * t + 2.0).sin()) as f32
}

/// A particle that is born, lives `period` seconds and is born again: which
/// life it is on and how old it is in it. Particles of one stream are spread
/// through the period by their index.
fn cycle(t: f64, stream: u32, index: u32, period: f32) -> (u32, f32) {
    let period = f64::from(period);
    let x = t + f64::from(rand(stream, index, 0x5EED)) * period;
    let life = (x / period).floor();
    (life as i64 as u32, (x - life * period) as f32)
}

/// Where embers rise from: a stretch of the frame, a depth and a pass.
struct Fires {
    stream: u32,
    from: [f32; 2],
    to: [f32; 2],
    count: u32,
    size: [f32; 2],
    slot: usize,
    stage: Stage,
}

/// The fires, read off the planes' own hot pixels (2026-09-25): the glow at
/// the cliff's edge by the distant Mechs, the rubble about the Mech's feet,
/// and the ground along the foot of the frame.
const FIRES: [Fires; 4] = [
    Fires {
        stream: 1,
        from: [860.0, 800.0],
        to: [1010.0, 845.0],
        count: 26,
        size: [1.1, 2.2],
        slot: CLIFF,
        stage: Stage::Cliff,
    },
    Fires {
        stream: 2,
        from: [1340.0, 780.0],
        to: [1640.0, 850.0],
        count: 30,
        size: [1.6, 3.0],
        slot: GROUND,
        stage: Stage::Front,
    },
    Fires {
        stream: 3,
        from: [620.0, 880.0],
        to: [1300.0, 941.0],
        count: 34,
        size: [1.8, 3.4],
        slot: GROUND,
        stage: Stage::Front,
    },
    Fires {
        stream: 4,
        from: [1480.0, 700.0],
        to: [1672.0, 760.0],
        count: 14,
        size: [0.9, 1.6],
        slot: RIGHT_REAR,
        stage: Stage::Far,
    },
];

/// Ember colour for heat `h`, 1 fresh and 0 spent.
fn ember_colour(h: f32) -> [f32; 3] {
    [1.0, lerp(0.16, 0.72, h * h), lerp(0.02, 0.28, h * h * h)]
}

fn embers(t: f64, effects: &mut Effects, strength: f32) {
    for fire in &FIRES {
        for i in 0..fire.count {
            let period = 4.5 + 3.5 * rand(fire.stream, i, 1);
            let (life, age) = cycle(t, fire.stream, i, period);
            let lives = period * 0.85;
            if age > lives {
                continue;
            }
            let s = hash(hash(fire.stream, i), life);
            let r = |k: u32| rand(s, k, 7);
            let start = [
                lerp(fire.from[0], fire.to[0], r(1)),
                lerp(fire.from[1], fire.to[1], r(2)),
            ];
            let rise = lerp(18.0, 52.0, r(3));
            let wind = lerp(22.0, 60.0, r(4));
            let born = t - f64::from(age);
            let drift = (wind_run(t) - wind_run(born)) as f32 * wind;
            let sway = lerp(4.0, 16.0, r(5)) * (age * lerp(1.2, 2.6, r(6)) + r(7) * TAU).sin();
            let at = [
                start[0] - drift + sway,
                start[1] - rise * age - 3.0 * age * age,
            ];
            let heat = 1.0 - age / lives;
            let fade = smoothstep(0.0, 0.35, age) * (1.0 - smoothstep(0.55, 1.0, age / lives));
            let flicker = 0.72 + 0.28 * (age * 17.0 + r(8) * 9.0).sin() * (age * 7.3).sin();
            let size = lerp(fire.size[0], fire.size[1], r(9));
            let [red, green, blue] = ember_colour(heat);
            let velocity = [-wind * gust(t), -rise - 6.0 * age];
            let speed = velocity[0].hypot(velocity[1]);
            effects.push(
                fire.stage,
                Sprite {
                    at,
                    size: [size * (1.0 + speed * 0.03), size],
                    colour: [red, green, blue, fade * flicker * strength * 1.4],
                    angle: velocity[1].atan2(velocity[0]),
                    shape: Shape::Glow,
                    slot: fire.slot,
                    extra: [r(10), 0.0, 0.0, 0.0],
                },
            );
        }
    }
    // A few near and out of focus: large, faint and quick.
    for i in 0..7 {
        let period = 5.0 + 4.0 * rand(9, i, 1);
        let (life, age) = cycle(t, 9, i, period);
        let lives = period * 0.6;
        if age > lives {
            continue;
        }
        let s = hash(hash(9, i), life);
        let r = |k: u32| rand(s, k, 7);
        let born = t - f64::from(age);
        let at = [
            lerp(700.0, 1750.0, r(1)) - (wind_run(t) - wind_run(born)) as f32 * 90.0,
            lerp(700.0, 960.0, r(2)) - lerp(40.0, 90.0, r(3)) * age,
        ];
        let fade = smoothstep(0.0, 0.5, age) * (1.0 - smoothstep(0.5, 1.0, age / lives));
        let [red, green, blue] = ember_colour(0.6 + 0.4 * r(4));
        effects.push(
            Stage::Front,
            Sprite {
                at,
                size: [lerp(7.0, 13.0, r(5)); 2],
                colour: [red, green, blue, 0.35 * fade * strength],
                angle: 0.0,
                shape: Shape::Glow,
                slot: NEAR,
                extra: [r(6), 1.0, 0.0, 0.0],
            },
        );
    }
}

fn wrap(x: f32, low: f32, high: f32) -> f32 {
    low + (x - low).rem_euclid(high - low)
}

fn ash(t: f64, effects: &mut Effects, strength: f32) {
    for i in 0..90u32 {
        let r = |k: u32| rand(21, i, k);
        let slot = [MECH, GROUND, GROUND, NEAR][(r(1) * 4.0) as usize];
        let near = match slot {
            MECH => 0.6,
            GROUND => 1.0,
            _ => 1.7,
        };
        let fall = lerp(9.0, 26.0, r(2)) * near;
        let wind = lerp(18.0, 44.0, r(3)) * near;
        let flutter = lerp(0.6, 1.6, r(4));
        let tf = t as f32;
        let at = [
            wrap(
                r(5) * 2000.0 - wind * wind_run(t) as f32 + 9.0 * (tf * flutter + r(6) * TAU).sin(),
                -120.0,
                FRAME[0] + 120.0,
            ),
            wrap(r(7) * 1100.0 + fall * tf, -80.0, FRAME[1] + 40.0),
        ];
        let lit = r(8) < 0.18;
        let grey = lerp(0.26, 0.55, r(9));
        let colour = if lit {
            [0.9, 0.36, 0.14]
        } else {
            [grey, grey * 0.9, grey * 0.86]
        };
        let size = lerp(1.3, 3.2, r(10)) * near;
        let spin = tf * lerp(0.8, 2.6, r(11)) + r(12) * TAU;
        effects.push(
            Stage::Front,
            Sprite {
                at,
                size: [size * (spin * 1.7).cos().abs().max(0.25), size * 0.8],
                colour: [
                    colour[0],
                    colour[1],
                    colour[2],
                    lerp(0.35, 0.8, r(13)) * strength,
                ],
                angle: spin,
                shape: Shape::Ash,
                slot,
                extra: [r(14), f32::from(u8::from(lit)), 0.0, 0.0],
            },
        );
    }
}

/// A burning scrap's place `u` of the way along its flight.
struct Flight {
    start: [f32; 2],
    end: [f32; 2],
    bob: f32,
    waves: f32,
    phase: f32,
}

impl Flight {
    fn at(&self, u: f32) -> [f32; 2] {
        [
            lerp(self.start[0], self.end[0], u),
            lerp(self.start[1], self.end[1], u * u)
                + self.bob * (u * self.waves * std::f32::consts::TAU + self.phase).sin(),
        ]
    }
}

fn tatters(t: f64, effects: &mut Effects, strength: f32) {
    for i in 0..4u32 {
        let period = 11.0 + 7.0 * rand(31, i, 1);
        let (life, age) = cycle(t, 31, i, period);
        let s = hash(hash(31, i), life);
        let r = |k: u32| rand(s, k, 3);
        let flies = lerp(7.0, 11.0, r(1));
        if age > flies {
            continue;
        }
        // Most cross in front; one in three further off, behind the Mech.
        let far = r(2) < 0.33;
        // A strip torn from a flag or a tarpaulin: its length.
        let (slot, stage, size) = if far {
            (CLIFF, Stage::Cliff, lerp(20.0, 32.0, r(3)))
        } else {
            (GROUND, Stage::Front, lerp(36.0, 66.0, r(3)))
        };
        let y = lerp(360.0, 800.0, r(4));
        let flight = Flight {
            start: [FRAME[0] + 90.0, y],
            end: [-140.0, y + lerp(-260.0, 60.0, r(5))],
            bob: lerp(18.0, 55.0, r(6)),
            waves: lerp(1.0, 2.6, r(7)),
            phase: r(8) * TAU,
        };
        let u = age / flies;
        let at = flight.at(u);
        let spin = age * lerp(-3.0, 3.0, r(9)) + r(10) * TAU;
        let flip = (age * lerp(2.0, 5.0, r(11)) + r(12) * TAU).cos();
        let burnt = u * lerp(0.2, 0.45, r(13));
        effects.push(
            stage,
            Sprite {
                at,
                size: [size * flip.abs().max(0.22), size * lerp(0.28, 0.42, r(14))],
                colour: [1.0, 1.0, 1.0, strength],
                angle: spin,
                shape: Shape::Tatter,
                slot,
                extra: [r(15), burnt, age, 0.0],
            },
        );
        // The trail it sheds: sparks thrown off where it was a moment ago,
        // each carried on a little the way it was going and lifting.
        let mut back = 0.0;
        for j in 1..=7u32 {
            back += lerp(0.04, 0.2, rand(s, j, 17));
            if back > age {
                break;
            }
            let was = flight.at((age - back) / flies);
            let ahead = flight.at(((age - back) / flies + 0.01).min(1.0));
            let carried = back * lerp(3.0, 9.0, rand(s, j, 21));
            let spark = [
                was[0] + (ahead[0] - was[0]) * carried + lerp(-10.0, 10.0, rand(s, j, 18)),
                was[1] + (ahead[1] - was[1]) * carried - back * lerp(20.0, 55.0, rand(s, j, 19))
                    + lerp(-8.0, 8.0, rand(s, j, 22)),
            ];
            let heat = 1.0 - back;
            if heat <= 0.0 {
                break;
            }
            let [red, green, blue] = ember_colour(heat);
            effects.push(
                stage,
                Sprite {
                    at: spark,
                    size: [size * 0.05 * heat + 0.9; 2],
                    colour: [red, green, blue, heat * 1.2 * strength],
                    angle: 0.0,
                    shape: Shape::Glow,
                    slot,
                    extra: [rand(s, j, 20), 0.0, 0.0, 0.0],
                },
            );
        }
    }
}

/// **The guns**: points behind the skyline, their muzzles hidden, whose
/// tracer climbs into the cloud. Kept right of the menu.
/// Each with the arc it fires in, radians from straight up, negative to
/// the left: the right-hand guns lean left into open sky past the sun, the
/// left-hand one right, away from the menu.
const GUNS: [([f32; 2], usize, [f32; 2]); 4] = [
    ([1560.0, 735.0], RIGHT_REAR, [-0.55, -0.1]),
    ([1640.0, 700.0], RIGHT_REAR, [-0.45, 0.05]),
    ([640.0, 800.0], SKY, [0.05, 0.45]),
    ([1120.0, 800.0], SKY, [-0.25, 0.25]),
];

/// How long a gun's turn is: at most one burst in each.
const BURST_WINDOW: f64 = 5.0;

fn gunfire(t: f64, effects: &mut Effects, strength: f32) {
    for (g, (muzzle, slot, arc)) in GUNS.iter().enumerate() {
        let g = g as u32;
        // The burst now in flight, if any, from this window or the last.
        let window = (t / BURST_WINDOW).floor();
        for w in [window - 1.0, window] {
            let key = w as i64 as u32;
            let r = |k: u32| rand(hash(41, g), key, k);
            if r(0) > 0.55 {
                continue;
            }
            let start = w * BURST_WINDOW + f64::from(r(1)) * BURST_WINDOW * 0.7;
            let rounds = 4 + (r(2) * 8.0) as u32;
            let spacing = lerp(0.08, 0.15, r(3));
            let aim = -std::f32::consts::FRAC_PI_2 + lerp(arc[0], arc[1], r(4));
            let sweep = lerp(-0.14, 0.14, r(5));
            let speed = lerp(430.0, 700.0, r(6));
            let warm = r(7) < 0.7;
            for n in 0..rounds {
                let fired = start + f64::from(n as f32 * spacing);
                let age = (t - fired) as f32;
                if age < 0.0 {
                    continue;
                }
                let q = |k: u32| rand(hash(41, g), key.wrapping_add(n << 8), k + 50);
                let flies = lerp(1.1, 1.9, q(1));
                let angle = aim + sweep * n as f32 / rounds as f32 + lerp(-0.03, 0.03, q(2));
                // The muzzle's flash, for a moment.
                if age < 0.07 {
                    effects.push(
                        Stage::Far,
                        Sprite {
                            at: *muzzle,
                            size: [60.0; 2],
                            colour: [1.0, 0.55, 0.2, 0.55 * (1.0 - age / 0.07) * strength],
                            angle: 0.0,
                            shape: Shape::Glow,
                            slot: *slot,
                            extra: [q(3), 1.0, 0.0, 0.0],
                        },
                    );
                }
                let direction = [angle.cos(), angle.sin()];
                let travelled = speed * age - 40.0 * age * age;
                let at = [
                    muzzle[0] + direction[0] * travelled,
                    muzzle[1] + direction[1] * travelled + 25.0 * age * age,
                ];
                if age < flies {
                    // Fading as it climbs into the cloud.
                    let fade =
                        (1.0 - smoothstep(0.55, 1.0, age / flies)) * smoothstep(0.0, 0.05, age);
                    let colour = if warm {
                        [1.0, 0.62, 0.25]
                    } else {
                        [1.0, 0.3, 0.16]
                    };
                    effects.push(
                        Stage::Far,
                        Sprite {
                            at,
                            size: [lerp(30.0, 52.0, q(4)), 2.8],
                            colour: [colour[0], colour[1], colour[2], 1.7 * fade * strength],
                            angle,
                            shape: Shape::Streak,
                            slot: *slot,
                            extra: [q(5), 0.0, 0.0, 0.0],
                        },
                    );
                } else if q(6) < 0.35 && age < flies + 0.45 {
                    // Some end in a burst.
                    let k = (age - flies) / 0.45;
                    effects.push(
                        Stage::Far,
                        Sprite {
                            at,
                            size: [lerp(14.0, 40.0, k.sqrt()); 2],
                            colour: [1.0, 0.7, 0.4, 1.1 * (1.0 - k) * (1.0 - k) * strength],
                            angle: 0.0,
                            shape: Shape::Glow,
                            slot: *slot,
                            extra: [q(7), 1.0, 0.0, 0.0],
                        },
                    );
                }
            }
        }
    }
    // Shells landing beyond the city: a wide glow on the horizon.
    let window = (t / 2.2).floor();
    for w in [window - 1.0, window] {
        let key = w as i64 as u32;
        let r = |k: u32| rand(47, key, k);
        if r(0) > 0.6 {
            continue;
        }
        let age = (t - (w * 2.2 + f64::from(r(1)) * 2.2)) as f32;
        let lasts = lerp(0.3, 0.7, r(2));
        if !(0.0..lasts).contains(&age) {
            continue;
        }
        let pulse = (1.0 - age / lasts) * (0.75 + 0.25 * (age * 40.0).sin());
        effects.push(
            Stage::Far,
            Sprite {
                at: [lerp(620.0, 1700.0, r(3)), lerp(690.0, 770.0, r(4))],
                size: [lerp(140.0, 260.0, r(5)), lerp(70.0, 120.0, r(6))],
                colour: [1.0, 0.42, 0.12, 0.45 * pulse * strength],
                angle: 0.0,
                shape: Shape::Glow,
                slot: SKY,
                extra: [r(7), 1.0, 0.0, 0.0],
            },
        );
    }
}

/// How long a window of the storm is: at most one stroke in each.
const STORM_WINDOW: f64 = 9.0;

/// Lightning: the stroke's light in the cloud for the sky to take, and now
/// and then the bolt itself, below the cloud and down behind the skyline.
fn lightning(t: f64, effects: &mut Effects, strength: f32) {
    let window = (t / STORM_WINDOW).floor();
    for w in [window - 1.0, window] {
        let key = w as i64 as u32;
        let r = |k: u32| rand(61, key, k);
        if r(0) > 0.62 {
            continue;
        }
        let age = (t - (w * STORM_WINDOW + f64::from(r(1)) * (STORM_WINDOW - 1.0))) as f32;
        if !(0.0..0.9).contains(&age) {
            continue;
        }
        // Two to four pulses, each dying away fast.
        let pulses = 2 + (r(2) * 3.0) as u32;
        let mut light = 0.0f32;
        for p in 0..pulses {
            let at = p as f32 * lerp(0.07, 0.16, rand(61, key, 10 + p));
            if age >= at {
                light =
                    light.max((-(age - at) * 16.0).exp() * lerp(0.6, 1.0, rand(61, key, 20 + p)));
            }
        }
        // Where the bolt can be seen: either side of the Mech.
        let cloud = if r(3) < 0.5 {
            [lerp(520.0, 760.0, r(7)), lerp(90.0, 300.0, r(4))]
        } else {
            [lerp(1480.0, 1640.0, r(7)), lerp(90.0, 300.0, r(4))]
        };
        let strength_now = light * strength;
        if strength_now > effects.strike.strength {
            effects.strike = Strike {
                at: cloud,
                strength: strength_now,
                reach: lerp(260.0, 420.0, r(5)),
            };
        }
        if r(6) < 0.6 && light > 0.05 {
            bolt(cloud, hash(61, key), strength_now, effects);
        }
    }
}

/// A jagged bolt from `from` down towards the skyline, with a branch or
/// two, as streaks.
fn bolt(from: [f32; 2], seed: u32, light: f32, effects: &mut Effects) {
    let r = |k: u32| rand(seed, k, 71);
    let to = [from[0] + lerp(-160.0, 160.0, r(0)), 760.0];
    let mut points = vec![from, to];
    let mut roughness = 90.0;
    for level in 0..5u32 {
        let mut finer = Vec::with_capacity(points.len() * 2);
        for (i, pair) in points.windows(2).enumerate() {
            finer.push(pair[0]);
            let k = level * 64 + i as u32;
            finer.push([
                (pair[0][0] + pair[1][0]) * 0.5 + lerp(-roughness, roughness, r(1 + k)),
                (pair[0][1] + pair[1][1]) * 0.5 + lerp(-roughness, roughness, r(400 + k)) * 0.25,
            ]);
        }
        finer.push(*points.last().expect("a bolt has ends"));
        points = finer;
        roughness *= 0.52;
    }
    segments(&points, 2.4, light, effects);
    for b in 0..(1 + (r(900) * 2.0) as u32) {
        let from = points[(4 + (r(901 + b) * 14.0) as usize).min(points.len() - 1)];
        let mut branch = vec![from];
        let lean = if r(905 + b) < 0.5 { -1.0 } else { 1.0 };
        for s in 0..8u32 {
            let last = *branch.last().expect("begun");
            branch.push([
                last[0] + lean * lerp(4.0, 22.0, r(910 + b * 16 + s)),
                last[1] + lerp(8.0, 26.0, r(950 + b * 16 + s)),
            ]);
        }
        segments(&branch, 1.3, light * 0.6, effects);
    }
}

fn segments(points: &[[f32; 2]], width: f32, light: f32, effects: &mut Effects) {
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        effects.push(
            Stage::Far,
            Sprite {
                at: [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
                size: [d[0].hypot(d[1]) + width * 2.0, width],
                colour: [0.95, 0.85, 1.0, 1.6 * light],
                angle: d[1].atan2(d[0]),
                shape: Shape::Streak,
                slot: SKY,
                extra: [0.0, 1.0, 0.0, 0.0],
            },
        );
    }
}

/// **Fire that stays put**: the hot spots on the planes, flickering, and the
/// light in the Mech's two guns, breathing.
fn glows(t: f64, effects: &mut Effects, strength: f32) {
    let tf = t as f32;
    let spots: [([f32; 2], f32, usize, Stage); 9] = [
        ([936.0, 832.0], 34.0, CLIFF, Stage::Cliff),
        ([988.0, 838.0], 26.0, CLIFF, Stage::Cliff),
        ([884.0, 796.0], 22.0, CLIFF, Stage::Cliff),
        ([1466.0, 800.0], 30.0, GROUND, Stage::Front),
        ([1462.0, 846.0], 26.0, GROUND, Stage::Front),
        ([1370.0, 842.0], 18.0, GROUND, Stage::Front),
        ([1034.0, 892.0], 18.0, GROUND, Stage::Front),
        ([1610.0, 796.0], 16.0, GROUND, Stage::Front),
        ([1512.0, 842.0], 26.0, RIGHT_REAR, Stage::Far),
    ];
    for (i, (at, size, slot, stage)) in spots.into_iter().enumerate() {
        let i = i as u32;
        let phase = rand(81, i, 0) * 50.0;
        let flicker = 0.62
            + 0.2 * (tf * 7.1 + phase).sin()
            + 0.12 * (tf * 13.7 + phase * 1.7).sin()
            + 0.06 * (tf * 23.0 + phase * 0.3).sin();
        effects.push(
            stage,
            Sprite {
                at,
                size: [size * 2.0; 2],
                colour: [1.0, 0.36, 0.1, 0.34 * flicker * strength],
                angle: 0.0,
                shape: Shape::Glow,
                slot,
                extra: [rand(81, i, 1), 1.0, 0.0, 0.0],
            },
        );
    }
    for (i, at) in [[757.0, 432.0], [1352.0, 383.0]].into_iter().enumerate() {
        let breath = 0.5 + 0.5 * (tf * 1.1 + i as f32 * 2.0).sin();
        effects.push(
            Stage::Mech,
            Sprite {
                at,
                size: [30.0; 2],
                colour: [1.0, 0.12, 0.06, (0.18 + 0.22 * breath) * strength],
                angle: 0.0,
                shape: Shape::Glow,
                slot: MECH,
                extra: [0.0, 1.0, 0.0, 0.0],
            },
        );
    }
}

/// **Everything that moves, at `t` seconds**, with the effects at
/// `strength` (0 to 1, as they arrive). `storm` false leaves out the
/// lightning, flashes and bolt alike, for reduced motion.
#[must_use]
pub fn effects(t: f64, strength: f32, storm: bool) -> Effects {
    let mut effects = Effects::default();
    if storm {
        lightning(t, &mut effects, strength);
    }
    gunfire(t, &mut effects, strength);
    glows(t, &mut effects, strength);
    embers(t, &mut effects, strength);
    tatters(t, &mut effects, strength);
    ash(t, &mut effects, strength);
    effects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planes() -> Planes {
        load().expect("the planes decode")
    }

    /// **At rest the planes are the owner's picture.** Composited back to
    /// front over the old sky layer at their anchors, the flag put back,
    /// they match `Menu_Background.png` to within a level or two on
    /// average: the anchors and the order are right, and the flag's cut
    /// loses nothing.
    #[test]
    fn at_rest_the_planes_are_the_picture() {
        let planes = planes();
        let sky = decode(include_bytes!(
            "../../../assets/Menu_Background_3D_2/06_Background.png"
        ))
        .expect("the sky layer");
        let reference = decode(STILL).expect("the still");
        let (sx, sy) = ((sky.width() - 1672) / 2, (sky.height() - 941) / 2);
        let mut total = 0.0f64;
        let mut samples = 0u32;
        for y in (0..941).step_by(3) {
            for x in (0..1672).step_by(3) {
                let s = sky.get_pixel(x + sx, y + sy);
                let mut colour = [f32::from(s[0]), f32::from(s[1]), f32::from(s[2])];
                for plane in planes.planes.iter().filter(|p| p.kind != Kind::Still) {
                    let px = x as f32 - plane.origin[0];
                    let py = y as f32 - plane.origin[1];
                    if px < 0.0 || py < 0.0 {
                        continue;
                    }
                    let (px, py) = (px as u32, py as u32);
                    if px >= plane.image.width() || py >= plane.image.height() {
                        continue;
                    }
                    let p = plane.image.get_pixel(px, py);
                    let a = f32::from(p[3]) / 255.0;
                    for c in 0..3 {
                        colour[c] = f32::from(p[c]) + colour[c] * (1.0 - a);
                    }
                }
                let r = reference.get_pixel(x, y);
                for c in 0..3 {
                    total += f64::from((colour[c] - f32::from(r[c])).abs());
                }
                samples += 3;
            }
        }
        let mean = total / f64::from(samples);
        assert!(
            mean < 2.0,
            "mean difference from the picture: {mean:.2} levels"
        );
    }

    /// **No plane shows a cut edge.** A plane whose content runs to an edge
    /// of its canvas must keep that edge outside the view at every
    /// deflection the drift and the pointer together can reach, the frame
    /// shown at its narrowest, 16:9, where the zoom's margin is all there is.
    /// The foreground's left edge and the Mech's top are the tight ones.
    #[test]
    fn no_plane_shows_a_cut_edge() {
        let planes = planes();
        let margin = [
            FRAME[0] * (1.0 - 1.0 / ZOOM) * 0.5,
            FRAME[1] * (1.0 - 1.0 / ZOOM) * 0.5,
        ];
        let seen = [
            margin[0],
            margin[1],
            FRAME[0] - margin[0],
            FRAME[1] - margin[1],
        ];
        for plane in planes.planes.iter().filter(|p| p.kind == Kind::Plain) {
            let image = &plane.image;
            let (w, h) = image.dimensions();
            let edge =
                |xs: Vec<(u32, u32)>| xs.into_iter().any(|(x, y)| image.get_pixel(x, y)[3] > 8);
            let cut = [
                edge((0..h).map(|y| (0, y)).collect()),
                edge((0..w).map(|x| (x, 0)).collect()),
                edge((0..h).map(|y| (w - 1, y)).collect()),
                edge((0..w).map(|x| (x, h - 1)).collect()),
            ];
            let travel = TRAVEL[plane.slot];
            let bounds = [
                plane.origin[0],
                plane.origin[1],
                plane.origin[0] + w as f32,
                plane.origin[1] + h as f32,
            ];
            // Left and top cut edges must stay left of and above the view
            // when the plane moves right and down its furthest, and so on.
            if cut[0] {
                assert!(
                    bounds[0] + travel[0] <= seen[0],
                    "slot {} shows its left edge",
                    plane.slot
                );
            }
            if cut[1] {
                assert!(
                    bounds[1] + travel[1] <= seen[1],
                    "slot {} shows its top edge",
                    plane.slot
                );
            }
            if cut[2] {
                assert!(
                    bounds[2] - travel[0] >= seen[2],
                    "slot {} shows its right edge",
                    plane.slot
                );
            }
            if cut[3] {
                assert!(
                    bounds[3] - travel[1] >= seen[3],
                    "slot {} shows its bottom edge",
                    plane.slot
                );
            }
        }
    }

    /// The flag is cut whole from its plane and nothing else is: it holds
    /// a cloth's worth of pixels, the pole stays behind, and the plane is
    /// short by exactly what the flag took.
    #[test]
    fn the_flag_is_cut_from_its_pole() {
        let mut rear = decode(PLANES[0].png).expect("the right city");
        let before = rear.pixels().filter(|p| p[3] > 8).count();
        let flag = cut_flag(&mut rear);
        let taken = flag.pixels().filter(|p| p[3] > 8).count();
        let after = rear.pixels().filter(|p| p[3] > 8).count();
        assert_eq!(before, after + taken);
        assert!(
            (4_000..14_000).contains(&taken),
            "the flag's pixels: {taken}"
        );
        let pole = (440..540)
            .filter(|&y| rear.get_pixel(pole_left(y as f32) as u32 + 2, y)[3] > 60)
            .count();
        assert!(pole > 80, "the pole stays in the plane: {pole} of 100 rows");
    }

    /// **The same second is the same frame**, and the effects are there in
    /// number: the self-test's picture depends on the first, and the scene
    /// on the second.
    #[test]
    fn the_effects_are_a_function_of_time() {
        for t in [0.0, 3.7, 20.0, 1234.5] {
            let (a, b) = (effects(t, 1.0, true), effects(t, 1.0, true));
            for stage in 0..STAGES {
                assert_eq!(a.stages[stage], b.stages[stage]);
            }
            assert_eq!(a.strike, b.strike);
            assert!(
                (150..900).contains(&a.count()),
                "sprites at {t}: {}",
                a.count()
            );
        }
    }

    /// Over a minute, the gunfire and the storm both happen, and neither
    /// is never off: bursts in most windows, a stroke in some.
    #[test]
    fn a_minute_has_gunfire_and_lightning() {
        let (mut tracers, mut strikes) = (0, 0);
        for step in 0..600 {
            let e = effects(f64::from(step) * 0.1, 1.0, true);
            tracers += e.stages[Stage::Far as usize]
                .iter()
                .filter(|s| s.shape == Shape::Streak)
                .count();
            strikes += usize::from(e.strike.strength > 0.3);
        }
        assert!(tracers > 200, "tracer sightings: {tracers}");
        assert!(
            (3..120).contains(&strikes),
            "frames lit by a stroke: {strikes}"
        );
    }

    /// **Reduced motion has no storm**: not a flash in the cloud nor a
    /// bolt in a minute of it, while the fires and the guns go on.
    #[test]
    fn reduced_motion_has_no_lightning() {
        for step in 0..600 {
            let e = effects(f64::from(step) * 0.1, 1.0, false);
            assert_eq!(e.strike.strength, 0.0);
            assert!(
                !e.stages[Stage::Far as usize]
                    .iter()
                    .any(|s| s.shape == Shape::Streak && s.extra[1] > 0.5),
                "a bolt at {step}"
            );
        }
    }

    /// The pointer eases in and the planes move against it, nearest most.
    #[test]
    fn the_planes_move_against_the_pointer() {
        let mut parallax = Parallax::default();
        for _ in 0..200 {
            parallax.follow(Some([1.0, 0.0]), 1.0 / 60.0);
        }
        assert!(parallax.cursor[0] > 0.99);
        let offsets = parallax.offsets(0.0);
        assert!(offsets[GROUND][0] < offsets[MECH][0] && offsets[MECH][0] < offsets[SKY][0]);
        assert!(offsets[SKY][0] < 0.0);
        assert_eq!(offsets[PINNED], [0.0, 0.0]);
    }
}
