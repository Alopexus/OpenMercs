//! **The fog band at the horizon** (N17 of
//! `docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md`; ADR 0047; `MERCS_HORIZON_FOG`
//! and the Graphics tab's row, on by default): under Enhanced, the original's
//! dome and the remade sky meet the world's fog the way the modern sky does.
//!
//! **Why.** Enhanced fogs the world to 1.25 km (N11), so everything beyond
//! is the fog's colour; the original's dome is drawn unfogged, as flown, so
//! that far geometry stood as flat fog-coloured shapes against a clear sky
//! (N11's horizon step, 43 on the original sky against the modern sky's 15).
//! The owner: "having it as a toggle option, but a recommended addition for
//! the original sky (as it's technically just a clean improvement to have
//! anyway)".
//!
//! **What it draws.** After the backdrop, one pass over what the frame holds
//! at or beyond the world's fog distance (`hardware::sky::band`): the world's
//! fog colour mixed in by `F(min(k / sin e, 1))`, the modern sky's own law
//! (its `HAZE_DEGREES`, `k = 0.5 sin 3°`, and the world's ramp `F`), so the
//! three skies meet the fogged ground alike. The remade sky's own fixed 5°
//! band gives way to it while it is on. A world face that far is the fog's
//! colour already; only the sky changes.
//!
//! **Classic is unchanged**: the device declines the band under Classic's
//! look, whatever the filter (K6; `hardware::image_look::classic_images`),
//! and under the nearest fetch. A view that draws no backdrop (a
//! pane, the plan) draws no band, and the modern sky, which draws its own,
//! takes none.
use super::modern::HAZE_DEGREES;
use mercs_render::device::{HorizonBand, SkyAssets, SkyFrame};
use mercs_render::math::Mat4;
use mercs_render::raster::{Face, Fog};
use mercs_render::submit::Stage;

/// The lever.
pub const LEVER: &str = crate::graphics_settings::HORIZON_FOG_LEVER;

/// **Whether the band is asked for**: `MERCS_HORIZON_FOG=off` (or `0`)
/// declines it and any other word asks for it, where the lever is set; else
/// the Graphics tab's row, on by default.
#[must_use]
pub fn on() -> bool {
    crate::graphics_settings::horizon_fog()
}

/// **Whether a view draws a backdrop at all**, read before the sky is drawn:
/// the views that gather none (a pane, the plan) take no band.
#[must_use]
pub fn view_has_sky(
    backdrop: &[Face],
    resident: &[mercs_render::device::ResidentWorldDraw],
) -> bool {
    !(backdrop.is_empty() && resident.is_empty())
}

/// **The stage's depth of a point `distance` straight ahead**, through
/// `about_eye` (the projection times the view's rotation, no translation):
/// the point on the view's axis whose `w` is the distance, divided, and
/// taken to `0..1` as the stage takes it (`0.5 z / w + 0.5`).
#[must_use]
pub fn depth_at(about_eye: Mat4, distance: f32) -> Option<f32> {
    let m = about_eye.0;
    let w_row = [m[12], m[13], m[14]];
    let length = w_row[0] * w_row[0] + w_row[1] * w_row[1] + w_row[2] * w_row[2];
    if length <= 0.0 || !distance.is_finite() || distance <= 0.0 {
        return None;
    }
    let p = w_row.map(|c| c * distance / length);
    let w = w_row[0] * p[0] + w_row[1] * p[1] + w_row[2] * p[2] + m[15];
    let z = m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11];
    (w > 0.0).then(|| (0.5 * z / w + 0.5).clamp(0.0, 1.0))
}

/// **The band for one view**: `None` where it is not drawn (the lever or
/// row off, the modern sky's own, a clear world, no backdrop, the image
/// enhancement view).
#[must_use]
pub fn band_for(
    on: bool,
    modern: bool,
    sky_view: bool,
    enhancing: bool,
    about_eye: Mat4,
    fog: Option<Fog>,
) -> Option<HorizonBand> {
    if !on || modern || !sky_view || enhancing {
        return None;
    }
    let fog = fog.filter(|f| f.distance > 0.0)?;
    Some(HorizonBand {
        colour: fog.colour.map(|c| f32::from(c) / 255.0),
        share: 0.5 * HAZE_DEGREES.to_radians().sin(),
        curve: fog.curve,
        depth: depth_at(about_eye, fog.distance)?,
    })
}

/// **Draw one view's band**, after the backdrop; whether the device drew it
/// (Classic's fetch declines it).
pub fn drawn(
    stage: &mut Stage<'_>,
    client: &crate::Client,
    about_eye: Mat4,
    fog: Option<Fog>,
    sky_view: bool,
    enhancing: bool,
) -> bool {
    let modern = client
        .remade_sky
        .as_ref()
        .is_some_and(super::RemadeSky::is_modern);
    let Some(band) = band_for(on(), modern, sky_view, enhancing, about_eye, fog) else {
        return false;
    };
    static NO_ASSETS: std::sync::OnceLock<SkyAssets> = std::sync::OnceLock::new();
    let assets = NO_ASSETS.get_or_init(SkyAssets::default);
    let frame = SkyFrame {
        assets,
        view_projection: about_eye,
        fill: [0.0; 3],
        zenith: 1.0,
        ring: None,
        clouds: None,
        panels: &[],
        sun: None,
        fog: None,
        stars: 0.0,
        modern: None,
        band: Some(band),
        space: None,
        bodies: None,
    };
    let drawn = stage.device.draw_sky(&frame);
    if drawn {
        said(&band, fog);
    }
    drawn
}

/// Say the band in the log, once a process.
fn said(band: &HorizonBand, fog: Option<Fog>) {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    println!(
        "sky: horizon fog band (N17, {LEVER}; off draws the sky as before): fog {:?} to {:.0} \
         units, its layer {:.4} of that ({HAZE_DEGREES} degrees half), ramp {}, from depth {:.6}",
        band.colour.map(|c| (c * 255.0).round() as u8),
        fog.map_or(0.0, |f| f.distance),
        band.share,
        band.curve.name(),
        band.depth,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::math::Vec3;
    use mercs_render::raster::FogCurve;

    /// **The band starts at the fog's distance**: the depth it is drawn at
    /// is the depth a point that far ahead projects to, whichever way the
    /// view turns.
    #[test]
    fn the_band_starts_at_the_fogs_distance() {
        let lens = Mat4::perspective(1.0, 1.6, 100.0, 125_000.0);
        for forward in [
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.6, 0.1, 0.8),
            Vec3::new(-0.3, -0.2, 0.9),
        ] {
            let about_eye = lens.multiply(Mat4::look_along(
                Vec3::new(0.0, 0.0, 0.0),
                forward,
                Vec3::new(0.0, 1.0, 0.0),
            ));
            let at = forward.normalised();
            for distance in [5_000.0f32, 75_000.0, 125_000.0] {
                let clip = about_eye.transform_point(Vec3::new(
                    at.x * distance,
                    at.y * distance,
                    at.z * distance,
                ));
                let want = 0.5 * clip[2] / clip[3] + 0.5;
                let got = depth_at(about_eye, distance).unwrap();
                assert!(
                    (got - want).abs() < 1e-5,
                    "{forward:?} {distance}: {got} {want}"
                );
            }
        }
        assert_eq!(depth_at(lens, 0.0), None);
    }

    /// **Drawn only where asked and fogged**: off, the modern sky's own, a
    /// clear world, a view with no sky and the enhancement view all take
    /// none; the share is the modern sky's.
    #[test]
    fn the_band_is_drawn_only_where_asked() {
        let lens = Mat4::perspective(1.0, 1.6, 100.0, 125_000.0);
        let fog = Some(Fog {
            colour: [200, 180, 160],
            distance: 125_000.0,
            scale: 1.0,
            curve: FogCurve::Smooth,
            layer: None,
        });
        let band = band_for(true, false, true, false, lens, fog).expect("a band");
        assert!((band.share - 0.5 * 3f32.to_radians().sin()).abs() < 1e-7);
        assert_eq!(band.curve, FogCurve::Smooth);
        assert_eq!(band_for(false, false, true, false, lens, fog), None);
        assert_eq!(band_for(true, true, true, false, lens, fog), None);
        assert_eq!(band_for(true, false, false, false, lens, fog), None);
        assert_eq!(band_for(true, false, true, true, lens, fog), None);
        assert_eq!(band_for(true, false, true, false, lens, None), None);
    }
}
