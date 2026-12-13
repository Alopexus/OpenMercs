//! **The controllers on the session** (V6b): the action set of
//! [`crate::input`] created on the instance, every binding table the
//! instance knows suggested, the set attached to the session, and each
//! frame's state read into an [`ActionSnapshot`], so the client can install
//! its `pad::XrPad` over a [`SessionReader`].
//!
//! The order OpenXR asks for: actions and suggestions on the instance, then
//! one attach to the session (after which the set is fixed), then a sync and
//! a read a frame.
//!
//! ```ignore
//! let reader = ControllerActions::create(&runtime)?.attach(&session.session)?;
//! pad::set_second_source(Some(Box::new(pad::XrPad::new(reader))));
//! ```
//!
//! **A refused table is reported, not fatal.** A runtime refuses a whole
//! `xrSuggestInteractionProfileBindings` call over one path it does not
//! know, and the other tables still serve; [`ControllerActions::suggestions`]
//! says which went in. Only every table refused is an error.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::{Runtime, Stage, XrError, xr};
use crate::input::{
    ACTION_COUNT, ACTION_SET, Action, ActionKind, ActionReader, ActionSnapshot, ActionValue,
    EXTENSIONS, PROFILES, Profile, profile,
};

/// The controller extensions `available` offers, of those a table needs.
#[must_use]
pub fn offered(available: &xr::ExtensionSet) -> Vec<&'static str> {
    EXTENSIONS
        .into_iter()
        .filter(|name| match *name {
            "XR_FB_touch_controller_pro" => available.fb_touch_controller_pro,
            "XR_BD_controller_interaction" => available.bd_controller_interaction,
            // Not in the `openxr` crate's registry (the Steam Frame's): the
            // runtime lists it among the others.
            other => available.other.iter().any(|offered| offered == other),
        })
        .collect()
}

/// Ask for `names` in an instance's extension set.
pub fn enable(set: &mut xr::ExtensionSet, names: &[&str]) {
    for name in names {
        match *name {
            "XR_FB_touch_controller_pro" => set.fb_touch_controller_pro = true,
            "XR_BD_controller_interaction" => set.bd_controller_interaction = true,
            other => {
                if !set.other.iter().any(|named| named == other) {
                    set.other.push(other.to_owned());
                }
            }
        }
    }
}

/// **Every suggestion to make**: each table an instance of OpenXR
/// `1.minor` with `extensions` enabled knows, and its bindings.
#[must_use]
pub fn binding_plan(
    minor: u16,
    extensions: &[&str],
) -> Vec<(&'static Profile, Vec<(Action, &'static str)>)> {
    PROFILES
        .iter()
        .filter(|table| table.available(minor, extensions))
        .map(|table| (table, table.bindings().collect()))
        .collect()
}

/// One action, created with its type.
enum Typed {
    Boolean(xr::Action<bool>),
    Float(xr::Action<f32>),
    Vector2(xr::Action<xr::Vector2f>),
}

/// How one table's suggestion went.
#[derive(Debug, Clone)]
pub struct Suggestion {
    pub profile: &'static str,
    pub bindings: usize,
    /// The runtime's refusal, if it refused the table.
    pub refused: Option<xr::sys::Result>,
}

/// **The action set on the instance**, suggested and not yet attached.
pub struct ControllerActions {
    set: xr::ActionSet,
    actions: Vec<Typed>,
    suggestions: Vec<Suggestion>,
    aim: [xr::Action<xr::Posef>; 2],
}

impl ControllerActions {
    /// Create the set and its actions, and suggest every table the instance
    /// knows.
    pub fn create(runtime: &Runtime) -> Result<Self, XrError> {
        let instance = &runtime.instance;
        let set = instance
            .create_action_set(
                ACTION_SET.name,
                ACTION_SET.localized_name,
                ACTION_SET.priority,
            )
            .map_err(|r| XrError::xr(Stage::Session, "xrCreateActionSet", r))?;
        let mut actions = Vec::with_capacity(ACTION_COUNT);
        for action in Action::ALL {
            let (name, localized) = (action.name(), action.localized_name());
            let created = match action.kind() {
                ActionKind::Boolean => set.create_action(name, localized, &[]).map(Typed::Boolean),
                ActionKind::Float => set.create_action(name, localized, &[]).map(Typed::Float),
                ActionKind::Vector2 => set.create_action(name, localized, &[]).map(Typed::Vector2),
            }
            .map_err(|r| XrError::xr(Stage::Session, &format!("xrCreateAction({name})"), r))?;
            actions.push(created);
        }
        // Keep aim out of the flight mapper. Both hands share the attached set.
        let pose = |name, label| {
            set.create_action::<xr::Posef>(name, label, &[])
                .map_err(|r| XrError::xr(Stage::Session, "create pointer action", r))
        };
        let aim = [
            pose("left_aim", "Left pointer")?,
            pose("right_aim", "Right pointer")?,
        ];
        let mut suggestions = Vec::new();
        for (table, bindings) in binding_plan(runtime.api_minor, &runtime.controller_extensions) {
            suggestions.push(Suggestion {
                profile: table.path,
                bindings: bindings.len() + 2,
                refused: suggest(instance, &actions, &aim, table.path, &bindings).err(),
            });
        }
        if suggestions
            .iter()
            .all(|suggestion| suggestion.refused.is_some())
        {
            return Err(XrError::new(
                Stage::Session,
                format!("the runtime refused every controller table: {suggestions:?}"),
            ));
        }
        Ok(Self {
            set,
            actions,
            suggestions,
            aim,
        })
    }

    /// Each table suggested, and whether the runtime took it.
    #[must_use]
    pub fn suggestions(&self) -> &[Suggestion] {
        &self.suggestions
    }

    /// **Attach the set to the session**, once, before its first frame is
    /// read.
    pub fn attach<G: xr::Graphics>(
        self,
        session: &xr::Session<G>,
    ) -> Result<SessionReader<G>, XrError> {
        session
            .attach_action_sets(&[&self.set])
            .map_err(|r| XrError::xr(Stage::Session, "xrAttachSessionActionSets", r))?;
        let instance = self.set.instance();
        let hand = |path| {
            instance
                .string_to_path(path)
                .map_err(|r| XrError::xr(Stage::Session, "xrStringToPath", r))
        };
        let hands = [hand("/user/hand/left")?, hand("/user/hand/right")?];
        // A failed space must not take the flight controls down with it.
        let spaces = self.aim.each_ref().map(|action| {
            action
                .create_space(session.clone(), xr::Path::NULL, xr::Posef::IDENTITY)
                .ok()
        });
        let base = session
            .create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY)
            .ok();
        Ok(SessionReader {
            aim: self.aim,
            spaces,
            base,
            session: session.clone(),
            set: self.set,
            actions: self.actions,
            hands,
            profile: (xr::Path::NULL, None),
            clock: Instant::now(),
            running: None,
        })
    }
}

fn suggest(
    instance: &xr::Instance,
    actions: &[Typed],
    aim: &[xr::Action<xr::Posef>; 2],
    profile_path: &str,
    bindings: &[(Action, &str)],
) -> Result<(), xr::sys::Result> {
    let profile = instance.string_to_path(profile_path)?;
    let paths = bindings
        .iter()
        .map(|(_, path)| instance.string_to_path(path))
        .collect::<Result<Vec<_>, _>>()?;
    let mut suggested: Vec<xr::Binding> = bindings
        .iter()
        .zip(paths)
        .map(|((action, _), path)| match &actions[action.index()] {
            Typed::Boolean(action) => xr::Binding::new(action, path),
            Typed::Float(action) => xr::Binding::new(action, path),
            Typed::Vector2(action) => xr::Binding::new(action, path),
        })
        .collect();
    for (action, path) in aim.iter().zip([
        "/user/hand/left/input/aim/pose",
        "/user/hand/right/input/aim/pose",
    ]) {
        suggested.push(xr::Binding::new(action, instance.string_to_path(path)?));
    }
    instance.suggest_interaction_profile_bindings(profile, &suggested)
}

/// Whether `xrSyncActions`'s result means the actions were read: only a
/// focused session's are (`XR_SESSION_NOT_FOCUSED` is a success code, and
/// every action then reads inactive).
#[must_use]
pub fn synced(result: xr::sys::Result) -> bool {
    result == xr::sys::Result::SUCCESS
}

/// A controller's pointer in metres, looking along local -Z.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: [f32; 3],
    pub direction: [f32; 3],
}

/// **The session's [`ActionReader`]**: a sync and every action's state a
/// read. An unfocused or stopped session, or no controller on, reads
/// disconnected.
pub struct SessionReader<G: xr::Graphics> {
    spaces: [Option<xr::Space>; 2],
    base: Option<xr::Space>,
    aim: [xr::Action<xr::Posef>; 2],
    session: xr::Session<G>,
    set: xr::ActionSet,
    actions: Vec<Typed>,
    hands: [xr::Path; 2],
    /// The last interaction profile seen, and its table's path.
    profile: (xr::Path, Option<&'static str>),
    clock: Instant,
    /// Whether the session runs (between `xrBeginSession` and
    /// `xrEndSession`), when a loop says so: see [`Self::gated`].
    running: Option<Arc<AtomicBool>>,
}

impl<G: xr::Graphics> SessionReader<G> {
    /// **Read only while `running` holds**: the frame loop that begins and
    /// ends the session keeps it, so a read before `READY` or after
    /// `STOPPING` makes no OpenXR call and reads disconnected.
    #[must_use]
    pub fn gated(mut self, running: Arc<AtomicBool>) -> Self {
        self.running = Some(running);
        self
    }

    /// Whether the session runs, as far as the gate knows (no gate: yes).
    fn running(&self) -> bool {
        self.running
            .as_ref()
            .is_none_or(|running| running.load(Ordering::Relaxed))
    }

    /// Locate only tracked rays, in the same LOCAL system and at the
    /// same predicted display time as the eyes, after this frame's read.
    pub fn aim(&self, nanos: i64) -> [Option<Ray>; 2] {
        std::array::from_fn(|i| {
            if !self.running() || !self.aim[i].is_active(&self.session, xr::Path::NULL).ok()? {
                return None;
            }
            let location = self.spaces[i]
                .as_ref()?
                .locate(self.base.as_ref()?, xr::Time::from_nanos(nanos))
                .ok()?;
            use xr::SpaceLocationFlags as F;
            if !location.location_flags.contains(
                F::POSITION_VALID
                    | F::ORIENTATION_VALID
                    | F::POSITION_TRACKED
                    | F::ORIENTATION_TRACKED,
            ) {
                return None;
            }
            let p = location.pose.position;
            let q = location.pose.orientation;
            Some(Ray {
                origin: [p.x, p.y, p.z],
                direction: super::frame_loop::rotate([q.x, q.y, q.z, q.w], [0., 0., -1.]),
            })
        })
    }

    fn sync(&self) -> bool {
        let active = xr::sys::ActiveActionSet {
            action_set: self.set.as_raw(),
            subaction_path: xr::Path::NULL,
        };
        let info = xr::sys::ActionsSyncInfo {
            ty: xr::sys::ActionsSyncInfo::TYPE,
            next: std::ptr::null(),
            count_active_action_sets: 1,
            active_action_sets: &active,
        };
        // SAFETY: the session and the set are live handles this reader owns
        // clones of, the set is attached to the session, and `info` points
        // at one active set for the length of the call. Called directly
        // rather than through `Session::sync_actions` to keep the success
        // code, which says whether the session is focused.
        let result =
            unsafe { (self.set.instance().fp().sync_actions)(self.session.as_raw(), &info) };
        synced(result)
    }

    /// The table of the profile the runtime chose for either hand.
    fn current_profile(&mut self) -> Option<&'static str> {
        for hand in self.hands {
            let Ok(path) = self.session.current_interaction_profile(hand) else {
                continue;
            };
            if path == xr::Path::NULL {
                continue;
            }
            if path != self.profile.0 {
                let name = self.set.instance().path_to_string(path).ok();
                self.profile = (
                    path,
                    name.as_deref().and_then(profile).map(|table| table.path),
                );
            }
            return self.profile.1;
        }
        None
    }
}

impl<G: xr::Graphics> ActionReader for SessionReader<G> {
    fn read(&mut self) -> ActionSnapshot {
        let mut snapshot = ActionSnapshot::default();
        snapshot.time = self.clock.elapsed().as_secs_f64();
        if !self.running() || !self.sync() {
            return snapshot;
        }
        let mut active = false;
        for (action, typed) in Action::ALL.into_iter().zip(&self.actions) {
            let value = match typed {
                Typed::Boolean(handle) => handle
                    .state(&self.session, xr::Path::NULL)
                    .ok()
                    .filter(|state| state.is_active)
                    .map(|state| ActionValue::Boolean(state.current_state)),
                Typed::Float(handle) => handle
                    .state(&self.session, xr::Path::NULL)
                    .ok()
                    .filter(|state| state.is_active)
                    .map(|state| ActionValue::Float(state.current_state)),
                Typed::Vector2(handle) => handle
                    .state(&self.session, xr::Path::NULL)
                    .ok()
                    .filter(|state| state.is_active)
                    .map(|state| {
                        ActionValue::Vector2([state.current_state.x, state.current_state.y])
                    }),
            };
            if let Some(value) = value {
                active = true;
                // The kinds match by construction: each handle was created
                // with its action's kind.
                let _ = snapshot.set(action, value);
            }
        }
        snapshot.connected = active;
        if active {
            snapshot.profile = self.current_profile();
        }
        snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Family, Requirement};

    #[test]
    fn every_extension_a_table_needs_is_offered_and_enabled_by_its_name() {
        let mut available = xr::ExtensionSet::default();
        assert!(offered(&available).is_empty());
        available.fb_touch_controller_pro = true;
        available.bd_controller_interaction = true;
        available
            .other
            .push("XR_VALVE_frame_controller_interaction".to_owned());
        available.other.push("XR_SOMETHING_else".to_owned());
        assert_eq!(offered(&available), EXTENSIONS);

        let mut enabled = xr::ExtensionSet::default();
        enable(&mut enabled, &EXTENSIONS);
        enable(&mut enabled, &EXTENSIONS);
        assert!(enabled.fb_touch_controller_pro && enabled.bd_controller_interaction);
        assert_eq!(enabled.other, ["XR_VALVE_frame_controller_interaction"]);
        // What is enabled reads back as offered.
        assert_eq!(offered(&enabled), EXTENSIONS);
    }

    #[test]
    fn the_plan_suggests_each_table_the_instance_knows_whole() {
        // A 1.0 instance with nothing extra: the core 1.0 tables.
        let plain: Vec<_> = binding_plan(0, &[])
            .into_iter()
            .map(|(table, _)| table.path)
            .collect();
        assert_eq!(
            plain,
            [
                "/interaction_profiles/valve/index_controller",
                "/interaction_profiles/oculus/touch_controller",
                "/interaction_profiles/khr/simple_controller",
            ]
        );
        // With every extension, the Frame's and the 1.0 Pro and Pico tables too.
        let all = binding_plan(0, &EXTENSIONS);
        assert_eq!(all.len(), 6);
        for (table, bindings) in &all {
            assert_eq!(bindings.len(), table.bindings().count());
            assert!(!bindings.is_empty(), "{}", table.path);
            assert!(
                table.requires.iter().any(|requirement| match requirement {
                    Requirement::Core { minor } => *minor == 0,
                    Requirement::Extension(name) => EXTENSIONS.contains(name),
                }),
                "{}",
                table.path
            );
        }
        // Every family the schemes know has a table on a plain instance.
        for family in [Family::Index, Family::Touch, Family::Simple] {
            assert!(
                binding_plan(0, &[])
                    .iter()
                    .any(|(table, _)| table.family == family)
            );
        }
    }

    #[test]
    fn only_a_plain_success_is_a_focused_read() {
        assert!(synced(xr::sys::Result::SUCCESS));
        assert!(!synced(xr::sys::Result::SESSION_NOT_FOCUSED));
        assert!(!synced(xr::sys::Result::ERROR_SESSION_NOT_RUNNING));
        assert!(!synced(xr::sys::Result::ERROR_ACTIONSET_NOT_ATTACHED));
    }
}
