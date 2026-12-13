//! **A death drawn on a copy that is posed and never stepped** (ADR 0114,
//! *As built*, the owner's flight of `4f10b6c6`: a helicopter he killed
//! simply disappeared, and its explosion appeared under where it was).
//!
//! A net game's client draws every other actor from a [`MissionRuntime`]
//! it assembled as the server did and never steps: each is posed from the
//! server's state. Single player's step is what throws a destroyed
//! section's nodes (the section-destruction handler's thrower), lights the
//! death at the body origin, lets a flyer's wreck fall and carries its burn
//! down, comes apart where a wreck lands, and asks for the sounds of the
//! pool's own spawns; none of it runs in a copy, which drew a helicopter's
//! death as its model hidden (its centre torso's list is its whole body),
//! nothing thrown, the blast at its frame on the ground, and no sound.
//! [`Deaths`] asks the copy for the same throws, blast, burn and sounds
//! when the server's state says they happened: a section newly lost, the
//! actor newly dead, its wreck coming down or come apart, a regenerated
//! Mech whole again. **Single player never calls any of it.**

use std::collections::BTreeMap;

use super::{
    CENTER_TORSO, HEAD, LEFT_ARM, LEFT_LEG, LEFT_TORSO, MissionRuntime, RIGHT_ARM, RIGHT_LEG,
    RIGHT_TORSO, StepReport, Struck, carry_path_task, section_throws_own,
};
use crate::ai::TargetHandle;
use crate::audio::SoundCue;
use crate::mech::SECTION_COUNT;
use crate::movement::Vector3;
use crate::random::ClassicRandom;

/// **The order the section-destruction handler throws one step's losses
/// in** (`MissionRuntime::destroy_section`): a leg first (the second leg's
/// loss falls into the centre torso), then the centre torso's cascade (its
/// left arm, the side torsos, which throw nothing of their own, the right
/// arm, the head), and the centre torso's own nodes last.
pub const LOSS_ORDER: [usize; SECTION_COUNT] = [
    LEFT_LEG,
    RIGHT_LEG,
    LEFT_ARM,
    LEFT_TORSO,
    RIGHT_TORSO,
    RIGHT_ARM,
    HEAD,
    CENTER_TORSO,
];

/// **How fast a wreck must come down to be falling**, world units a
/// second: a hovering craft's is nothing, a wreck let go gains the map's
/// gravity from its first tick (about 5 units a second a tick).
pub const DESCENDING: f32 = 10.0;

/// What the server's state says of one actor at a step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Told {
    /// Each section destroyed (the wire's visible damage, code 2).
    pub lost: [bool; SECTION_COUNT],
    pub destroyed: bool,
    /// Its wreck has come apart (`MechState::scattered`).
    pub scattered: bool,
    /// It is coming down (the wire's vertical velocity): a falling wreck.
    pub descending: bool,
}

/// What one actor's death did at a step, for a console.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shown {
    /// Its death was drawn (newly dead, or first seen dead).
    pub died: bool,
    /// Parts thrown: its lost sections' and its scatter's.
    pub thrown: u64,
    /// Its wreck came apart.
    pub scattered: bool,
    /// Seated again, whole.
    pub whole: bool,
}

/// **Each actor's death as last drawn**, by its world handle's number (a
/// net game's wire id).
#[derive(Debug, Clone, Default)]
pub struct Deaths {
    seen: BTreeMap<u32, Told>,
}

impl Deaths {
    /// **One step of the death of the actor `id` names**, posed this step
    /// as the server's state `told` says (its place, its death mark and its
    /// sections already the copy's):
    ///
    /// - a section newly destroyed throws its nodes as the handler throws
    ///   them; one already lost when the actor is first seen is taken off
    ///   unthrown;
    /// - newly dead, or first seen dead, its death is lit at its body
    ///   origin;
    /// - a wreck is let go to fall if it is a flyer killed whole, and
    ///   carries its burn as single player's does;
    /// - its wreck newly come apart throws its whole model and plays
    ///   `KICKCHNK`; first seen so, it is drawn as nothing;
    /// - dead and then not (a regeneration), it is whole again and its old
    ///   burn stays where it fell.
    pub fn present(&mut self, runtime: &mut MissionRuntime, id: u32, told: Told) -> Shown {
        let Ok(slot) = u16::try_from(id) else {
            return Shown::default();
        };
        let handle = TargetHandle(slot);
        let first = !self.seen.contains_key(&id);
        let mut was = self.seen.get(&id).copied().unwrap_or_default();
        let mut shown = Shown::default();
        if was.destroyed && !told.destroyed {
            runtime.present_whole(handle);
            shown.whole = true;
            was = Told::default();
        }
        let newly: [bool; SECTION_COUNT] = std::array::from_fn(|s| told.lost[s] && !was.lost[s]);
        let died = told.destroyed && !was.destroyed;
        if newly.contains(&true) {
            shown.thrown += runtime.present_sections_lost(handle, newly, died, !first);
        }
        if died {
            runtime.present_death(handle);
            shown.died = true;
        }
        if told.scattered && !was.scattered {
            shown.thrown += runtime.present_scatter(handle, !first);
            shown.scattered = true;
        }
        if told.destroyed {
            runtime.present_wreck(handle, told.descending);
        }
        self.seen.insert(id, told);
        shown
    }
}

impl MissionRuntime {
    /// **A static the server destroyed, destroyed on the copy** (ADR 0142,
    /// the gaps brief's item 14): the static behind scenery piece `index`
    /// takes its last hit point as a hit destroys it (`damage_static`): its
    /// effects at the middle of the piece's box, its removal, its
    /// registered children and its wreck, credited to nobody. The server
    /// names only the piece a hit destroyed, not those its removal took
    /// with it, which this takes again. `false` for a piece no static
    /// stands behind, or one already destroyed.
    pub fn present_destroyed_static(&mut self, index: usize) -> bool {
        self.destroy_static_for_review(index)
    }

    /// **Path task `index` posed where the server has it** (ADR 0142): its
    /// carried transform and whether its pose is a number, and what it
    /// moves carried there, as the step's carry does. `false` for no such
    /// task.
    pub fn present_path_task(
        &mut self,
        index: usize,
        carried: crate::path_motion::Rigid,
        unposed: bool,
    ) -> bool {
        let Some(task) = self.path_tasks.get_mut(index) else {
            return false;
        };
        task.carried = carried;
        task.unposed = unposed;
        let task = &self.path_tasks[index];
        carry_path_task(
            task,
            &mut self.world,
            &mut self.scenery,
            &mut self.scenery_polygons,
        );
        true
    }

    /// **Sections of the actor `handle` names lost**: each one's own nodes
    /// thrown as the section-destruction handler throws them (for the
    /// sections [`section_throws_own`] names), in its order
    /// ([`LOSS_ORDER`]); with `fly` false taken off unthrown, as the handler
    /// takes a section lost before the mission began.
    ///
    /// `died`: the actor's death came with these losses. **A part carries
    /// the wreck's model if the actor was marked dead when it was thrown**
    /// (`crate::effects::ThrownPart::wreck_model`, read off the death mark as
    /// each node is thrown), and the handler marks the death **when it
    /// reaches the head**, the centre torso's cascade reaching it too: the
    /// head's forced component sweep takes the cockpit, or its draw kills
    /// (`0x100369D4`), before the head's own throw and the centre torso's.
    /// So the arms keep the first model and the head and centre torso carry
    /// the wreck's, though the head itself may be restored (its code then
    /// says nothing): measured on bet1scn1's helicopter and tank killed
    /// through the centre torso (`mercs-server`'s `tests/wrecks.rs`). A
    /// chassis whose cockpit is elsewhere, and whose head's draw restores
    /// it, is marked only after the centre torso's throw; the wire cannot
    /// tell that apart, and only the parts' model differs. With `died`
    /// false the actor's own mark stands. Returns the parts thrown.
    fn present_sections_lost(
        &mut self,
        handle: TargetHandle,
        lost: [bool; SECTION_COUNT],
        died: bool,
        fly: bool,
    ) -> u64 {
        let Some(struck) = self.struck(handle) else {
            return 0;
        };
        let dead = self.mech_of_ref(struck).destroyed;
        let mut report = StepReport::default();
        let mut marked = !died && dead;
        for section in LOSS_ORDER {
            if died && section == HEAD {
                marked = true;
            }
            if !lost[section] || !section_throws_own(section, self.head_throw) {
                continue;
            }
            self.mech_of(struck).destroyed = marked;
            self.throw_section(struck, section, fly, &mut report);
        }
        self.mech_of(struck).destroyed = dead;
        report.parts_thrown
    }

    /// **The death of the actor `handle` names, lit** as single player's
    /// death lights it (`Self::light_death`): the blast and the wreck's burn
    /// at the body origin (`MechState::classic_origin`), not the model's
    /// frame (a helicopter's frame is on the ground under it); an
    /// emplacement's burn without the blast. The blast's sound is the pool's
    /// own ([`Self::present_effect_sounds`]).
    fn present_death(&mut self, handle: TargetHandle) {
        let Some(struck) = self.struck(handle) else {
            return;
        };
        let mech = self.mech_of_ref(struck);
        let at = mech.classic_origin();
        let wreck = Some(u32::from(handle.0));
        if mech.is_emplacement() {
            self.effects.smoulder(at, wreck, None);
        } else {
            // Match the delayed sound by the same origin as single player.
            let cue = if mech.is_mech() {
                SoundCue::MechDeath
            } else if crate::craft_patrol::is_dropship(
                mech.spec.actor_class,
                mech.spec.collision_radius,
            ) {
                SoundCue::DropShipDeath
            } else {
                SoundCue::VehicleDeath
            };
            self.death_cues.push((at, cue));
            let _ = self.effects.ignite(at, wreck, None);
        }
    }

    /// **The wreck of the actor `handle` names, carried** as single player's
    /// step carries it (`Self::step_ai_actor`'s destroyed arm, and the
    /// pilot's pass for a pilot's): a flyer killed whole let go to fall
    /// ([`crate::flyer_wrecks::release`], its fall's mark), and its burn
    /// moved to its body origin while it falls, or every wreck's under
    /// [`crate::wreck_burn::WreckBurn::Follows`], held open while a flyer's
    /// falls. `descending` stands in for the step's "in the air": the copy
    /// has no support of its own for the wreck, the server's state says it
    /// is coming down.
    fn present_wreck(&mut self, handle: TargetHandle, descending: bool) {
        let Some(struck) = self.struck(handle) else {
            return;
        };
        if !self.mech_of_ref(struck).destroyed {
            return;
        }
        if let Struck::Ai(_) = struck {
            let rule = self.flyer_wrecks;
            crate::flyer_wrecks::release(rule, self.mech_of(struck));
        }
        let mech = self.mech_of_ref(struck);
        let falling = descending && mech.wreck_falls && !mech.scattered;
        let at = mech.classic_origin();
        let id = u32::from(handle.0);
        if falling || self.wreck_burn.follows_every_wreck() {
            self.effects.burn_at(id, at);
            if falling && self.wreck_burn.holds_a_fall() {
                self.effects.hold_burn(id);
            }
        }
    }

    /// **The wreck of the actor `handle` names come apart**
    /// (`Self::scatter_wreck`: its whole model thrown and `KICKCHNK` heard
    /// where it is); with `fly` false only marked, a wreck first seen come
    /// apart. Returns the parts thrown.
    fn present_scatter(&mut self, handle: TargetHandle, fly: bool) -> u64 {
        let Some(struck) = self.struck(handle) else {
            return 0;
        };
        if self.mech_of_ref(struck).scattered {
            return 0;
        }
        if !fly {
            self.mech_of(struck).scattered = true;
            return 0;
        }
        let mut report = StepReport::default();
        self.scatter_wreck(struck, &mut report);
        report.parts_thrown
    }

    /// **The actor `handle` names whole again** (a regeneration seats a
    /// whole Mech, `Self::regenerate`): nothing thrown off it, not come
    /// apart, not falling, and its old wreck's burn left where it fell.
    fn present_whole(&mut self, handle: TargetHandle) {
        let Some(struck) = self.struck(handle) else {
            return;
        };
        match struck {
            Struck::Pilot(p) => self.pilots[p].thrown_nodes.clear(),
            Struck::Ai(index) => {
                let actor = self.ai[index].actor_index;
                if let Some(gone) = self.thrown_nodes.get_mut(actor) {
                    gone.clear();
                }
            }
        }
        let mech = self.mech_of(struck);
        mech.scattered = false;
        mech.wreck_falls = false;
        self.effects.release_wreck(u32::from(handle.0));
    }

    /// **The sounds of the effect pool's own spawns, heard** as single
    /// player's step asks for them at its end (a death's blast, a thrown
    /// part exploding, a burning wreck's pop;
    /// [`crate::effects::EffectPool::take_pending_sounds`]), by pilot 0, a
    /// copy's one listener, each authored chance drawn from `random`.
    /// Returns how many were asked for.
    pub fn present_effect_sounds(&mut self, random: &mut ClassicRandom) -> usize {
        let mut asked = 0;
        for (code, at) in self.effects.take_pending_sounds() {
            let cue = self.pending_sound_cue(code, at);
            if let Some((sound, chance)) = crate::effects::sound_at(code)
                && sound > 0
            {
                let refused = chance != -1 && random.modulo(100) >= chance;
                if !refused {
                    self.request_sound_to_cued(0, sound, 0, Some(at), cue);
                    asked += 1;
                }
            }
        }
        asked
    }

    /// **Where weapon `slot` of the actor `shooter` names fires from**, as
    /// it is posed: single player's muzzle rule (`muzzle_origin`) over the
    /// copy's own fire origins, the chassis's authored origin for the slot's
    /// location turned by the torso and the legs and the elevation node,
    /// then the body's own pitch, added to where it stands; the stand-in
    /// height on the centre line for a chassis with none. `None` for an
    /// actor the copy does not hold or a slot it does not mount.
    #[must_use]
    pub fn posed_muzzle(&self, shooter: u32, slot: usize) -> Option<Vector3> {
        let struck = self.struck(TargetHandle(u16::try_from(shooter).ok()?))?;
        self.muzzle_of(struck, slot)
    }

    fn muzzle_of(&self, struck: Struck, slot: usize) -> Option<Vector3> {
        let mech = self.mech_of_ref(struck);
        let mount = mech.spec.weapons.get(slot)?;
        let index = match struck {
            Struck::Pilot(p) => self.pilots[p].actor_index,
            Struck::Ai(i) => Some(self.ai[i].actor_index),
        };
        let origins = index.and_then(|i| self.actor_muzzles.get(i).copied().flatten());
        let elevation = index.and_then(|i| self.elevation_channel(i)).unwrap_or(0.0);
        // **Single player's resolver**, the stand-in and `RULE` 97's
        // borrowed muzzles among it and `RULE` 98's join, so the copy draws
        // another's shot from the muzzle the server fired it from.
        let offset = super::muzzle_offset(
            mount.location_under(self.mek_join),
            origins,
            super::MuzzlePose {
                torso_heading_degrees: mech.torso_heading_degrees(),
                heading_degrees: mech.heading_degrees,
                torso_pitch_degrees: mech.torso_articulation().pitch,
                body_pitch_degrees: mech.pitch_degrees,
                elevation_degrees: elevation,
            },
            self.stand_ins().muzzle_height,
            self.missing_muzzles,
        );
        Some(Vector3 {
            x: mech.position.x + offset.x,
            y: mech.position.y + offset.y,
            z: mech.position.z + offset.z,
        })
    }

    /// **A shot another actor fired, heard** by pilot 0, a copy's one
    /// listener, as single player hears an AI actor's or another pilot's
    /// (`Self::request_weapon_sound`): the weapon's own sound at its posed
    /// muzzle ([`Self::posed_muzzle`]), placed against his hearing and
    /// halved by his cockpit view, and only for the projectile its weapon
    /// makes a noise for (`classic_shot_is_heard`: a cycle's first, every
    /// one of an `AMS`'s). `first_of_cycle` is the shot's
    /// ([`crate::mech::FiredShot::first_of_cycle`], which a net game's fire
    /// event carries). Returns the resource asked for; `None` when the shot
    /// is silent, the copy does not hold the shooter, or the placement
    /// leaves nothing of it (too far to hear).
    pub fn present_shot_sound(
        &mut self,
        shooter: u32,
        slot: usize,
        first_of_cycle: bool,
    ) -> Option<i32> {
        let struck = self.struck(TargetHandle(u16::try_from(shooter).ok()?))?;
        let class = &self.mech_of_ref(struck).spec.weapons.get(slot)?.class;
        if !super::classic_cycle_is_heard(class, first_of_cycle) {
            return None;
        }
        let resource = class.sound_resource;
        let cue = crate::audio::SoundCue::of_weapon(
            self.mech_of_ref(struck)
                .spec
                .weapons
                .get(slot)?
                .catalog_index,
        );
        let muzzle = self.muzzle_of(struck, slot)?;
        let before = self.sounds.len();
        self.request_sound_to_cued(0, resource, 0, Some(muzzle), cue);
        (self.sounds.len() > before).then_some(resource)
    }

    /// **A shot's impact, drawn and heard** as single player's step spawns
    /// one (`Self::spawn_effect` for each of the step's impacts): its
    /// effect `code` spawned at `at` through the pool's `spawn_on`, owned
    /// by the shooter `owner` and set on the actor `struck` when it struck
    /// one (the flamer's fire rides on it), and **the record's sound at the
    /// spawn** (`Self::spawn_sound`, the spawner's tail) when the pool
    /// placed it: a burst, an unbound or a crowded spawn is silent, as
    /// single player's is. The record's chance, where it has one, is drawn
    /// from `random` (the presentation's stream). Heard by pilot 0. Returns
    /// what the pool answered and the resource asked for, if any.
    pub fn present_impact(
        &mut self,
        code: i32,
        at: Vector3,
        owner: Option<u32>,
        struck: Option<u32>,
        random: &mut ClassicRandom,
    ) -> (crate::effects::SpawnOutcome, Option<i32>) {
        // What single player sets an effect on: an actor it holds.
        let struck = struck.filter(|&id| {
            u16::try_from(id)
                .ok()
                .map(TargetHandle)
                .filter(|h| h.family() == Some(crate::ai::TargetFamily::Actor))
                .and_then(|h| self.struck(h))
                .is_some()
        });
        let outcome = self.effects.spawn_on(code, at, owner, struck);
        let crate::effects::SpawnOutcome::Created(slot) = outcome else {
            return (outcome, None);
        };
        // Where on the Mech it struck, as single player's spawn notes it
        // (the wire carries no course: level towards the Mech's axis).
        self.note_struck_place(slot, at, struck, None);
        let Some((sound, chance)) = crate::effects::sound_at(code).filter(|&(s, _)| s > 0) else {
            return (outcome, None);
        };
        if chance != -1 && random.modulo(100) >= chance {
            return (outcome, None);
        }
        let before = self.sounds.len();
        // As in spawn_sound_cued, the effect identifies this blast. The
        // client schedules its delayed wave from this one request.
        let cue = if usize::try_from(code) == Ok(crate::effects::SPLASH_INDICES[0]) {
            SoundCue::Nuke
        } else {
            SoundCue::Unnamed
        };
        self.request_sound_to_cued(0, sound, 0, Some(at), cue);
        (outcome, (self.sounds.len() > before).then_some(sound))
    }
}
