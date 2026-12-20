//! **The first-connect prompt** (ADR 0110, phase 5's second part): a flight
//! device that arrives with no binding naming it and no profile remembered
//! for it is asked about, which setup it is, over the title's main menu (as
//! the twin question is) or over the mission menu; never over play. No
//! device takes a profile without the player's answer, under either look.
//!
//! - **One setup for the devices arriving together** (a HOTAS, a HOSAS pair,
//!   pedals): one question with a row per device, each offering the
//!   profile Enhanced's choice gives it among them all
//!   (`profiles::enhanced_choice`, as `MERCS_DEVICE_PROFILE=enhanced` takes
//!   them), so a stick beside a throttle is offered the HOTAS stick, not the
//!   stick alone, and one pull of the trigger takes the whole setup. The
//!   devices connected outside the question count too
//!   (`profiles::enhanced_choice_beside`): a throttle-shaped device is
//!   offered the throttle whatever else is already bound. A
//!   device seen while a question is up joins it as long as the player has
//!   changed nothing in it (a throttle enumerated a moment after its stick);
//!   once a choice is changed, a newcomer waits for the next question.
//! - **The choices**, for each device in order: the look's choice (Enhanced's
//!   under Enhanced's look, the original's (`Profile::for_device`) under
//!   Classic's), then the other look's, then every other profile in the
//!   Controls page's order, then **none** (left unbound). A device neither
//!   look's choice gives a profile (a head tracker, a device with no axis
//!   and no button) is not asked about.
//! - **Answered by the device itself** (`devices::nav`, which already lets
//!   go of what an arriving device holds), the pad, the keyboard or the
//!   mouse: up and down choose the device (with one device in the question
//!   they step its choice), left and right step the chosen device's choice;
//!   **the trigger** (button 0, the pad's A, Enter) **applies** the setup
//!   as shown; **the thumb button** (button 1, B, Esc) is **not now**.
//! - **Remembered**: an applied answer is written to `controls.json`, each
//!   device's bindings the profile's and its entry in the device list
//!   naming the profile, or [`NONE`] for a device left unbound, so it is
//!   never asked about again (the Controls page changes it). **Not now** is
//!   for the session: the device is asked about at the next start.
//! - **Once a session**: a device asked about is not asked again until the
//!   game starts again, whatever the answer, unplugged and back included;
//!   one unplugged while its question is up leaves the question unanswered
//!   and is asked about when it is back.
//! - **It waits** for the twin question (its answer names the sides this
//!   prompt then asks about), for the main menu alone or the mission menu,
//!   and for the window to be in front. It is off when a lever answers for
//!   the run (`MERCS_DEVICE_PROFILE`, `MERCS_DEVICE_BINDINGS`), and with
//!   `MERCS_DEVICE_PROMPT=off`.

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::DeviceSnapshot;
use super::bindings::{Action, AxisTarget, Binding};
use super::profiles::{self, Profile};
use crate::pad_bindings::{Controls, KnownDevice, MenuNav};

/// The remembered answer for a device left unbound.
pub const NONE: &str = "none";

/// `MERCS_DEVICE_PROMPT=off`: no first-connect prompt for the run.
pub const LEVER: &str = "MERCS_DEVICE_PROMPT";

/// **Where the game is**, for whether the prompt may ask now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    /// The title's main menu, nothing over it.
    MainMenu,
    /// The mission menu, open over a paused flight.
    MissionMenu,
    /// Anywhere else: a shell screen, the Controls page, play.
    #[default]
    Elsewhere,
}

/// **This frame, for the prompt.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moment {
    pub place: Place,
    /// The twin question is being asked (`live::twin_question`).
    pub twin_up: bool,
    /// The window (or a headset's session) is the player's.
    pub focused: bool,
    /// The flight's look is Classic's (the shell's: the ruleset a new
    /// career takes).
    pub classic: bool,
    /// A pad is connected, which throttles (Enhanced's choice gives pedals
    /// no toes then).
    pub pad: bool,
}

impl Moment {
    /// Whether the prompt may ask, and be answered, now.
    #[must_use]
    pub fn may_ask(self) -> bool {
        self.place != Place::Elsewhere && !self.twin_up && self.focused
    }
}

/// **One question**: the devices arriving together, each with its choices
/// and the one picked.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub devices: Vec<DeviceSnapshot>,
    /// Per device, its choices in order (`None` is none).
    pub options: Vec<Vec<Option<Profile>>>,
    /// Per device, Enhanced's choice and the original's.
    pub enhanced: Vec<Option<Profile>>,
    pub original: Vec<Option<Profile>>,
    /// Per device, the choice picked (an index into its options).
    pub picks: Vec<usize>,
    /// The device whose choice left and right step.
    pub row: usize,
    /// Asked under Classic's look.
    pub classic: bool,
    /// The player has changed a choice.
    touched: bool,
}

impl Question {
    /// The profile device `i` takes as the question stands.
    #[must_use]
    pub fn chosen(&self, i: usize) -> Option<Profile> {
        self.options[i][self.picks[i]]
    }

    /// What the chosen profile of device `i` is: the look's choice, the
    /// other's, or none.
    #[must_use]
    pub fn note(&self, i: usize) -> &'static str {
        let chosen = self.chosen(i);
        let (enhanced, original) = (self.enhanced[i], self.original[i]);
        match chosen {
            None => "left unbound, not asked again",
            p if p == enhanced && p == original => "Enhanced's choice and the original's",
            p if p == enhanced => "Enhanced's choice",
            p if p == original => "the original's choice",
            _ => "",
        }
    }

    /// Step device `i`'s choice by `by` (wrapping).
    pub fn turn(&mut self, i: usize, by: isize) {
        let Some(options) = self.options.get(i) else {
            return;
        };
        let count = options.len();
        let step = by.unsigned_abs() % count;
        self.picks[i] = if by >= 0 {
            (self.picks[i] + step) % count
        } else {
            (self.picks[i] + count - step) % count
        };
        self.row = i;
        self.touched = true;
    }

    /// The answer as it stands.
    fn answer(&self) -> Vec<(DeviceSnapshot, Option<Profile>)> {
        self.devices
            .iter()
            .enumerate()
            .map(|(i, d)| (d.clone(), self.chosen(i)))
            .collect()
    }

    /// **The question for `setup`**, among the devices connected now
    /// (`all`), with the controls as they stand.
    fn of(
        setup: Vec<DeviceSnapshot>,
        all: &[DeviceSnapshot],
        controls: &Controls,
        moment: Moment,
    ) -> Self {
        let refs: Vec<&DeviceSnapshot> = setup.iter().collect();
        // The devices connected outside the question, bound or not: a lone
        // stick of the setup larger than the sticks among them is the
        // throttle, as it would be were they all new (round sixteen).
        let beside: Vec<&DeviceSnapshot> = all
            .iter()
            .filter(|d| !setup.iter().any(|s| s.identity == d.identity))
            .collect();
        // A device already set up that binds the throttle counts, as the
        // binder's own arrivals count it (`Binder::give_profiles`).
        let throttle_elsewhere = beside.iter().any(|d| {
            controls
                .bindings
                .iter()
                .any(|b| b.names(&d.identity) && b.action == Action::Axis(AxisTarget::Throttle))
        });
        let enhanced =
            profiles::enhanced_choice_beside(&refs, &beside, throttle_elsewhere, moment.pad);
        let original: Vec<Option<Profile>> = setup.iter().map(Profile::for_device).collect();
        let options = enhanced
            .iter()
            .zip(&original)
            .map(|(&e, &o)| {
                let (first, second) = if moment.classic { (o, e) } else { (e, o) };
                let mut list: Vec<Option<Profile>> = vec![first];
                if second != first && second.is_some() {
                    list.push(second);
                }
                let rest: Vec<Option<Profile>> = Profile::ALL
                    .into_iter()
                    .map(Some)
                    .filter(|p| !list.contains(p))
                    .collect();
                list.extend(rest);
                list.push(None);
                list
            })
            .collect();
        Self {
            picks: vec![0; setup.len()],
            devices: setup,
            options,
            enhanced,
            original,
            row: 0,
            classic: moment.classic,
            touched: false,
        }
    }
}

/// **What the player answered.**
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// Each device of the question with the profile it takes (`None`, left
    /// unbound), to be remembered.
    Apply(Vec<(DeviceSnapshot, Option<Profile>)>),
    /// Not now: asked about again at the next start.
    NotNow(Vec<DeviceSnapshot>),
}

/// A pointer's click on the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// Device `.0`'s choice stepped by `.1`.
    Turn(usize, isize),
    Apply,
    NotNow,
}

/// Whether the controls set `identity` up: a binding names it, or the device
/// list remembers a profile for it (`none` included).
#[must_use]
pub fn set_up(controls: &Controls, identity: &str) -> bool {
    controls.bindings.iter().any(|b| b.names(identity))
        || controls
            .devices
            .iter()
            .any(|k| k.identity == identity && k.profile.is_some())
}

/// **The prompt's state for the session.**
#[derive(Debug, Default)]
pub struct Prompt {
    /// The devices asked about this session.
    asked: BTreeSet<String>,
    question: Option<Question>,
    /// The controls file as last read: which devices it sets up.
    controls: Option<Controls>,
    /// The identities connected at the last update, in order.
    connected: Vec<String>,
    /// Whether it might ask at the last update.
    could_ask: bool,
    /// **The shell's main menu was drawn alone last** (set by its drawing,
    /// cleared by a flight's update).
    pub main_menu: bool,
    /// Why a lever keeps it off for the run, once worked out.
    off: Option<Option<String>>,
}

impl Prompt {
    /// **The devices of this frame.** A device of the question unplugged
    /// leaves it (and may be asked about when it is back); while the prompt
    /// may ask, devices the controls do not set up and not yet asked about
    /// make a question, or join the open one the player has not changed.
    /// `load` reads the controls file: when a device arrives or the prompt
    /// may ask again (a page may have changed it meanwhile). Returns whether
    /// what the prompt shows changed.
    pub fn update(
        &mut self,
        devices: &[DeviceSnapshot],
        moment: Moment,
        load: impl FnOnce() -> Controls,
    ) -> bool {
        let identities: Vec<String> = devices.iter().map(|d| d.identity.clone()).collect();
        let arrived = identities != self.connected;
        self.connected = identities;
        let may_ask = moment.may_ask();
        let could = std::mem::replace(&mut self.could_ask, may_ask);
        let mut changed = could != may_ask && self.question.is_some();
        let again = (may_ask && !could) || arrived || self.controls.is_none();
        if let Some(question) = &mut self.question {
            let mut i = 0;
            while i < question.devices.len() {
                if devices
                    .iter()
                    .any(|d| d.identity == question.devices[i].identity)
                {
                    i += 1;
                    continue;
                }
                let gone = question.devices.remove(i);
                question.options.remove(i);
                question.enhanced.remove(i);
                question.original.remove(i);
                question.picks.remove(i);
                self.asked.remove(&gone.identity);
                println!(
                    "first-connect: {:?} unplugged while asked about; asked when it is back",
                    gone.name
                );
                changed = true;
            }
            question.row = question.row.min(question.devices.len().saturating_sub(1));
            if question.devices.is_empty() {
                self.question = None;
            }
        }
        if !may_ask {
            return changed;
        }
        if again {
            self.controls = Some(load());
        }
        let Some(controls) = self.controls.as_ref() else {
            return changed;
        };
        if self.question.as_ref().is_some_and(|q| q.touched) {
            return changed;
        }
        let wanting: Vec<&DeviceSnapshot> = devices
            .iter()
            .filter(|d| {
                !self.asked.contains(&d.identity)
                    && !set_up(controls, &d.identity)
                    && !self
                        .question
                        .as_ref()
                        .is_some_and(|q| q.devices.iter().any(|s| s.identity == d.identity))
            })
            .collect();
        if wanting.is_empty() {
            return changed;
        }
        // The setup: the open question's devices and the newcomers, in the
        // order the devices are listed.
        let setup: Vec<DeviceSnapshot> = devices
            .iter()
            .filter(|d| {
                wanting.iter().any(|w| w.identity == d.identity)
                    || self
                        .question
                        .as_ref()
                        .is_some_and(|q| q.devices.iter().any(|s| s.identity == d.identity))
            })
            .cloned()
            .collect();
        let mut question = Question::of(setup, devices, controls, moment);
        for d in &wanting {
            self.asked.insert(d.identity.clone());
        }
        // A device neither look gives a profile is not asked about.
        let mut i = 0;
        while i < question.devices.len() {
            if question.options[i][0].is_some() {
                i += 1;
                continue;
            }
            let left = question.devices.remove(i);
            question.options.remove(i);
            question.enhanced.remove(i);
            question.original.remove(i);
            question.picks.remove(i);
            println!(
                "first-connect: {:?} not asked about: no profile for it under {} look",
                left.name,
                if moment.classic {
                    "Classic's"
                } else {
                    "Enhanced's"
                }
            );
        }
        if question.devices.is_empty() {
            return changed;
        }
        let rows: Vec<String> = (0..question.devices.len())
            .map(|i| {
                format!(
                    "{:?} ({}) {}",
                    question.devices[i].name,
                    question.devices[i].identity,
                    question.chosen(i).map_or(NONE, Profile::name)
                )
            })
            .collect();
        println!(
            "first-connect: asking about {} device(s) as one setup, under {} look: {}",
            rows.len(),
            if moment.classic {
                "Classic's"
            } else {
                "Enhanced's"
            },
            rows.join(", ")
        );
        self.question = Some(question);
        true
    }

    /// **The question shown now**: one is open and the prompt may ask.
    #[must_use]
    pub fn shown(&self) -> Option<&Question> {
        self.question.as_ref().filter(|_| self.could_ask)
    }

    /// **A step of the pad, a device or the keyboard** while it is shown.
    pub fn step(&mut self, step: MenuNav) -> Option<Answer> {
        self.shown()?;
        let question = self.question.as_mut()?;
        let several = question.devices.len() > 1;
        match step {
            MenuNav::Up if several => question.row = question.row.saturating_sub(1),
            MenuNav::Down if several => {
                question.row = (question.row + 1).min(question.devices.len() - 1);
            }
            MenuNav::Up => question.turn(0, -1),
            MenuNav::Down => question.turn(0, 1),
            MenuNav::Left => question.turn(question.row, -1),
            MenuNav::Right => question.turn(question.row, 1),
            MenuNav::Accept => return self.close(true),
            MenuNav::Back => return self.close(false),
            MenuNav::Menu | MenuNav::PreviousPanel | MenuNav::NextPanel => {}
            // The Mechlab's buttons (ADR 0302): nothing on the prompt.
            MenuNav::LeftBumper
            | MenuNav::RightBumper
            | MenuNav::West
            | MenuNav::North
            | MenuNav::View => {}
        }
        None
    }

    /// **A pointer's click** while it is shown.
    pub fn click(&mut self, click: Click) -> Option<Answer> {
        self.shown()?;
        match click {
            Click::Turn(i, by) => {
                self.question.as_mut()?.turn(i, by);
                None
            }
            Click::Apply => self.close(true),
            Click::NotNow => self.close(false),
        }
    }

    fn close(&mut self, apply: bool) -> Option<Answer> {
        let question = self.question.take()?;
        // What the file says is read again before the next question.
        self.controls = None;
        Some(if apply {
            Answer::Apply(question.answer())
        } else {
            for d in &question.devices {
                println!(
                    "first-connect: {:?} not now; asked about again at the next start",
                    d.name
                );
            }
            Answer::NotNow(question.devices)
        })
    }

    /// **Why a lever keeps the prompt off for the run**, said once; `None`
    /// when it is on.
    pub fn off_by_lever(&mut self) -> Option<&str> {
        self.off
            .get_or_insert_with(|| {
                let set = |name: &str| {
                    std::env::var(name)
                        .ok()
                        .filter(|v| !matches!(v.trim(), "" | "off"))
                };
                let why = if std::env::var(LEVER).is_ok_and(|v| v.trim() == "off") {
                    Some(format!("{LEVER}=off"))
                } else if let Some(v) = set(profiles::LEVER) {
                    Some(format!(
                        "{}={v} gives the run its profiles",
                        profiles::LEVER
                    ))
                } else {
                    super::bindings::Source::lever().map(|path| {
                        format!(
                            "{}={} gives the run its bindings",
                            super::bindings::LEVER,
                            path.display()
                        )
                    })
                };
                if let Some(why) = &why {
                    println!("first-connect: no prompt for this run: {why}");
                }
                why
            })
            .as_deref()
    }
}

/// **An answer written into the controls**: each device's own bindings
/// replaced by its profile's (none for none) and its entry in the device
/// list naming the profile, or [`NONE`]. Returns, per device, the bindings
/// added.
pub fn written(
    controls: &mut Controls,
    answer: &[(DeviceSnapshot, Option<Profile>)],
) -> Vec<Vec<Binding>> {
    answer
        .iter()
        .map(|(device, profile)| {
            let added = profile.map(|p| p.bindings(device)).unwrap_or_default();
            controls.bindings.retain(|b| b.device != device.identity);
            controls.bindings.extend(added.iter().cloned());
            let name = profile.map_or(NONE, Profile::name).to_owned();
            let kind = match (device.kind, profile) {
                (kind, _) if kind != super::DeviceKind::Unknown => kind,
                (_, Some(Profile::EnhancedHotasThrottle)) => super::DeviceKind::Throttle,
                (_, Some(Profile::EnhancedPedals | Profile::EnhancedPedalsToes)) => {
                    super::DeviceKind::Pedals
                }
                (_, Some(Profile::EnhancedPanel)) => super::DeviceKind::Panel,
                (_, Some(_)) => super::DeviceKind::Stick,
                (_, None) => super::DeviceKind::Unknown,
            };
            match controls
                .devices
                .iter_mut()
                .find(|k| k.identity == device.identity)
            {
                Some(known) => {
                    known.name.clone_from(&device.name);
                    known.profile = Some(name);
                }
                None => controls.devices.push(KnownDevice {
                    identity: device.identity.clone(),
                    name: device.name.clone(),
                    kind: kind.name().to_owned(),
                    profile: Some(name),
                }),
            }
            added
        })
        .collect()
}

/// **An answer kept**: an applied one written to the player's controls file
/// (read again first, so nothing else in it is lost) and said in the log;
/// returns the bindings the devices took, for a flight under way. Not now
/// keeps nothing. A test writes nothing.
pub fn keep(answer: &Answer) -> Vec<Binding> {
    let Answer::Apply(list) = answer else {
        return Vec::new();
    };
    let mut controls = Controls::load();
    let added = written(&mut controls, list);
    let saved = if cfg!(test) {
        Ok(std::path::PathBuf::from("(a test saves nothing)"))
    } else {
        controls.save()
    };
    let place = match &saved {
        Ok(path) => format!("remembered in {}", path.display()),
        Err(why) => format!("NOT remembered ({why})"),
    };
    for ((device, profile), list) in list.iter().zip(&added) {
        match profile {
            Some(profile) => println!(
                "first-connect: {:?} ({}) takes the {} profile ({} binding(s)), {place}",
                device.name,
                device.identity,
                profile.label(),
                list.len()
            ),
            None => println!(
                "first-connect: {:?} ({}) left unbound (none), {place}",
                device.name, device.identity
            ),
        }
    }
    if saved.is_err() {
        eprintln!("first-connect: the answer is {place}");
    }
    added.into_iter().flatten().collect()
}

thread_local! {
    static PROMPT: RefCell<Prompt> = RefCell::new(Prompt::default());
}

/// The session's prompt, for a moment (the shell's and the flight's).
pub fn with<R>(f: impl FnOnce(&mut Prompt) -> R) -> R {
    PROMPT.with(|prompt| f(&mut prompt.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{DeviceKind, Hat};

    fn device(identity: &str, axes: usize, buttons: usize, hats: usize) -> DeviceSnapshot {
        DeviceSnapshot {
            identity: identity.to_owned(),
            name: "vJoy Device".to_owned(),
            kind: DeviceKind::Unknown,
            vendor: Some(0x1234),
            product: Some(0xBEAD),
            axes: vec![0.0; axes],
            buttons: vec![false; buttons],
            hats: vec![Hat::Centre; hats],
        }
    }

    /// vJoy 1's shape here: a stick with a lever.
    fn stick(identity: &str) -> DeviceSnapshot {
        device(identity, 4, 12, 1)
    }

    /// vJoy 2's: more axes and buttons, so a throttle beside a stick.
    fn throttle(identity: &str) -> DeviceSnapshot {
        device(identity, 8, 32, 1)
    }

    fn at(place: Place) -> Moment {
        Moment {
            place,
            focused: true,
            ..Moment::default()
        }
    }

    fn empty() -> Controls {
        Controls::default()
    }

    /// Audit step: 6 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn when_a_device_is_asked_about() {
        // a_new_device_is_asked_about_once_a_session
        // **A new device is asked about once a session**: at the main menu,
        // not again after not now, nor when unplugged and back; a new session
        // asks again.
        {
            let devices = [stick("path:a")];
            let mut prompt = Prompt::default();
            assert!(
                prompt.update(&devices, at(Place::MainMenu), empty),
                "a_new_device_is_asked_about_once_a_session"
            );
            let question = prompt.shown().expect("asked");
            assert_eq!(
                question.devices.len(),
                1,
                "a_new_device_is_asked_about_once_a_session"
            );
            assert_eq!(
                question.chosen(0),
                Some(Profile::EnhancedStick),
                "a_new_device_is_asked_about_once_a_session"
            );
            // The same frame again asks nothing new.
            assert!(
                !prompt.update(&devices, at(Place::MainMenu), empty),
                "a_new_device_is_asked_about_once_a_session"
            );
            assert_eq!(
                prompt.step(MenuNav::Back),
                Some(Answer::NotNow(devices.to_vec())),
                "a_new_device_is_asked_about_once_a_session"
            );
            assert!(
                prompt.shown().is_none(),
                "a_new_device_is_asked_about_once_a_session"
            );
            prompt.update(&devices, at(Place::MainMenu), empty);
            assert!(
                prompt.shown().is_none(),
                "a_new_device_is_asked_about_once_a_session: not asked again this session"
            );
            prompt.update(&[], at(Place::MainMenu), empty);
            prompt.update(&devices, at(Place::MainMenu), empty);
            assert!(
                prompt.shown().is_none(),
                "a_new_device_is_asked_about_once_a_session: nor when it is back"
            );
            let mut next = Prompt::default();
            next.update(&devices, at(Place::MainMenu), empty);
            assert!(
                next.shown().is_some(),
                "a_new_device_is_asked_about_once_a_session: the next start asks again"
            );
        }
        // no_prompt_over_play
        // **Never over play**: a device arriving in flight waits for the
        // mission menu, and is asked there.
        {
            let devices = [stick("path:a")];
            let mut prompt = Prompt::default();
            prompt.update(&devices, at(Place::Elsewhere), empty);
            assert!(prompt.shown().is_none(), "no_prompt_over_play");
            assert_eq!(prompt.step(MenuNav::Accept), None, "no_prompt_over_play");
            let unfocused = Moment {
                focused: false,
                ..at(Place::MissionMenu)
            };
            prompt.update(&devices, unfocused, empty);
            assert!(
                prompt.shown().is_none(),
                "no_prompt_over_play: nor behind another window"
            );
            assert!(
                prompt.update(&devices, at(Place::MissionMenu), empty),
                "no_prompt_over_play"
            );
            assert!(prompt.shown().is_some(), "no_prompt_over_play");
            // The menu closing hides it; it is still the question when it opens.
            assert!(
                prompt.update(&devices, at(Place::Elsewhere), empty),
                "no_prompt_over_play"
            );
            assert!(prompt.shown().is_none(), "no_prompt_over_play");
            prompt.update(&devices, at(Place::MissionMenu), empty);
            assert!(prompt.shown().is_some(), "no_prompt_over_play");
        }
        // devices_arriving_together_are_one_setup
        // **Devices arriving together are one setup**, Enhanced's choice for
        // them together (a HOTAS); a throttle seen a frame after its stick
        // joins the untouched question; once changed, a newcomer waits.
        {
            let mut prompt = Prompt::default();
            prompt.update(&[stick("path:s")], at(Place::MainMenu), empty);
            assert_eq!(
                prompt.shown().unwrap().chosen(0),
                Some(Profile::EnhancedStick),
                "devices_arriving_together_are_one_setup"
            );
            let hotas = [stick("path:s"), throttle("path:t")];
            prompt.update(&hotas, at(Place::MainMenu), empty);
            let question = prompt.shown().unwrap();
            assert_eq!(
                question.devices.len(),
                2,
                "devices_arriving_together_are_one_setup"
            );
            assert_eq!(
                question.chosen(0),
                Some(Profile::EnhancedHotasStick),
                "devices_arriving_together_are_one_setup"
            );
            assert_eq!(
                question.chosen(1),
                Some(Profile::EnhancedHotasThrottle),
                "devices_arriving_together_are_one_setup"
            );
            // Changed, the pedals arriving wait for their own question.
            prompt.step(MenuNav::Right);
            let rig = [
                stick("path:s"),
                throttle("path:t"),
                device("path:p", 3, 1, 0),
            ];
            prompt.update(&rig, at(Place::MainMenu), empty);
            assert_eq!(
                prompt.shown().unwrap().devices.len(),
                2,
                "devices_arriving_together_are_one_setup"
            );
            assert!(
                matches!(prompt.step(MenuNav::Accept), Some(Answer::Apply(_))),
                "devices_arriving_together_are_one_setup"
            );
            prompt.update(&rig, at(Place::MainMenu), empty);
            let pedals = prompt.shown().expect("the pedals next");
            assert_eq!(
                pedals.devices[0].identity, "path:p",
                "devices_arriving_together_are_one_setup"
            );
            // No throttle bound in the file the test's load reads: the toes.
            assert_eq!(
                pedals.chosen(0),
                Some(Profile::EnhancedPedalsToes),
                "devices_arriving_together_are_one_setup"
            );
        }
        // a_device_set_up_is_not_asked_about
        // **A device the controls already set up is not asked about**, and a
        // device bound elsewhere to the throttle makes pedals' toes no throttle.
        {
            let mut controls = empty();
            controls.bindings = Profile::EnhancedStick.bindings(&stick("path:s"));
            let rig = [stick("path:s"), device("path:p", 3, 1, 0)];
            let mut prompt = Prompt::default();
            prompt.update(&rig, at(Place::MainMenu), || controls);
            let question = prompt.shown().expect("the pedals");
            assert_eq!(
                question.devices.len(),
                1,
                "a_device_set_up_is_not_asked_about"
            );
            assert_eq!(
                question.chosen(0),
                Some(Profile::EnhancedPedals),
                "a_device_set_up_is_not_asked_about"
            );
        }
        // a_device_unplugged_while_asked_about_is_asked_when_back
        // **A device unplugged while asked about** leaves the question, which
        // closes with nothing left; back, it is asked about again.
        {
            let devices = [stick("path:a")];
            let mut prompt = Prompt::default();
            prompt.update(&devices, at(Place::MainMenu), empty);
            assert!(
                prompt.update(&[], at(Place::MainMenu), empty),
                "a_device_unplugged_while_asked_about_is_asked_when_back"
            );
            assert!(
                prompt.shown().is_none(),
                "a_device_unplugged_while_asked_about_is_asked_when_back"
            );
            prompt.update(&devices, at(Place::MainMenu), empty);
            assert!(
                prompt.shown().is_some(),
                "a_device_unplugged_while_asked_about_is_asked_when_back"
            );
        }
        // a_device_with_no_profile_is_not_asked_about
        // A head tracker (neither look's choice gives it a profile) is not
        // asked about.
        {
            let mut tracker = device("path:h", 6, 0, 0);
            tracker.name = "OpenTrack head tracker".to_owned();
            let mut prompt = Prompt::default();
            assert!(
                !prompt.update(&[tracker], at(Place::MainMenu), empty),
                "a_device_with_no_profile_is_not_asked_about"
            );
            assert!(
                prompt.shown().is_none(),
                "a_device_with_no_profile_is_not_asked_about"
            );
        }
    }

    /// **An answer is remembered, none included**: written to the controls,
    /// the next session does not ask; the profile's bindings are the
    /// device's, and none leaves it unbound with `none` in the list.
    #[test]
    fn an_answer_is_remembered_none_included() {
        let devices = [stick("path:a"), device("path:p", 3, 1, 0)];
        let mut prompt = Prompt::default();
        prompt.update(&devices, at(Place::MainMenu), empty);
        let question = prompt.shown().expect("asked").clone();
        assert_eq!(question.devices.len(), 2, "one setup");
        // The pedals' choice stepped to none: back one from the first.
        prompt.step(MenuNav::Down);
        prompt.step(MenuNav::Left);
        let Some(Answer::Apply(answer)) = prompt.step(MenuNav::Accept) else {
            panic!("applied");
        };
        assert_eq!(answer[0].1, Some(Profile::EnhancedStick));
        assert_eq!(answer[1].1, None);
        let mut controls = empty();
        let added = written(&mut controls, &answer);
        assert_eq!(added[0], Profile::EnhancedStick.bindings(&devices[0]));
        assert!(added[1].is_empty());
        assert!(controls.bindings.iter().all(|b| b.names("path:a")));
        let profile = |id: &str| {
            controls
                .devices
                .iter()
                .find(|k| k.identity == id)
                .and_then(|k| k.profile.clone())
        };
        assert_eq!(profile("path:a").as_deref(), Some("enhanced_stick"));
        assert_eq!(profile("path:p").as_deref(), Some(NONE));
        assert!(set_up(&controls, "path:p"));
        // Saved and read back, the next session asks about neither.
        let directory = std::env::temp_dir().join(format!("mercs-prompt-{}", std::process::id()));
        let path = directory.join("controls.json");
        controls.save_to(&path).unwrap();
        let read = Controls::load_from(&path);
        std::fs::remove_dir_all(&directory).ok();
        let mut next = Prompt::default();
        next.update(&devices, at(Place::MainMenu), || read);
        assert!(next.shown().is_none());
    }

    /// **The twin question comes first**: while it is up nothing is asked
    /// (nor marked asked); answered, the sides it named are asked about as
    /// a HOSAS, left and right.
    #[test]
    fn the_twin_question_comes_first() {
        let model = "model:1234:bead:vJoy_Device:4/12/1";
        let numbered = [stick(&format!("{model}#1")), stick(&format!("{model}#2"))];
        let mut prompt = Prompt::default();
        let twin = Moment {
            twin_up: true,
            ..at(Place::MainMenu)
        };
        assert!(!prompt.update(&numbered, twin, empty));
        assert!(prompt.shown().is_none());
        let sides = [
            stick(&format!("{model}#right")),
            stick(&format!("{model}#left")),
        ];
        prompt.update(&sides, at(Place::MainMenu), empty);
        let question = prompt.shown().expect("asked after the twins'");
        assert_eq!(question.chosen(0), Some(Profile::EnhancedHosasRight));
        assert_eq!(question.chosen(1), Some(Profile::EnhancedHosasLeft));
        // A twin question arriving over it hides it and takes no step.
        prompt.update(&sides, twin, empty);
        assert!(prompt.shown().is_none());
        assert_eq!(prompt.step(MenuNav::Accept), None);
        prompt.update(&sides, at(Place::MainMenu), empty);
        assert!(prompt.shown().is_some(), "back once the twins are answered");
    }

    /// **Classic's look offers the original's choice first**, then
    /// Enhanced's, then the rest and none; Enhanced's look the other way.
    #[test]
    fn classic_s_look_offers_the_original_s_choice() {
        let devices = [stick("path:a")];
        let classic = Moment {
            classic: true,
            ..at(Place::MainMenu)
        };
        let mut prompt = Prompt::default();
        prompt.update(&devices, classic, empty);
        let question = prompt.shown().expect("asked");
        assert!(question.classic);
        assert_eq!(question.chosen(0), Profile::for_device(&devices[0]));
        assert_eq!(question.chosen(0), Some(Profile::ClassicSideWinder));
        assert_eq!(question.options[0][1], Some(Profile::EnhancedStick));
        assert_eq!(question.options[0].len(), Profile::ALL.len() + 1);
        assert_eq!(question.options[0].last(), Some(&None));
        assert_eq!(question.note(0), "the original's choice");
        let mut enhanced = Prompt::default();
        enhanced.update(&devices, at(Place::MainMenu), empty);
        let question = enhanced.shown().expect("asked");
        assert_eq!(question.options[0][0], Some(Profile::EnhancedStick));
        assert_eq!(question.options[0][1], Some(Profile::ClassicSideWinder));
        assert_eq!(question.note(0), "Enhanced's choice");
    }

    /// **A throttle-shaped device is offered the throttle whatever else is
    /// already bound** (round sixteen, the owner agreed). This PC's six
    /// vJoy devices as SDL lists them (6 to 1): all new, the offers of
    /// round thirteen's run; on the owner's desk (vJoy 1 the Classic
    /// SideWinder, vJoy 6 the panel), vJoy 2 the HOTAS throttle too, where
    /// round fifteen's run offered it the HOTAS stick. Classic's look offers
    /// the original's choice first, and Enhanced's the same second.
    #[test]
    fn a_throttle_shaped_device_is_offered_the_throttle_whatever_is_bound() {
        let desk: Vec<DeviceSnapshot> = [
            (6, 1, 128, 4),
            (5, 3, 1, 0),
            (4, 6, 32, 2),
            (3, 6, 32, 2),
            (2, 5, 32, 1),
            (1, 4, 12, 1),
        ]
        .into_iter()
        .map(|(n, axes, buttons, hats)| device(&format!("path:vjoy{n}"), axes, buttons, hats))
        .collect();
        let asked = |controls: &Controls, classic: bool| {
            let moment = Moment {
                classic,
                ..at(Place::MainMenu)
            };
            let mut prompt = Prompt::default();
            prompt.update(&desk, moment, || controls.clone());
            let question = prompt.shown().expect("asked");
            (0..question.devices.len())
                .map(|i| {
                    let id = question.devices[i].identity.trim_start_matches("path:");
                    (id.to_owned(), question.chosen(i), question.options[i][1])
                })
                .collect::<Vec<_>>()
        };
        let row =
            |id: &str, first: Profile, second: Profile| (id.to_owned(), Some(first), Some(second));
        use Profile::{
            ClassicSideWinder as Sw, EnhancedHosasLeft, EnhancedHosasRight, EnhancedHotasStick,
            EnhancedHotasThrottle, EnhancedPanel, EnhancedPedals,
        };
        assert_eq!(
            asked(&empty(), false),
            [
                row("vjoy6", EnhancedPanel, Profile::ClassicJoystick),
                row("vjoy5", EnhancedPedals, Profile::ClassicJoystick),
                row("vjoy4", EnhancedHosasRight, Sw),
                row("vjoy3", EnhancedHosasLeft, Sw),
                row("vjoy2", EnhancedHotasThrottle, Sw),
                row("vjoy1", EnhancedHotasStick, Sw),
            ]
        );
        let mut owner = empty();
        owner.bindings = Profile::ClassicSideWinder.bindings(&desk[5]);
        owner
            .bindings
            .extend(Profile::EnhancedPanel.bindings(&desk[0]));
        assert!(
            owner
                .bindings
                .iter()
                .any(|b| b.names("path:vjoy1") && b.action == Action::Axis(AxisTarget::Throttle)),
            "vJoy 1's SideWinder binds the throttle"
        );
        assert_eq!(
            asked(&owner, false),
            [
                row("vjoy5", EnhancedPedals, Profile::ClassicJoystick),
                row("vjoy4", EnhancedHosasRight, Sw),
                row("vjoy3", EnhancedHosasLeft, Sw),
                row("vjoy2", EnhancedHotasThrottle, Sw),
            ]
        );
        // Classic's look: the original's choice first (no throttle among
        // the original's presets; it weighs each device alone), Enhanced's
        // second, the throttle for vJoy 2.
        assert_eq!(
            asked(&owner, true),
            [
                row("vjoy5", Profile::ClassicJoystick, EnhancedPedals),
                row("vjoy4", Sw, EnhancedHosasRight),
                row("vjoy3", Sw, EnhancedHosasLeft),
                row("vjoy2", Sw, EnhancedHotasThrottle),
            ]
        );
    }

    /// **The steps**: with one device up and down step its choice, with
    /// several they choose the device and left and right step its choice,
    /// wrapping through none; a click turns and applies as well.
    #[test]
    fn the_hat_steps_the_choices_and_the_trigger_applies() {
        let mut prompt = Prompt::default();
        prompt.update(&[stick("path:a")], at(Place::MainMenu), empty);
        prompt.step(MenuNav::Up);
        assert_eq!(prompt.shown().unwrap().chosen(0), None, "wrapped to none");
        prompt.step(MenuNav::Down);
        prompt.step(MenuNav::Down);
        assert_eq!(
            prompt.shown().unwrap().chosen(0),
            Some(Profile::ClassicSideWinder)
        );
        prompt.click(Click::Turn(0, -1));
        assert_eq!(
            prompt.click(Click::Apply),
            Some(Answer::Apply(vec![(
                stick("path:a"),
                Some(Profile::EnhancedStick)
            )]))
        );
        let mut two = Prompt::default();
        two.update(
            &[stick("path:s"), throttle("path:t")],
            at(Place::MainMenu),
            empty,
        );
        two.step(MenuNav::Down);
        two.step(MenuNav::Down);
        two.step(MenuNav::Right);
        let question = two.shown().unwrap();
        assert_eq!(question.row, 1);
        assert_eq!(question.chosen(0), Some(Profile::EnhancedHotasStick));
        assert_eq!(question.picks[1], 1);
    }
}
