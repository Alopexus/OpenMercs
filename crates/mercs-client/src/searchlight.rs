//! Local Enhanced preview. This switch lives with the rendered mission,
//! outside the session, so it cannot change saves, playback or other seats.
use crate::{Client, KeyCode, ViewMode, ViewSubject, camera, wide_eye};
use mercs_render::shadow::{BlastShadow, MAX_CASCADES, ShadowSettings};

pub struct Switch {
    key: Option<KeyCode>,
    lit: bool,
}

impl Switch {
    pub fn from_env(classic: bool) -> Self {
        Self::new(classic, std::env::var("MERCS_SEARCHLIGHT").as_deref().ok())
    }

    // Deliberately limited to otherwise unused physical keys. "lit" also
    // permits deterministic stills and timing without input injection.
    fn new(classic: bool, choice: Option<&str>) -> Self {
        let (key, lit) = match (classic, choice.map(str::trim)) {
            (false, Some("on" | "slash")) => (Some(KeyCode::Slash), false),
            (false, Some("comma")) => (Some(KeyCode::Comma), false),
            (false, Some("period")) => (Some(KeyCode::Period), false),
            (false, Some("lit")) => (Some(KeyCode::Slash), true),
            _ => (None, false),
        };
        Self { key, lit }
    }

    pub fn bound(&self, code: KeyCode) -> bool {
        self.key == Some(code)
    }

    pub fn toggle(&mut self) {
        self.lit = self.key.is_some() && !self.lit;
    }

    /// Whether this flight has the switch at all (a key is bound).
    pub fn available(&self) -> bool {
        self.key.is_some()
    }

    /// Whether it is switched on; it shines only while the Mech runs.
    pub fn lit(&self) -> bool {
        self.lit
    }

    fn active(&self, running: bool, watching: bool) -> bool {
        self.lit && running && !watching
    }

    pub fn cube(&self, client: &Client, settings: Option<ShadowSettings>) -> Option<BlastShadow> {
        let settings = settings?;
        if !self.lit {
            return None;
        }
        let mech = &client.runtime.pilots[0].mech;
        let watching = client.tracked_other().is_some()
            || client.net.as_ref().is_some_and(|net| net.watching());
        let running = !mech.destroyed && !mech.powered_down && !mech.heat.shut_down;
        self.active(running, watching)
            .then(|| lens(client.view_subject(), settings))
    }
}

fn lens(mut subject: ViewSubject, settings: ShadowSettings) -> BlastShadow {
    subject.glance_degrees = 0.0;
    subject.look_pitch_degrees = 0.0;
    subject.view_pitch_share = 1.0;
    let pose = camera::place(subject, ViewMode::Cockpit, 0.0, 0.0);
    let d = pose.forward();
    let layer = u32::try_from(settings.cascades.clamp(1, MAX_CASCADES)).unwrap_or(1);
    BlastShadow::searchlight(wide_eye(pose.eye), [d.x, d.y, d.z], layer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::math::Vec3;

    #[test]
    fn preview_requires_opt_in_and_a_live_local_pilot() {
        for (classic, word) in [
            (false, None),
            (false, Some("off")),
            (false, Some("typo")),
            (true, Some("lit")),
        ] {
            let mut switch = Switch::new(classic, word);
            switch.toggle();
            assert!(!switch.active(true, false));
        }
        let mut switch = Switch::new(false, Some("comma"));
        assert!(switch.bound(KeyCode::Comma));
        assert!(!switch.bound(KeyCode::Slash));
        assert!(!switch.active(true, false));
        switch.toggle();
        assert!(switch.active(true, false));
        assert!(!switch.active(true, true));
        assert!(!switch.active(false, false));
        switch.toggle();
        assert!(!switch.active(true, false));
        assert!(Switch::new(false, Some("lit")).active(true, false));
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
        let light = lens(subject, ShadowSettings::default());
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
