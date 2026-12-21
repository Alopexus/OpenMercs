//! **The searchlight** (ADR 0314): a light on the player's own Mech that
//! shines where its torso points, standard in Enhanced, never in Classic.
//! A presentation switch: it lives with the rendered mission, outside the
//! session, so it cannot change saves, playback, a net game or other
//! seats. `MERCS_SEARCHLIGHT=off` takes it away (and its term out of the
//! shaders, `hardware::shadow_map::searchlight_compiled`); `lit` starts it
//! on, for stills and timing. Its key is a flight command (`Shift+L` by
//! default, the Controls page's *Searchlight*), the pad's and the touch
//! overlay's OPTICS hold send the same.
use crate::{Client, ViewMode, ViewSubject, camera, wide_eye};
use mercs_render::halo::{Halo, Shape};
use mercs_render::math::Vec3;
use mercs_render::shadow::{BlastShadow, MAX_CASCADES, ShadowSettings};
use std::cell::{Cell, RefCell};

/// **How far past the hull's face the lamp stands**, world units: enough
/// that its lens is not cut by the face it sits on.
pub const LAMP_PROUD: f32 = 6.0;

/// **The furthest ahead of the eye the hull's face is looked for**, world
/// units; with none that near, the lamp stands at the eye.
pub const LAMP_SEARCH: f32 = 600.0;

/// The lamp's lens and its glow: reach (world units), sRGB colour, alpha at
/// the middle and least pixels either side, as the street lamps' lenses.
pub const LAMP_LENS: (f32, [u8; 3], f32, f32) = (14.0, [255, 247, 226], 0.95, 1.5);
pub const LAMP_GLOW: (f32, [u8; 3], f32, f32) = (70.0, [255, 228, 182], 0.35, 3.0);

pub struct Switch {
    /// Whether this flight has it at all: Enhanced, not switched off.
    on: bool,
    lit: bool,
    /// Whether the device draws the shadow map it rides on; until a frame
    /// says otherwise, yes.
    shadowed: Cell<bool>,
    /// The beam this frame, while it shines ([`Switch::cube`]).
    beam: Cell<Option<Beam>>,
    /// The hull's face ahead of the eye, for the chassis drawn: its name,
    /// whether remade, and how far ahead.
    ahead: RefCell<Option<(String, bool, f32)>>,
}

/// **Where the beam leaves the Mech**: the cockpit's eye, the torso's way,
/// and how far ahead of the eye along it the hull's face stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    pub origin: [f64; 3],
    pub forward: [f32; 3],
    pub ahead: f32,
}

impl Switch {
    pub fn from_env(classic: bool) -> Self {
        Self::new(
            classic,
            std::env::var(crate::hardware::shadow_map::SEARCHLIGHT_LEVER)
                .as_deref()
                .ok(),
        )
    }

    /// Enhanced's unless the word is `off`; `lit` starts it on.
    pub(crate) fn new(classic: bool, choice: Option<&str>) -> Self {
        let word = choice.map(str::trim);
        let on = !classic && !word.is_some_and(|w| w.eq_ignore_ascii_case("off"));
        Self {
            on,
            lit: on && word.is_some_and(|w| w.eq_ignore_ascii_case("lit")),
            shadowed: Cell::new(true),
            beam: Cell::new(None),
            ahead: RefCell::new(None),
        }
    }

    /// Switched on or off; nothing where it is unavailable.
    pub fn toggle(&mut self) {
        self.lit = self.available() && !self.lit;
    }

    /// Whether this flight has the switch: Enhanced, not switched off, and
    /// a device that draws the shadow map the beam rides on.
    pub fn available(&self) -> bool {
        self.on && self.shadowed.get()
    }

    /// Whether it is switched on; it shines only while the Mech runs.
    pub fn lit(&self) -> bool {
        self.lit
    }

    fn active(&self, running: bool, watching: bool) -> bool {
        self.lit && running && !watching
    }

    /// The beam while it shines, else none; kept for the lamp's picture.
    fn aim(&self, running: bool, watching: bool, beam: Beam) -> Option<Beam> {
        let shining = self.active(running, watching).then_some(beam);
        self.beam.set(shining);
        shining
    }

    /// **The beam's cube for this frame's shadows**, while it shines; the
    /// device's map (`settings`) or none says whether it can.
    pub fn cube(&self, client: &Client, settings: Option<ShadowSettings>) -> Option<BlastShadow> {
        self.shadowed.set(settings.is_some());
        let Some(settings) = settings.filter(|_| self.on && self.lit) else {
            self.beam.set(None);
            return None;
        };
        let mech = &client.runtime.pilots[0].mech;
        let watching = client.tracked_other().is_some()
            || client.net.as_ref().is_some_and(|net| net.watching());
        let running = !mech.destroyed && !mech.powered_down && !mech.heat.shut_down;
        let (origin, forward) = lens(client.view_subject());
        let beam = Beam {
            origin,
            forward,
            ahead: self.ahead(client),
        };
        self.aim(running, watching, beam)
            .map(|beam| cone(beam, settings))
    }

    /// **The lamp's picture** this frame: its lens and its glow, where the
    /// beam leaves the hull; none from the seat.
    #[must_use]
    pub fn lamp(&self, seat: bool) -> (Vec<Halo>, Vec<Halo>) {
        match self.beam.get() {
            Some(beam) if !seat => {
                let at = lamp_at(beam);
                (vec![halo(at, LAMP_LENS)], vec![halo(at, LAMP_GLOW)])
            }
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// **How far ahead of the eye the hull's face stands** for the player's
    /// chassis as drawn (remade or the archive's), found once a chassis.
    fn ahead(&self, client: &Client) -> f32 {
        let remade = client
            .device_holds
            .get()
            .is_some_and(|(resident, _)| client.player_drawn_remade(resident));
        let name = &client.player_chassis;
        if let Some((held, was_remade, ahead)) = self.ahead.borrow().as_ref()
            && held == name
            && *was_remade == remade
        {
            return *ahead;
        }
        let Some(model) = client.models.get(name) else {
            return 0.0;
        };
        let Some(eye) = model.eye_origin else {
            return 0.0;
        };
        let forward = [0.0, 0.0, 1.0];
        let found = if remade {
            client
                .remade
                .as_ref()
                .and_then(|mission| mission.rest_triangles(name))
                .and_then(|triangles| exit_along(triangles, eye, forward, LAMP_SEARCH))
        } else {
            exit_along(
                model
                    .triangles
                    .iter()
                    .map(|[a, b, c]| [[a.x, a.y, a.z], [b.x, b.y, b.z], [c.x, c.y, c.z]]),
                eye,
                forward,
                LAMP_SEARCH,
            )
        };
        let ahead = found.unwrap_or(0.0);
        println!(
            "searchlight: {name}'s lamp {:.2} m ahead of its eye, on its {} hull{}",
            ahead / 100.0,
            if remade { "remade" } else { "archive" },
            if found.is_none() {
                " (no face ahead: at the eye)"
            } else {
                ""
            }
        );
        *self.ahead.borrow_mut() = Some((name.clone(), remade, ahead));
        ahead
    }
}

/// Where the lamp stands: the hull's face ahead of the eye along the beam,
/// [`LAMP_PROUD`] past it.
fn lamp_at(beam: Beam) -> Vec3 {
    let k = f64::from(beam.ahead + LAMP_PROUD);
    #[allow(clippy::cast_possible_truncation)]
    let at = |i: usize| (beam.origin[i] + f64::from(beam.forward[i]) * k) as f32;
    Vec3::new(at(0), at(1), at(2))
}

fn halo(at: Vec3, (reach, colour, alpha, least_pixels): (f32, [u8; 3], f32, f32)) -> Halo {
    Halo {
        shape: Shape::Point { at },
        reach,
        colour,
        alpha,
        least_pixels,
    }
}

/// **How far ahead of `eye` along `forward` a ray leaves the hull**: the
/// nearest of `triangles` it meets past a centimetre and within `most`.
#[must_use]
pub fn exit_along(
    triangles: impl IntoIterator<Item = [[f32; 3]; 3]>,
    eye: [f32; 3],
    forward: [f32; 3],
    most: f32,
) -> Option<f32> {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    triangles
        .into_iter()
        .filter_map(|[a, b, c]| {
            // Moller and Trumbore's, either side of the face.
            let (e1, e2) = (sub(b, a), sub(c, a));
            let p = cross(forward, e2);
            let det = dot(e1, p);
            if det.abs() < 1e-9 {
                return None;
            }
            let s = sub(eye, a);
            let u = dot(s, p) / det;
            let q = cross(s, e1);
            let v = dot(forward, q) / det;
            let t = dot(e2, q) / det;
            ((0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && t > 1.0 && t <= most)
                .then_some(t)
        })
        .reduce(f32::min)
}

fn lens(mut subject: ViewSubject) -> ([f64; 3], [f32; 3]) {
    subject.glance_degrees = 0.0;
    subject.look_pitch_degrees = 0.0;
    subject.view_pitch_share = 1.0;
    let pose = camera::place(subject, ViewMode::Cockpit, 0.0, 0.0);
    let d = pose.forward();
    (wide_eye(pose.eye), [d.x, d.y, d.z])
}

fn cone(beam: Beam, settings: ShadowSettings) -> BlastShadow {
    let layer = u32::try_from(settings.cascades.clamp(1, MAX_CASCADES)).unwrap_or(1);
    BlastShadow::searchlight(beam.origin, beam.forward, layer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **It shines only while switched on, for a live local pilot** not
    /// watching another Mech; never under `off` or in Classic; and where the
    /// device draws no shadow map it is unavailable and a press does
    /// nothing.
    #[test]
    fn searchlight_shines_only_for_a_live_local_pilot() {
        for (classic, word) in [(false, Some("off")), (true, None), (true, Some("lit"))] {
            let mut switch = Switch::new(classic, word);
            switch.toggle();
            assert!(!switch.active(true, false), "{classic} {word:?}");
        }
        let mut switch = Switch::new(false, Some("typo"));
        assert!(!switch.active(true, false));
        switch.toggle();
        assert!(switch.active(true, false));
        assert!(!switch.active(true, true));
        assert!(!switch.active(false, false));
        switch.toggle();
        assert!(!switch.active(true, false));
        assert!(Switch::new(false, Some("lit")).active(true, false));
        let mut switch = Switch::new(false, None);
        switch.shadowed.set(false);
        assert!(!switch.available(), "no shadow map");
        switch.toggle();
        assert!(!switch.lit());
        switch.shadowed.set(true);
        switch.toggle();
        assert!(switch.lit());
    }

    /// **Standard in Enhanced**: with no variable set an Enhanced flight has
    /// the switch, dark until switched; `off` takes it away, and Classic
    /// never has it, whatever the variable says.
    #[test]
    fn searchlight_is_enhanceds_with_no_variable_and_never_classics() {
        let mut switch = Switch::new(false, None);
        assert!(switch.available(), "Enhanced, no variable: the switch");
        assert!(!switch.lit(), "dark until switched");
        switch.toggle();
        assert!(switch.lit() && switch.active(true, false));
        switch.toggle();
        assert!(!switch.lit());
        for (classic, word) in [
            (false, Some("off")),
            (true, None),
            (true, Some("on")),
            (true, Some("lit")),
        ] {
            let mut switch = Switch::new(classic, word);
            switch.toggle();
            assert!(!switch.available() && !switch.lit(), "{classic} {word:?}");
        }
        assert!(
            Switch::new(false, Some("lit")).lit(),
            "lit: on from the start"
        );
    }

    /// **The lamp shows from outside while the beam shines**: a lens and a
    /// glow where the beam leaves the hull, a little proud of it; none from
    /// the seat, none while the Mech is shut down or someone else is
    /// watched, none once switched off.
    #[test]
    fn searchlight_lamp_shows_from_outside_while_lit_and_not_from_the_seat_or_shut_down() {
        let beam = Beam {
            origin: [100_000.0, 900.0, -2_000.0],
            forward: [0.0, 0.0, 1.0],
            ahead: 120.0,
        };
        let mut switch = Switch::new(false, Some("lit"));
        assert!(switch.aim(true, false, beam).is_some());
        let (lenses, glows) = switch.lamp(false);
        assert_eq!((lenses.len(), glows.len()), (1, 1), "lit, from outside");
        let mercs_render::halo::Shape::Point { at } = lenses[0].shape else {
            panic!("a point")
        };
        assert!((at.x - 100_000.0).abs() < 1.0 && (at.y - 900.0).abs() < 1.0);
        assert!(
            at.z > -2_000.0 + 120.0 && at.z < -2_000.0 + 120.0 + 20.0,
            "just proud of the hull's face: {at:?}"
        );
        assert!(glows[0].reach > lenses[0].reach);
        assert_eq!(switch.lamp(true), (Vec::new(), Vec::new()), "the seat");
        assert!(switch.aim(false, false, beam).is_none());
        assert_eq!(switch.lamp(false), (Vec::new(), Vec::new()), "shut down");
        assert!(switch.aim(true, true, beam).is_none());
        assert_eq!(switch.lamp(false), (Vec::new(), Vec::new()), "watching");
        switch.toggle();
        assert!(switch.aim(true, false, beam).is_none());
        assert_eq!(switch.lamp(false), (Vec::new(), Vec::new()), "off");
    }

    /// **Where the beam leaves the hull**: the nearest face ahead of the eye
    /// along the beam, not one behind it or past the reach; none with no
    /// hull ahead.
    #[test]
    fn searchlight_lamp_sits_on_the_nearest_face_ahead_of_the_eye() {
        // A box 100 units a side about the origin, its front at z = 50, and
        // a plate further ahead at z = 300.
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
        let mut hull = Vec::new();
        for z in [-50.0f32, 50.0, 300.0] {
            hull.extend(quad(
                [-50.0, -50.0, z],
                [50.0, -50.0, z],
                [50.0, 50.0, z],
                [-50.0, 50.0, z],
            ));
        }
        let ahead = exit_along(hull.clone(), [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 600.0);
        assert!(ahead.is_some_and(|t| (t - 50.0).abs() < 1e-3), "{ahead:?}");
        let behind = exit_along(hull.clone(), [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], 600.0);
        assert!(
            behind.is_some_and(|t| (t - 50.0).abs() < 1e-3),
            "{behind:?}"
        );
        let past = exit_along(hull.clone(), [0.0, 0.0, 60.0], [0.0, 0.0, 1.0], 200.0);
        assert_eq!(past, None, "the plate is past the reach");
        let aside = exit_along(hull, [500.0, 0.0, 0.0], [0.0, 0.0, 1.0], 600.0);
        assert_eq!(aside, None);
    }

    #[test]
    fn torso_ignores_glance_and_includes_near_wall_in_shadow_face() {
        let subject = ViewSubject {
            position: Vec3::new(0.0, 0.0, 0.0),
            eye_offset: Vec3::new(0.0, 900.0, 0.0),
            torso_heading_degrees: 90.0,
            torso_pitch_degrees: 0.0,
            body_pitch_degrees: 0.0,
            heading_degrees: 0.0,
            chase_heading_degrees: 45.0,
            view_pitch_share: 0.5,
            glance_degrees: -90.0,
            look_pitch_degrees: 30.0,
        };
        let (origin, forward) = lens(subject);
        let light = cone(
            Beam {
                origin,
                forward,
                ahead: 0.0,
            },
            ShadowSettings::default(),
        );
        assert!(light.is_searchlight());
        assert_eq!(light.centre, [0.0, 900.0, 0.0]);
        assert!((light.colour[0] + 3.0).abs() < 1e-5);
        assert!(light.face_reaches(0, [50.0, 900.0, 0.0], 1.0));
        assert!(!light.face_reaches(0, [7000.0, 900.0, 0.0], 1.0));
        let blast = BlastShadow {
            colour: [1.0; 3],
            ..light
        };
        assert!(!blast.face_reaches(0, [50.0, 900.0, 0.0], 1.0));
    }
}
