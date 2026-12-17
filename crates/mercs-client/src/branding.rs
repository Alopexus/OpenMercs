//! **The OpenMercs icon, wordmark and title background**, the project's own
//! artwork: the window's icon, and the title screen's heading and backdrop.
//!
//! Nothing here is recovered: the original's title is a movie and its window
//! is a 1996 program's. This is the project's presentation, owner-chosen
//! (2026-09-24).
//!
//! **The SVGs under `assets/` are the source; the PNGs beside them are what
//! ships.** The client decodes PNG with the `image` crate it already has, so
//! drawing the artwork adds no dependency to the authorised graph
//! (`architecture.rs`). A changed SVG needs its PNG made again, at the size
//! below, with `resvg` 0.45 (`cargo install resvg --version 0.45.1`):
//!
//! ```text
//! resvg -w 64   assets/OpenMercs_Icon.svg     assets/OpenMercs_Icon_64.png
//! resvg -w 1200 assets/OpenMercs_Wordmark.svg assets/OpenMercs_Wordmark_1200.png
//! ```
//!
//! **The title background** is `Menu_Background.png` as supplied
//! (2026-09-24). Where there is a device it is replaced by the live
//! backdrop the owner asked for next (2026-09-25; `crate::title_scene`),
//! which it fades into; a machine without one keeps this still.

const ICON: &[u8] = include_bytes!("../../../assets/OpenMercs_Icon_64.png");
const WORDMARK: &[u8] = include_bytes!("../../../assets/OpenMercs_Wordmark_1200.png");
const BACKGROUND: &[u8] = crate::title_scene::STILL;

/// A PNG's pixels as straight RGBA, with its size.
fn decode(png: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Some((image.into_raw(), width, height))
}

/// The window's icon, or `None` if it could not be made, in which case the
/// window opens with the platform's default as it always has. The platform
/// scales it for the title bar and the task bar.
pub fn window_icon() -> Option<winit::window::Icon> {
    let (rgba, width, height) = decode(ICON)?;
    winit::window::Icon::from_rgba(rgba, width, height).ok()
}

/// **The name a Linux desktop knows a window by**: Wayland's application id
/// and X11's class, `openmercs`, the name of the menu entry the Linux setup
/// writes (`openmercs.desktop`). With it the dock and the task switcher show
/// the game's icon and name; without it Wayland shows a blank, since a
/// window's own icon is X11's alone. Every other system takes the attributes
/// as they are.
#[must_use]
pub fn named(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::WindowAttributesExtWayland;
        attributes.with_name("openmercs", "openmercs")
    }
    #[cfg(not(target_os = "linux"))]
    {
        attributes
    }
}

/// A PNG as an egui texture, made on first use and kept in the context's
/// memory under `name`, with its pixel size.
fn texture(
    context: &egui::Context,
    name: &str,
    png: &[u8],
) -> Option<(egui::TextureHandle, egui::Vec2)> {
    let id = egui::Id::new(name);
    if let Some(kept) = context.data(|d| d.get_temp::<(egui::TextureHandle, egui::Vec2)>(id)) {
        return Some(kept);
    }
    let (rgba, width, height) = decode(png)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
    let texture = context.load_texture(name, image, egui::TextureOptions::LINEAR);
    let kept = (texture, egui::vec2(width as f32, height as f32));
    context.data_mut(|d| d.insert_temp(id, kept.clone()));
    Some(kept)
}

/// The wordmark, with its pixel size. Rendered at twice the widest the title
/// screen draws it, so a high-density display gets real pixels.
pub fn wordmark(context: &egui::Context) -> Option<(egui::TextureHandle, egui::Vec2)> {
    texture(context, "openmercs-wordmark", WORDMARK)
}

/// The wordmark's **lettering**, without the canvas's clear margin: the
/// texture, the part of it that holds ink (as texture coordinates), and that
/// part's pixel size. The title sets the lettering flush with its menu's left
/// edge, which the SVG's own margin would push a few dozen pixels in. Measured
/// from the alpha channel on first use, so a remade PNG stays aligned.
pub fn wordmark_lettering(
    context: &egui::Context,
) -> Option<(egui::TextureHandle, egui::Rect, egui::Vec2)> {
    let (texture, size) = wordmark(context)?;
    let id = egui::Id::new("openmercs-wordmark-ink");
    let ink = match context.data(|d| d.get_temp::<egui::Rect>(id)) {
        Some(ink) => ink,
        None => {
            let ink =
                ink_bounds(WORDMARK).unwrap_or(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
            context.data_mut(|d| d.insert_temp(id, ink));
            ink
        }
    };
    let uv = egui::Rect::from_min_max(
        egui::pos2(ink.min.x / size.x, ink.min.y / size.y),
        egui::pos2(ink.max.x / size.x, ink.max.y / size.y),
    );
    Some((texture, uv, ink.size()))
}

/// The smallest pixel rectangle holding every pixel with any coverage, or
/// `None` for an empty canvas.
fn ink_bounds(png: &[u8]) -> Option<egui::Rect> {
    let (rgba, width, _) = decode(png)?;
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for (index, pixel) in rgba.chunks_exact(4).enumerate() {
        if pixel[3] == 0 {
            continue;
        }
        let (x, y) = (index as u32 % width, index as u32 / width);
        bounds = Some(match bounds {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    let (x0, y0, x1, y1) = bounds?;
    Some(egui::Rect::from_min_max(
        egui::pos2(x0 as f32, y0 as f32),
        egui::pos2(x1 as f32 + 1.0, y1 as f32 + 1.0),
    ))
}

/// Paint the title background over `rect`, **covering** it: scaled to the
/// larger of the two fits and centred, so the frame is always full and the
/// image's edges are cropped rather than bars shown. Then enlarged by the
/// live backdrop's [`crate::title_scene::ZOOM`], so the still and the scene
/// frame the picture alike and one gives way to the other without a jump.
pub fn paint_title_background(context: &egui::Context, painter: &egui::Painter, rect: egui::Rect) {
    let Some((texture, size)) = texture(context, "openmercs-title-background", BACKGROUND) else {
        return;
    };
    let scale = (rect.width() / size.x).max(rect.height() / size.y) * crate::title_scene::ZOOM;
    let shown = egui::vec2(
        rect.width() / (size.x * scale),
        rect.height() / (size.y * scale),
    );
    let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), shown);
    painter.image(texture.id(), rect, uv, egui::Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both PNGs decode at the sizes the header gives, and hold artwork
    /// rather than an empty canvas.
    #[test]
    fn the_icon_and_the_wordmark_decode() {
        let (icon, width, height) = decode(ICON).expect("the icon decodes");
        assert_eq!((width, height), (64, 64));
        let opaque = icon.chunks_exact(4).filter(|p| p[3] == 255).count();
        assert!(
            opaque > 64 * 64 / 2,
            "the icon's plate covers most of it: {opaque}"
        );
        assert!(window_icon().is_some(), "and makes a window icon");

        let (_, width, height) = decode(BACKGROUND).expect("the title background decodes");
        assert_eq!((width, height), (1672, 941));

        let (mark, width, height) = decode(WORDMARK).expect("the wordmark decodes");
        assert_eq!(width, 1200);
        assert_eq!(
            height,
            (632.0f32 * 1200.0 / 1897.0).round() as u32,
            "the SVG's aspect"
        );
        let inked = mark.chunks_exact(4).filter(|p| p[3] > 0).count();
        let total = mark.len() / 4;
        assert!(
            inked > total / 50 && inked < total / 2,
            "lettering on a clear ground: {inked} of {total} pixels inked"
        );
    }

    /// The lettering sits well inside the wordmark's canvas, which is why
    /// the title crops to it: measured, it is the canvas less a clear margin
    /// on every side.
    #[test]
    fn the_wordmark_lettering_is_measured_inside_its_margin() {
        let ink = ink_bounds(WORDMARK).expect("the wordmark has lettering");
        assert_eq!(
            (ink.min.x, ink.min.y, ink.max.x, ink.max.y),
            (48.0, 140.0, 1155.0, 231.0),
            "the 1200 px render of the SVG"
        );
    }
}
