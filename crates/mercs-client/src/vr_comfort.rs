//! VR presentation comfort. No simulation, input or replay state is changed.
use crate::views::View;
use mercs_render::{math::Vec3, raster::Framebuffer};
use std::cell::Cell;

pub const FADE_ENV: &str = "MERCS_VR_FADE";
pub const VIGNETTE_ENV: &str = "MERCS_VR_VIGNETTE";
/// Full black ten centimetres beyond the measured safe volume.
pub const FADE_METRES: f32 = 0.10;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
pub fn fade(excess_metres: f32) -> f32 {
    smooth(excess_metres / FADE_METRES)
}

#[derive(Default)]
pub struct Comfort {
    previous: Option<f32>,
    pub fade: f32,
    pub vignette: f32,
    layer: Option<(u8, u8, Framebuffer, u64)>,
}
impl Comfort {
    pub fn update(
        &mut self,
        forward: Vec3,
        excess: f32,
        seconds: f32,
        fade_on: bool,
        turning: bool,
    ) {
        self.fade = if fade_on { fade(excess) } else { 0.0 };
        let yaw = forward.x.atan2(-forward.z);
        let rate = self.previous.map_or(0.0, |previous| {
            let delta = (yaw - previous).sin().atan2((yaw - previous).cos());
            if seconds > 0.0 && seconds <= 0.25 {
                delta.abs() / seconds
            } else {
                0.0
            }
        });
        self.previous = Some(yaw);
        let target = if turning {
            smooth((rate.to_degrees() - 10.0) / 65.0)
        } else {
            0.0
        };
        // Fast but continuous entry, gentler release. Physical head rotation is absent.
        let tau = if target > self.vignette { 0.08 } else { 0.20 };
        self.vignette += (target - self.vignette) * (1.0 - (-seconds.clamp(0.0, 0.25) / tau).exp());
        if !turning {
            self.vignette = 0.0;
        }
    }
    pub fn draw(
        &mut self,
        hardware: &mut crate::hardware::Hardware,
        eyes: &[View],
    ) -> Result<(), String> {
        let f = (self.fade * 255.0).round() as u8;
        let v = (self.vignette * 255.0).round() as u8;
        if f == 0 && v == 0 {
            return Ok(());
        }
        // Small cached alpha surface, linearly filtered by V5's panel compositor.
        // Both eyes use exactly the same mask and fade strength.
        if self
            .layer
            .as_ref()
            .is_none_or(|old| old.0 != f || old.1 != v)
        {
            let mut layer = Framebuffer::new(128, 128);
            for y in 0..128 {
                for x in 0..128 {
                    let dx = (x as f32 + 0.5) / 64.0 - 1.0;
                    let dy = (y as f32 + 0.5) / 64.0 - 1.0;
                    let edge = smooth(((dx * dx + dy * dy).sqrt() - 0.50) / 0.45);
                    let a =
                        1.0 - (1.0 - f32::from(f) / 255.0) * (1.0 - edge * f32::from(v) / 255.0);
                    layer.colour[(y * 128 + x) as usize] = [0, 0, 0, (a * 255.0).round() as u8];
                }
            }
            self.layer = Some((f, v, layer, crate::ui::next_revision()));
        }
        let (_, _, layer, revision) = self.layer.as_ref().unwrap();
        for eye in eyes {
            let r = eye.rect;
            // Constant positive physical depth; screen-aligned comfort mask.
            let sx = 1.28 / r.width as f32;
            let sy = 1.28 / r.height as f32;
            hardware.vr_panel(
                layer,
                *revision,
                &[
                    sx,
                    0.0,
                    -(r.x as f32) * sx,
                    0.0,
                    sy,
                    -(r.y as f32) * sy,
                    0.0,
                    0.0,
                    0.01,
                ],
                r,
            )?;
        }
        Ok(())
    }
}

pub fn enabled(name: &str, default: bool) -> bool {
    match std::env::var(name).ok().as_deref() {
        None | Some("") => default,
        Some("on" | "1") => true,
        Some("off" | "0") => false,
        Some(value) => {
            eprintln!("vr: {name}={value} is not on/off; default stands");
            default
        }
    }
}

thread_local! { static CAMERA_FEED: Cell<bool> = const { Cell::new(false) }; }
pub fn camera_feed() -> bool {
    CAMERA_FEED.with(Cell::get)
}
pub struct FeedScope(bool);
impl FeedScope {
    pub fn new(active: bool) -> Self {
        Self(CAMERA_FEED.with(|v| v.replace(active)))
    }
}
impl Drop for FeedScope {
    fn drop(&mut self) {
        CAMERA_FEED.with(|v| v.set(self.0));
    }
}

/// Draw the existing selected camera into the full centre display feed.
/// Its page selection is never changed; FeedScope only affects this draw.
pub fn capture_camera(
    hardware: &mut crate::hardware::Hardware,
    client: &crate::Client,
    view: mercs_render::camera::ViewMode,
) -> bool {
    use mercs_render::{device::Device, overlay::Rect};
    let rect = client
        .cockpit_instruments
        .borrow()
        .as_ref()
        .and_then(|i| i.camera_feed_rect());
    static PHYSICAL: std::sync::Once = std::sync::Once::new();
    static VIRTUAL: std::sync::Once = std::sync::Once::new();
    if rect.is_some() {
        PHYSICAL.call_once(|| {
            println!("vr7: selected camera routed to physical centre display; head seated")
        });
    } else {
        VIRTUAL.call_once(|| {
            println!("vr7: selected camera routed to virtual centre panel at 1.5 m; head seated")
        });
    }
    let size = hardware.size();
    let [_, _, w, h] = rect.unwrap_or([0, 0, 1024.min(size.0), 576.min(size.1)]);
    if w == 0 || h == 0 || w > size.0 || h > size.1 {
        return false;
    }
    let rect = Rect::new(0, 0, w as i32, h as i32);
    let views = [View::desktop(
        (w, h),
        client.placement(view).forward(),
        client.fov_y(view),
    )];
    crate::compose_world_views(
        hardware,
        size,
        client,
        view,
        &views,
        &mut crate::Laps::new(None),
    );
    hardware.capture_feed(rect)
}

pub fn has_centre(client: &crate::Client) -> bool {
    client
        .cockpit_instruments
        .borrow()
        .as_ref()
        .and_then(|i| i.camera_feed_rect())
        .is_some()
}

pub fn draw_camera_panel(
    hardware: &mut crate::hardware::Hardware,
    client: &crate::Client,
    eyes: &[View],
) -> Result<(), String> {
    let size = hardware.size();
    let frame = client
        .head_frames(
            mercs_render::camera::ViewMode::Cockpit,
            &crate::vr_head::Settings::from_env(),
        )
        .world;
    let plane = crate::vr_hud::Plane::new(
        frame,
        (1024.min(size.0), 576.min(size.1)),
        crate::vr_hud::MENU_DISTANCE,
    );
    for eye in eyes {
        hardware.vr_camera_panel(&plane.inverse(eye), eye.rect)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundary_fade_is_smooth_monotone_and_recovers_without_history() {
        assert_eq!(fade(0.0), 0.0);
        assert_eq!(fade(-0.1), 0.0);
        assert!((fade(0.05) - 0.5).abs() < 1e-6);
        assert_eq!(fade(0.10), 1.0);
        let mut last = 0.0;
        for i in 0..101 {
            let now = fade(i as f32 / 1000.0);
            assert!(now >= last);
            last = now;
        }
        assert_eq!(fade(0.0), 0.0);
        assert!(fade(0.00001) < 0.000001);
    }
    #[test]
    fn turning_uses_cockpit_yaw_wraps_and_releases() {
        let mut c = Comfort::default();
        for i in 0..90 {
            let a = (179.0 + i as f32).to_radians();
            c.update(
                Vec3::new(a.sin(), 0.0, -a.cos()),
                0.05,
                1.0 / 90.0,
                true,
                true,
            );
        }
        assert!(c.vignette > 0.9);
        assert!((c.fade - 0.5).abs() < 1e-6);
        for _ in 0..180 {
            c.update(Vec3::new(-1.0, 0.0, 0.0), 0.0, 1.0 / 90.0, true, true);
        }
        assert!(c.vignette < 0.001);
        assert_eq!(c.fade, 0.0);
        c.update(Vec3::new(1.0, 0.0, 0.0), 1.0, 0.01, false, false);
        assert_eq!((c.fade, c.vignette), (0.0, 0.0));
    }
    #[test]
    fn camera_override_is_scoped_and_restores() {
        assert!(!camera_feed());
        {
            let _scope = FeedScope::new(true);
            assert!(camera_feed());
        }
        assert!(!camera_feed());
    }
}
