//! The career save: this project's own container, versioned from this
//! commit, keeping what it does not understand.
//!
//! [ADR 0017](../../../docs/decisions/0017-career-save-format.md) decided
//! the save is this project's and the original's container an import;
//! [ADR 0020](../../../docs/decisions/0020-the-campaign-crate-and-its-save.md)
//! decided its shape, which is this module.
//!
//! **A tagged chunk container.** Four-byte tag, little-endian `u32` body
//! length, body; the convention the archive taught this project and every
//! `mercs-formats` reader already walks. The first chunk is `HEAD` and
//! carries the format version and the engine version that wrote the file;
//! every other chunk's body opens with its own `u16` version. A reader
//! keeps every chunk whose tag it does not know as a tagged span, and the
//! writer emits them again unchanged after its own, in the order they were
//! read, which is how a mod's state and a later engine's records survive a
//! reload through code that knows nothing of them. A chunk whose tag it
//! knows but whose version is newer than it can parse is refused with the
//! tag named, because carrying it blind would lose the meaning of what it
//! does know.
//!
//! **Byte-deterministic.** Known chunks go out in a fixed order and records
//! in their collections' order, so one state is one byte sequence and a
//! test can pin its [`fingerprint`].
//!
//! **Every read is bounds-checked and names what ran out.** A declared
//! length past the file, a body shorter than its fields, a code outside its
//! enumeration: each is an error carrying the chunk's tag and the field, so
//! a failure says which section rather than "corrupt". The original's loader
//! checked one length in the whole file and returned success after a failed
//! retry; neither is reproduced.
//!
//! **What persists.** The durable [`Career`] and the current [`Contract`],
//! with the offered half as records; the [`Ruleset`] the career is played
//! under, both groups, every setting. Launch parameters are rebuilt from the
//! contract, and the original's screen ids get no chunk.

use std::fmt;

use mercs_formats::mek::{MekAmmunition, MekConfig, MekPiece, MekWeapon};

use crate::career::{
    ATTRIBUTE_SLOTS, Career, Contract, ExpenseRates, Item, ItemClass, Mech, Mode, NAMED_SCENARIOS,
    Offer, Offered, Person, Support,
};
use crate::ruleset::{
    ActorGravity, ActorGround, ActorRest, AiAim, AiBackoff, AiGroupFire, AiHold, AiLead,
    AiLineOfFire, AiProbe, AiReach, AiStandoff, AiSteering, AntiMissile, ArenaStarts, ArmourFacing,
    BotReact, Buz1Mesa, ChassisRoots, ClanJenner, CornerMarks, CosmeticDraws, CraftArrivals,
    CraftClimb, CraftCourse, CraftDefence, CraftPatrol, CraftRoutes, CraftSpacing, CraftTrail,
    DamageShade, DeathCard, DebrisGravity, DebrisRoof, DependencyRepairs, Difficulty, DisableOnLeg,
    EffectCards, EffectDepth, EmptySections, EngineLoss, EntryFlags, Fades, Falls, FlamerHeatCap,
    FlyerClass, FlyerContact, FlyerWrecks, FormationFrame, GroundRelief, GroupKeys, HeadThrow,
    HeldWake, HiredConduct, HiredFighter, HiredModel, HoverStrafe, HudStyle, HullAlignment,
    JumpLanding, JumpLift, Landing, LbtFlee, LeadRise, LeaderSelector, LegLoss, LightLaw, LongFire,
    MachineGunRounds, ManoeuvreGate, Masc, MechGait, MechModels, MekJoin, MissileAgility,
    MissileAim, MissileLead, MissileLetGo, MissileLock, MissileSight, MissingMuzzles, MusicLoop,
    NarcBeacon, NukeMarkers, ObjectiveRepairs, ObstacleSide, OpenBoxes, OpenFloor, OpenProbe,
    PairFrame, PathClearance, PathGround, PathKeepOff, PathRepairs, PlayerAttack, Presentation,
    QuickStart, RangeFalloff, ReliefAi, ReticleLock, RoofTiers, Rotor, Rules, Ruleset,
    SceneFormations, SealedBoxes, SealedFloor, SheetFloats, ShotGround, SkyStyle, SlenderBoxes,
    SlopePull, SoundPan, Soundtrack, Spa2Repairs, Spa3Pace, SpawnClear, SpawnDrop, SpawnPlacement,
    SplashCentre, SplashCrowd, SplashHeat, SplashSphere, StateEntry, StrippedWreck,
    StructureFooting, TankArmour, TankDrive, TargetAim, TextureFilter, Thermal, ThrownMuzzles,
    TorsoDraw, TrapMarkers, TurnedBoxes, UnboundTargets, ViewPitch, WakeTogether, WalkOff,
    WalkOffPush, WayOut, WeaponFire, WeaponPace, WorldCollision, WorldFan, WreckBurn,
    WreckClearance, WreckParts,
};

/// The container's format version, in the `HEAD` chunk. Bumped when the
/// set of known chunks or the container's own framing changes; a chunk's
/// own version covers its body.
pub const FORMAT_VERSION: u32 = 3;
pub const TAG_HISTORY: [u8; 4] = *b"HIST";
mod random_contract;
mod records;
pub const TAG_DEPLOYMENT: [u8; 4] = *b"DPLY";

pub const TAG_SALVAGE: [u8; 4] = *b"SALV";
pub const TAG_CREST: [u8; 4] = *b"CRST";
/// Each owned Mech's livery (ADR 0043), optional and independent as `CRST` is.
pub const TAG_LIVERY: [u8; 4] = *b"LVRY";
/// The co-operative campaign's players (ADR 0222 §3), optional and
/// independent as `LVRY` is: written only when the career has one, so a
/// single-player save is byte for byte what it was, and kept verbatim by a
/// build that predates it (an unknown chunk), so no format bump.
pub const TAG_COOP: [u8; 4] = *b"COOP";
/// The career's calendar (tester feedback item 17), optional and
/// independent as `COOP` is: written only when the career has one, kept
/// verbatim by a build that predates it, so no format bump. A save without
/// it is a career from before the calendar, and the shell estimates one.
pub const TAG_CALENDAR: [u8; 4] = *b"CLND";
/// Each owned Mech's weapon-group fire modes (tester feedback item 23),
/// optional and independent as `LVRY` is: written only for a Mech with a
/// group in group fire, so a save without one is byte for byte what it was,
/// and kept verbatim by a build that predates it (an unknown chunk), so no
/// format bump. A Mech's groups themselves are in its `MECH` record's
/// configuration, where they always were.
pub const TAG_FIRE_MODES: [u8; 4] = *b"WGRP";
/// The names the player gave owned Mechs (tester feedback item 41, ADR
/// 0290), optional and independent as `LVRY` is: written only for an owned
/// Mech with a name, so a career without one is byte for byte what it was,
/// and kept verbatim by a build that predates it (an unknown chunk), so no
/// format bump. A save without it is a career whose Mechs go by their
/// designations, which is every save made before names.
pub const TAG_MECH_NAMES: [u8; 4] = *b"MNAM";
/// The names the player gave company Mechs whose wrecks wait on the salvage
/// pile (ADR 0290), optional and independent as `MNAM` is: written only when
/// a pending wreck has one, so a pile without one is byte for byte what it
/// was, and kept verbatim by a build that predates it (an unknown chunk), so
/// no format bump. Each record names its wreck by its place in the pile and
/// the fingerprint of its `SALV` body, so a record a build that predates the
/// chunk carried past its pile finds no wreck and is let go.
pub const TAG_SALVAGE_NAMES: [u8; 4] = *b"SNAM";
pub const TAG_HEAD: [u8; 4] = *b"HEAD";
pub const TAG_RULESET: [u8; 4] = *b"RULE";
pub const TAG_CAREER: [u8; 4] = *b"CARE";
pub const TAG_MECH: [u8; 4] = *b"MECH";
pub const TAG_CREW: [u8; 4] = *b"CREW";
pub const TAG_SUPPORT: [u8; 4] = *b"SUPP";
pub const TAG_ITEM: [u8; 4] = *b"ITEM";
pub const TAG_CONTRACT: [u8; 4] = *b"CONT";

const HEAD_VERSION: u16 = 1;
/// 2 appends the AI line-of-fire rule after the presentation group (ADR
/// 0035), and 3 the wreck clearance after that (ADR 0036), so each version's
/// body is an exact prefix of the next.
///
/// Version 4 appended ADR 0037's neutral-stance byte, which the review build
/// of 2026-09-23 wrote before that ADR was withdrawn the same night in favour
/// of the recovered record order flags. Its slot stays, written as zero and
/// read and discarded, so that 5, which appends the reticle rule (ADR 0038),
/// keeps every version an exact prefix of the next.
///
/// 6 appends the death explosion's card (ADR 0039), a presentation setting
/// stored after the rules because every version must stay a prefix of the
/// next; it is read into the presentation group.
///
/// 7 appends the flyers' contact rule (ADR 0041), and 8 the sprite corner
/// marks (ADR 0042), a presentation setting read into that group as 6 is;
/// 9 the Mech models (ADR 0043), another; 10 the view's pitch (ADR 0044),
/// another; 11 the HUD (the Enhanced HUD's E8), another.
///
/// 12 appends the ground relief (ADR 0048): its switch, a byte, and its
/// strength, an `f32`, the first version to append more than one byte. Both
/// presets keep it off at strength 1, so an older save takes that whatever
/// its column.
///
/// 13 appends the GPU world renderer's fan (ADR 0045), a presentation
/// setting read into that group as 6 is; a save that predates it takes its
/// preset's column.
///
/// 14 appends the missile lock's rule (ADR 0051); a save that predates it
/// takes its preset's column, as 2, 3, 5 and 7 do.
///
/// 15 appends the point lights' law (ADR 0052), a presentation setting read
/// into that group as 6 is; a save that predates it takes its preset's
/// column.
///
/// 16 appends where a mis-authored hull stands (wave 5, A5; the owner's Q1
/// and Q3), a rule realigned in both columns. A save that predates it
/// takes that; **a recording that predates it replays authored**, its
/// volumes where wave 4 left them ([`decode_ruleset`]).
///
/// 17 appends the mission music's soundtrack and its loop (ADR 0053; wave
/// 5, M5), two presentation bytes read into that group as 6 is; a save that
/// predates them takes its preset's column.
///
/// 18 appends the missile lock's sight line (ADR 0051, its sight-line
/// section; wave 5, F5); a save that predates it takes its preset's column,
/// and **a recording that predates it replays with the original's lock
/// through anything** ([`decode_ruleset`]).
///
/// 19 appends the smoke and fire cards (ADR 0054; wave 5, E5), a
/// presentation setting read into that group as 6 is; a save that predates
/// it takes its preset's column.
///
/// 20 appends whether Mechs pass through the nuke markers (the owner's
/// correction, 2026-10-14; C6), a rule passed through in both columns. A
/// save that predates it takes that; **a recording that predates it replays
/// with the markers solid**, as the original's sweep has them
/// ([`decode_ruleset`]).
///
/// 21 appends the NARC beacon (wave 5, F6; the owner's Q15), the original's
/// rule built late, planted in both columns; and from it the lock's sight
/// line is **Classic's column too** (his Q14), sparing a beacon's lock. A
/// career saved before it takes both, a Classic one saved at 18, 19 or 20,
/// which stored the original's lock as its column, included
/// ([`take_corrections`]); **a recording made before it replays as
/// flown**: no beacon planted, and Classic's lock through anything
/// ([`decode_ruleset`]).
///
/// 22 (wave 5, stage 2, K6) **appends nothing**: it
/// marks that the presentation's first five bytes were written under the
/// Classic column that takes the owner's corrections of 2026-10-14 (the
/// linear filter, the graded damage shade, the sorted effect depth). A
/// career saved before it whose presentation is the column of then,
/// [`Presentation::CLASSIC_UNCORRECTED`], was a Classic career and loads as
/// [`Presentation::CLASSIC`] ([`corrected_classic`]); any other keeps what it
/// recorded. **A recording or a launch keeps what it was flown with**: the
/// presentation reaches no checkpoint, and a replay draws what was flown.
///
/// 23 appends where a wreck's parts hang (wave 5, A6; the owner's Q23,
/// "correct it."), a rule gathered in both columns: `V_BAPRTA`'s stray part
/// hangs inside the truck. A save that predates it takes that; **a recording
/// that predates it replays with the part where the archive hangs it**
/// ([`decode_ruleset`]), since a thrown part is struck and splashed.
///
/// 24 appends the sky (wave 5, S7; the modern sky made Enhanced's), a
/// presentation setting read into that group as 6 is, its byte 0 for the
/// original's, 1 the remade (T5) and 2 the modern; a save that predates it
/// takes its preset's column, so an Enhanced career opens on the modern
/// sky. **A recording that predates it replays under the original's**,
/// which every flight drew unless a lever said otherwise ([`decode_ruleset`]).
///
/// 25 appends what a guided shot steers at and what its arrival delivers
/// (wave 5, M6; the owner's Q8 of stage 2, "Yes, lets do that."): the
/// original's in Classic and the sphere's centre in Enhanced, his option 3
/// after MC7's comparison. A save that predates it takes its column; **a recording
/// that predates it replays steering at the sphere's centre, with no
/// arrival** ([`decode_ruleset`]).
///
/// 26 appends the falls (wave 5, W7; the owner's Q62 and Q64), a
/// presentation setting as 24 is, its byte 0 for none, 1 the recovered
/// falls and 2 the modern pass with the rain maps' lightning; a save that
/// predates it takes its preset's column (Classic's the recovered falls, a
/// correction). **A recording that predates it replays with nothing
/// falling**, as every flight was drawn ([`decode_ruleset`]).
///
/// 27 appends what becomes of a section a loadout authors empty (wave 5,
/// A7; the owner's Q24 of stage 2b), its byte 0 for lost on the first tick
/// and 1 standing until struck: the original's in both columns, so a save
/// that predates it takes that and its preset is unchanged. **A recording
/// that predates it replays with such sections lost** — sig2scn1's two
/// turrets wrecked on the first tick — as every flight was flown
/// ([`decode_ruleset`]). The number is a placeholder of the A7 branch.
///
/// 28 appends when a disable objective is granted (wave 5, A8; the owner,
/// 2026-10-16), its byte 0 for the original's, at a missed waypoint leg's
/// deadline, and 1 also on the target's lost leg: the original's in Classic
/// and the lost leg in Enhanced, so a save that predates it takes its
/// column. **A recording that predates it replays under the original's**,
/// as every flight was flown ([`decode_ruleset`]). The number is a
/// placeholder of the A8 branch.
///
/// 29 (wave 5, R8; the owner's T1 and T3 of 2026-10-16) appends what the AI
/// does about the ground relief, its byte 0 for the recovered rules and 1
/// Enhanced's (fire held by a crest for two seconds sending an attacking
/// actor to close), Classic's and Enhanced's columns; and **moves
/// Enhanced's column onto the relief at strength 20**, whose switch and
/// strength version 12 already stores. A career saved before it takes its
/// column: the AI's rule, and, where it stored the relief as both columns
/// had it before (off at strength 1) and its rules are not Classic's, the
/// relief on at 20 ([`take_corrections`]); one that set the relief itself
/// keeps what it set. **A recording that predates it replays as flown**:
/// the relief as stored and the recovered AI ([`decode_ruleset`]). The
/// number is a placeholder of the R8 branch.
///
/// 30 (wave 5, V9; the owner's helicopter notes of 2026-10-18) appends three
/// bytes, each the same in both columns: the actor sweep's pair frame (0
/// the positions, 1 the origins for a pair with a vehicle in it, both
/// columns', 2 every pair's origins, the original's in full, a lever), the
/// flyer class Enhanced's give-way
/// reads (0 by the rest height, 1 by where the model is drawn), and what a
/// head kill does with the head (0 kept, 1 thrown, the original's). A save
/// that predates it takes them and its preset is unchanged. **A recording
/// that predates it replays as flown**: the positions, the rest height and
/// the head kept ([`decode_ruleset`]). The number is a placeholder of the
/// V9 branch.
/// 31 (wave 5, W10; the owner, 2026-10-18: "we should fix it and have them
/// properly settled on the ground", "yes, they should be fixed for classic
/// too.") appends where a structure the archive places off the ground
/// stands, its byte 0 for as authored and 1 settled: settled in both
/// columns, so a save that predates it takes that and its preset is
/// unchanged. **A recording that predates it replays with `sig2scn1`'s
/// cooling towers and transformer 1.42 m up**, where the archive places
/// them ([`decode_ruleset`]), since their colliders, support and bodies
/// move. The number is a placeholder of the W10 branch.
/// 32 (wave 5, V10; the owner's Q14 and Q3 of stage 5) appends two bytes,
/// each the same in both columns: what becomes of a flyer killed in the air
/// (0 it hovers where it died, both original builds'; 1 it falls whole and
/// comes apart where it lands, the correction), and whether the
/// ground-follow band holds a Mech to a cliff's face (0 it follows, this
/// project's before; 1 off a descent steeper than 45 degrees it falls by
/// the map's gravity, both builds'). A save that predates it takes them and
/// its preset is unchanged. **A recording that predates it replays as
/// flown**: the wreck hovering and the band following the face
/// ([`decode_ruleset`]). The number is a placeholder of the V10 branch.
/// 33 (wave 5, W11; the owner's Q20 of stage 5, "check through the maps to
/// find any other floating structures and properly settle them upon the
/// ground also", and his Q4, buz1's two "in both classic and enhanced
/// modes") appends nothing: version 31's byte takes a third value, 2, every
/// structure the table names settled, both columns'. A save that predates
/// it and stored 1 (settled, the column of then) takes the column, so its
/// preset is unchanged. **A recording that predates it and stored 1
/// replays with `sig2scn1`'s plant alone settled** ([`decode_ruleset`]),
/// every other structure where the archive places it. The number is a
/// placeholder of the W11 branch, numbered 33 at the pick after V10's 32.
/// 34 (wave 5, W12; the owner's Q4 of stage 5 and his words after the
/// research, "making it just a hundred or so meters high ... lets make it
/// both ... I'll own that choice") appends where `buz1scn1`'s mesa stands, 0
/// for as authored (1,859 m, both original builds') and 1 lowered (100 m,
/// the play lowered with its top): lowered in both columns, so a save that
/// predates it takes that and its preset is unchanged. **A recording that
/// predates it replays on the tall mesa** ([`decode_ruleset`]), since the
/// top's support, its structures, the paths, the markers and the actors
/// move. The number is a placeholder of the W12 branch.
/// 35 (wave 5, W13; the owner's Q14 of stage 6, "yes, the wol trees and
/// gra1's boat need to be settled.") appends nothing: version 31's byte
/// takes a fourth value, 3, every structure the table names settled with
/// `wol1scn1`'s, `wol3scn1`'s and `wol5scn1`'s trees and `gra1scn1`'s boat,
/// both columns'. A save that predates it and stored 2 (the column of then)
/// takes the column, so its preset is unchanged. **A recording that
/// predates it and stored 2 replays with the trees and the boat where the
/// archive places them** ([`decode_ruleset`]). The number is a placeholder
/// of the W13 branch.
/// 36 (wave 5, V11; the owner's note 3 and his "Agreed." on splash, his Q3
/// and Q2 of stage 6 on a wreck's fire, his note 1 on the rotor) appends
/// three bytes. Two are rules: where a splash
/// measures an actor from (0 its position, this project's before; 1 its
/// origin, both builds') and where a wreck's fire burns (0 where the death
/// lit it, only a falling flyer's following it and lapsing, V10's; 1 every
/// wreck's following it and a falling flyer's held until it lands), 1 in
/// both columns, so a save that predates it takes that and its preset is
/// unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]). The third is the presentation group's rotor (0 the
/// 8-bit build's flipbook, Classic's; 1 the spun blades, Enhanced's; 2 the
/// remade blur); a save or recording that predates it takes its look's
/// column. The same version moves Classic's sound pan to the
/// soft law (his Q19, a correction; no byte): a Classic career saved before
/// it takes the column ([`take_corrections`]). The number is a placeholder
/// of the V11 branch, numbered 36 at the pick after W13's 35.
/// 37 (wave 5, L10; the owner's Q10 of stage 6, "correct his routing there
/// or smooth that edge") appends how an AI actor's avoidance probe meets a
/// slope, 0 level from its feet (both original builds') and 1 raised and
/// tilted along the ground ahead: level in Classic's column, the ground in
/// Enhanced's, so a save that predates it takes its column. **A recording
/// that predates it replays with the level probe** ([`decode_ruleset`]),
/// since every AI actor's route over a slope moves. The number is a
/// placeholder of the L10 branch (its 35), numbered 37 at the pick after
/// W13's 35 and V11's 36.
/// 38 (wave 5, G8; the owner's aside under stage 6's Q11, spa2's carrier,
/// cages and harpoons, "we will still need to fix these issues as they are
/// bugs regardless") appends the path tasks' rules, 0 for as before and 1
/// corrected (a steep climb pitched by `atan2`, the fly-on measured in the
/// runtime frame, spa2's cages letting go as they rise): corrected in both
/// columns, so a save that predates it takes that and its preset is
/// unchanged. **A recording that predates it replays as before**
/// ([`decode_ruleset`]), since the moving colliders and supports move. The
/// number is the G8 branch's placeholder, kept at the pick after L10's 37.
/// 39 (wave 5, D6; the owner's option 1 after the stage 7 research,
/// "medium as the default, old Enhanced careers' 2.0 becoming 1.0, and the
/// setting per career. is fine with me.") appends the original's difficulty,
/// 0 EASY, 1 MEDIUM, 2 HARD (`mw2dif.cfg` byte `+5`'s values) and 3 none:
/// MEDIUM in both columns, so a save that predates it takes MEDIUM, and an
/// Enhanced career that stored 2.0 takes 1.0 with it ([`take_corrections`]),
/// Enhanced's durability having become 1.0 at the same version. **A
/// recording that predates it replays with no multiplier and its own
/// stored durability** ([`decode_ruleset`]), since every fight moves. The
/// number is a placeholder of the D6 branch, numbered 39 at the pick after
/// G8's 38.
/// 40 (wave 5, D7; the owner's Q4 and Q2 of stage 7, "Yes, with the
/// original's measure." and "Yes, the same as enhanced.") appends how far a
/// splash reaches, 0 the farthest corner from the effect model's origin
/// and 1 the model's stored sphere, both builds' (`mercs_sim::splash_sphere`):
/// the stored sphere in both columns, so a save that predates it takes that
/// and its preset is unchanged. **A recording that predates it replays with
/// the corner from the origin** ([`decode_ruleset`]), since every splash's
/// reach moves. The same version moves **any career that stored 2.0** to
/// 1.0, a Custom one included ([`take_corrections`]). The number is a
/// placeholder of the D7 branch.
/// 41 (wave 5, B12; the owner's note 3 of stage 7, "only apply the thermal
/// optics filter to anything visible through the cockpit glass", Enhanced
/// only) appends the presentation group's thermal view, 0 the original's
/// whole picture (Classic's) and 1 through the remade cockpit's glass
/// (Enhanced's); a save or recording that predates it takes its look's
/// column, as the rotor does. The number is a placeholder of the B12
/// branch, numbered 41 at the pick after D7's 40.
/// 42 is V12's placeholder, which appends nothing (V12 took no `RULE`).
/// 43 (wave 5, G9; the owner's Q20 of stage 7 on spa2, "Show them once they
/// land", the carrier "flying off at an impossible speed", the fighters
/// that "take a very long time to get to the fight") appends two bytes: the
/// AI actors' gravity, 0 standard and 1 the map's (both builds'), and spa2's
/// drop, 0 as before and 1 corrected (a Merc Mech shown to the player once
/// it lands, the carrier leaving level at its cruise speed). Both are the
/// same in both columns, so a save that predates them takes them and its
/// preset is unchanged. **A recording that predates them replays as
/// flown** ([`decode_ruleset`]), since every AI actor on a map whose
/// gravity is not 1.0 moves. The number is the G9 branch's placeholder,
/// kept at the pick after B12's 41.
/// 44 (wave 5, W14; the owner's Q9 of stage 7, "some broken and unclosed
/// geometry along the western side of the mesa, and some of the pits on
/// top of the mesa have flat planes overlapping ramped lips of the pit ...
/// the runway can also be lowered a bit") appends nothing: version 34's
/// byte takes a third value, 2, `buz1scn1`'s mesa lowered and mended (its
/// walls closed, its pits one surface, its runway 3 cm over the top), both
/// columns'. A save that predates it and stored 1 (lowered, the column of
/// then) takes the column, so its preset is unchanged. **A recording that
/// predates it and stored 1 replays on W12's lowered mesa**
/// ([`decode_ruleset`]), since the pits' support and colliders and the
/// runway's support move. The number is the W14 branch's placeholder, kept at the pick after
/// G9's 43.
/// 45 is P10's placeholder, which appends nothing (P10 took no `RULE`).
/// 46 (wave 5, G10; the owner's note 1 of stage 7, "On gra1scn1 all enemy
/// mechs and vehicles fall out of the sky at mission start, about 300 m up.
/// ... we should fix this either way") appends one byte: what a spawn above
/// its ground does, 0 left to fall (both builds' drop) and 1 set down on its
/// support before its first update. It is the same in both columns, so a
/// save that predates it takes it and its preset is unchanged. **A recording
/// that predates it replays as flown** ([`decode_ruleset`]), since every
/// actor that started in the air moves. The number is the G10 branch's
/// placeholder, kept at the pick after W14's 44.
/// 47 and 48 append nothing (D8 took no `RULE`; R10's placeholder 47
/// became 50 at its pick). 49 (wave 5, G11; the owner's Q10 of stage 8, spa2's last two
/// fighters circling the station in their unstick and dying "credited to
/// another actor": "yes") appends one byte: which actors the manoeuvre
/// selection's jump gate asks about, 0 every class (this project before it)
/// and 1 a Mech alone (both builds' class test). It is the same in both
/// columns, so a save that predates it takes it and its preset is
/// unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]), since an aircraft attacking a static object
/// manoeuvres otherwise. The number is the G11 branch's placeholder.
/// 50 (wave 5, R10; the owner's Q12 and Q21 of stage 7, Dead-Eye "still
/// slows down and struggles a bit at the lip" on tra3 and bet4's vehicles
/// "terrible at navigating around the buildings") appends one byte: how the
/// AI steers round an obstacle, 0 the recovered pass and 1 round it at its
/// speed. Recovered in Classic's column and round in Enhanced's, so a save
/// that predates it takes its column. **A recording that predates it
/// replays as flown** ([`decode_ruleset`]), since every AI actor that meets
/// an obstacle steers differently. The number is the R10 branch's
/// placeholder 47, renumbered at the pick after G11's 49.
/// 51 (wave 5, B13; the owner's Q13 of stage 8, Enhanced's column to take
/// the remade Mechs wherever a chassis has a package: "yes") appends
/// nothing: version 9's byte keeps its two values, and Enhanced's column
/// moves to `MechModels::Remade` (which already draws the archive's for a
/// chassis with no package), as version 22 moved Classic's and appended
/// nothing. **A career on Enhanced's column moves with it** (the owner's
/// Q22 of stage 9, "yes"; B14, [`take_corrections`]): an Enhanced career
/// saved at 9 to 50 stored the archive's as its column and loads with the
/// remade, still Enhanced; one whose presentation was otherwise Custom, or
/// one saved at 51 or later, keeps what it stored. One saved before 9
/// stored nothing and takes its preset's column, as every setting a save
/// predates does. **A recording made before version 9 replays with the
/// archive's Mechs** ([`decode_ruleset`]), which every column drew until
/// 51, and a later one with what it stored. The number is the B13
/// branch's placeholder 50, renumbered at the pick after R10's 50.
/// 52 (wave 5, G12; the owner's note on mcc1scn1 in stage 9, the mission
/// not ending with both primaries done when the optional meeting at Nav
/// Alpha was not made, and "So classic needs the fix too.") appends one
/// byte: whether the mission tables' repairs apply, 0 the tables as
/// authored (both builds, and this project before it) and 1 repaired
/// (mcc1's hidden Nav Beta no longer holds the end). It is the same in both
/// columns, so a save that predates it takes it and its preset is
/// unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]), since its mission may end where it did not. The
/// number is the G12 branch's placeholder.
/// 53 appends nothing in this branch (W15's placeholder, beside it).
/// 54 (wave 5, R11; a placeholder) appends two bytes: **where an actor
/// authored inside a building starts**, 0 as authored (both builds) and 1
/// beside it (the owner's Q10 of stage 9, "Start beside them under
/// enhanced."; Enhanced's column, and Classic's since R11's follow-up, "lets
/// fix it for classic too", a column change that appends nothing); and
/// **which side of a new
/// obstacle the recovered avoidance pass turns to**, 0 toward its centre
/// (both builds) and 1 the clear side (both columns, a correction: his Q11,
/// "we'll treat this as a bug fix for Classic as well"). A save that
/// predates it takes its preset's column for both, and its preset is
/// unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]): the start as authored and the centre's side.
/// 55 (wave 5, W15; its placeholder 53, renumbered at the pick after
/// R11's 54; the owner's notes to stage 9's Q19, mcc1's destroyed wall
/// sections that "continue to block the player (and other mechs)", and
/// Q18, spa3's cave walls pushed through and an AI on "the platform above
/// the cave"; "classic needs the fix too") appends one byte: what the
/// world's collision takes, 0 a destroyed static still swept and stood on
/// and a polygon of either facing stood on (this project before it) and 1
/// both builds' (a destroyed static gone, a polygon stood on from above).
/// It is the same in both columns, so a save that predates it takes it and
/// its preset is unchanged. **A recording that predates it replays as
/// flown** ([`decode_ruleset`]), since an actor that meets a destroyed
/// static or stands under an overhang moves otherwise.
/// 56 (wave 5, R11's follow-up; a placeholder; the owner on R11's numbers:
/// "Lets see how classic goes with R10's 'hold the course while the goal is
/// blocked' as well") appends one byte: **whether the recovered avoidance
/// pass holds its course while its goal is behind the obstacle**, 0 handed
/// back (both builds) and 1 held (R10's item 4). It is the same in both
/// columns, so a save that predates it takes it and its preset is
/// unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]), since every AI actor handed back at an obstacle
/// moves otherwise.
/// 57 (wave 5, R11's second follow-up; a placeholder; the owner on bet4's
/// Armored Scout: "if it's proving to give a better result then yes")
/// appends one byte: **how far the recovered avoidance pass's probes
/// reach**, 0 every probe from the actor's centre (both builds) and 1 past a
/// ground actor's size where its probe is no longer than it (R10's item 1,
/// narrowed). It is the same in both columns, so a save that predates it
/// takes it and its preset is unchanged. **A recording that predates it
/// replays as flown** ([`decode_ruleset`]).
/// 58 appends nothing here (stage 11's G13 took it at launch and appends
/// at 61, after D9's and R12's).
/// 59 (wave 5, D9; a placeholder; the owner's flamer note of 2026-10-22)
/// appends one byte: **what a splash does with its record's heat**, 0 into
/// the struck Mech's heat (this project's before) and 1 to a field nothing
/// reads (both builds). It is the same in both columns, so a save that
/// predates it takes it and its preset is unchanged. **A recording that
/// predates it replays as flown** ([`decode_ruleset`]): every fire a flamer
/// or an inferno set heated the Mech it rode.
/// 60 (wave 5, R12; a placeholder; the owner's Q4 of stage 10, sig3's
/// player inside authored terrain geometry, "Yes, classic too.", and Q15,
/// bet3's Panther "out on a main road") appends one byte: **which starts
/// the first step moves clear**, 0 a start inside a building's box, a metre
/// beside it (R11's) and 1 a start inside any geometry, clear of it on its
/// ground. It is the same in both columns, so a save that predates it takes
/// it and its preset is unchanged. **A recording that predates it replays
/// as flown** ([`decode_ruleset`]), since every start it moves stands
/// elsewhere.
/// 61 (wave 5, stage 11's G13; a placeholder; the owner on spa3scn1 and
/// bet3scn1, both presets: "killing all three hostile mechs on spa3scn1
/// isn't ending the mission") appends one byte: **how a mission record that
/// bound no target is answered**, 0 kept pending (this project before), 1
/// on its first evaluation, success for every kind but protect, which
/// fails (both builds), and 2 the same but a protect asked as one with
/// nothing lost and mcc7's POW Barracks bound (the owner's correction, both
/// presets). It is the same in both columns, so a save that
/// predates it takes it and its preset is unchanged. **A recording that
/// predates it replays as flown** ([`decode_ruleset`]), since spa3's and
/// bet3's endings and every record that bound nothing move otherwise.
/// 62 (wave 5, R12's follow-up; a placeholder; the owner's "Yes, I think that
/// makes sense also." to keeping the AI's jumps out of a gap narrower than it
/// can turn in) appends one byte: **where an AI jump may carry the actor**, 0
/// anywhere its jet pushes it (both builds) and 1 not into a building that
/// would drop it in such a gap. It is the same in both columns, so a save
/// that predates it takes it and its preset is unchanged. **A recording that
/// predates it replays as flown** ([`decode_ruleset`]).
/// 63 (wave 5, R13; a placeholder; the owner's Q4 and Q5 of stage 10;
/// its bytes after R12's 62) appends three bytes: **how fast a class 8
/// craft's height moves**, 0 at 300 units a tick (this project's before)
/// and 1 at its climb rate; **what a fighter waiting in the air does**, 0
/// standing still (both builds), 1 a circle for the fighters alone and 2
/// a circle for the fighters and the aerodyne DropShips (the owner's
/// answer on the DropShips); **when a flying craft
/// re-probes its way**, 0 at both builds' cached refresh and 1 at the
/// player's cadence. Each is the same in both columns, so a save that
/// predates them takes them and its preset is unchanged. **A recording
/// that predates them replays as flown** ([`decode_ruleset`]).
/// 64 (wave 5, R14; a placeholder; the owner's "I agree. Lets fix it now as
/// it's own lane before the flight build." to correcting the formation
/// misread; its byte after R13's 63) appends one byte: **which frame a
/// formation slot is turned in**, 0 the archive's turned by the scene's
/// heading (this project's misread from 2026-09-12, every member mirrored
/// across its group's facing) and 1 the scene's, with its marker (where
/// both builds put every member). It is the same in both columns, so a save
/// that predates it takes it and its preset is unchanged. **A recording
/// that predates it replays as flown** ([`decode_ruleset`]): its every
/// formation member and wingman stands where it was flown.
/// 65 (wave 5, D10; a placeholder; the owner's Q1 of stage 11, "we should
/// set a maximum cap of 90 for how high a flamer is able to bring another
/// mech's heat", and "Yes, classic too for the flamer's 90 cap."; its byte
/// after R14's 64) appends one byte: **how high a flamer or a PPC may bring
/// a struck Mech's heat** (the PPCs since D10b, the owner: "Yes, cap them at
/// 90 if so also."; no new byte), 0 uncapped (both builds' rule and this
/// project's before) and any other value the cap in whole heat (90, the
/// owner's, in both columns). It is the same in both columns, so a save
/// that predates it takes it and its preset is unchanged. **A recording
/// that predates it replays as flown** ([`decode_ruleset`]): every flamer's
/// and PPC's hit whole.
/// 66 (wave 5, R15; a placeholder) gives **62's byte a third value**, 2,
/// R12's rule by a cheap test (the owner's Q7 of stage 11: "A cheaper
/// version is preferable. The math can be crude, as long as it gets the job
/// done"), both columns' now; 1 stays R12's three-second forecast, so a
/// recording made at 62 to 65 replays exact. **A career saved before it
/// that stored the forecast**, both columns' then, takes the probe
/// ([`take_corrections`]). And it appends two bytes, after D10's 65 (the
/// owner's Q6c of stage 11, bet2's friendly tank, and "Both."): **when
/// bet2's friendly tank takes an order that sends it somewhere**, 0 once it
/// is out of the excursion it holds (both builds') and 1 as the order
/// comes; and **what its armour is**, 0 its chassis' own (both builds'),
/// 1 doubled (R15's first build) and 3 to 255 that many times (R15r: 20 in
/// both columns; 2 is no value). Each is the same in both columns, so a save that predates
/// them takes them and its preset is unchanged. **A recording that predates
/// them replays as flown** ([`decode_ruleset`]): the tank held in its fight
/// on its own armour.
/// 67 (wave 5, stage 12's R16; a placeholder; the owner on lut4's three
/// shut-down Mechs, "Yes, I'm quite sure that they should", and on wol1's
/// Clan Mechs and the rescue helicopter, "I think that they should, but only
/// if they're not already engaging the player", Classic too) appends two
/// bytes, after R15's 66: **how a group the table holds powered down
/// wakes**, 0 as authored (both builds: lut4's ravine group asleep until
/// its 100-second record) and 1 lut4's ravine group held as a `0x400` hold,
/// waking on sight (R16r, the same value: lut4's other two dormant groups and
/// lut2's and lut5's timed holds too); and **whether wol1's defenders engage
/// the rescue helicopter on their own**, 0 only by the table's order (both
/// builds) and 1 each sighting it inside its own range while not engaging
/// (R16r, the same value: never while a hostile is inside that range, and
/// turning from it on one that comes inside). Each is the same in both columns, so a save
/// that predates them takes them and its preset is unchanged. **A recording
/// that predates them replays as flown** ([`decode_ruleset`]).
/// 68 (wave 5, G15r; a placeholder; the owner of gra3scn1's bribe, "Yes,
/// fix the hole."; its byte after R16's 67) appends one byte: **whether the
/// mission tables' dependency repairs apply**
/// (`mercs_sim::objective_repairs::REWIRES`, gra3's deserter on Nav Alpha
/// taking the bribe), 0 authored (both builds' tables and this project's
/// before) and 1 corrected (both columns). It is the same in both columns,
/// so a save that predates it takes it and its preset is unchanged. **A
/// recording that predates it replays as flown** ([`decode_ruleset`]): the
/// tables as authored.
/// 69 (wave 5, R17; a placeholder; the owner's Q2 of stage 11, "a rule
/// change exception for both enhanced and classic modes on that particular
/// map"; its byte after G15r's 68) appends one byte: **how fast spa3's
/// actors move**, 0 both builds' (every actor's movement over the
/// station's 0.3 g), 1 the ground maps' (over 1.0 g, both columns) and 2 to
/// 99 that share of both builds' speed in hundredths (a lever's trial);
/// 100 to 255 are no value. It is the same in both columns, so a save that
/// predates it takes it and its preset is unchanged. **A recording that
/// predates it replays as flown** ([`decode_ruleset`]): spa3 at both
/// builds' pace.
/// 70 (wave 5, R18; a placeholder; its byte after R17's 69) gives **63's
/// patrol byte a fourth value**, 3: the fighters clear their ring (the
/// owner: "ensuring that they fly above the standing height of the
/// dropshop on the map? if that's what you mean then yes"), both columns'
/// now; 2 stays R13's aerodynes, so a recording made at 63 to 69 replays
/// exact, and **a career saved before it that stored the aerodynes**, both
/// columns' then, takes the clear ring ([`take_corrections`]). And it
/// appends one byte (the owner's Q8 of stage 11): **where a class 8
/// craft's smoke leaves it**, 0 at the nose (this project's misread) and 1
/// behind its engines (both builds'), the same in both columns, so a save
/// that predates it takes it and its preset is unchanged. **A recording
/// that predates it replays as flown** ([`decode_ruleset`]): the smoke at
/// the nose, whose shed decides draws of the random stream at the edge of
/// the viewer's reach.
/// 71 (wave 5, R19; a placeholder; the owner, told both builds count the
/// player as attacking a Mech when his shot hits it or he touches it:
/// "Yes."; its byte after R18's 70) appends one byte: **when the player
/// counts as attacking an actor**, 0 the stand-in's reticle on a tick he
/// fired (this project's before) and 1 both builds' mark, the actor his
/// shot last struck or the opposing actor he last touched, a fleeing actor
/// let go (both columns). It is the same in both columns, so a save that
/// predates it takes it and its preset is unchanged. **A recording that
/// predates it replays as flown** ([`decode_ruleset`]): the reticle's
/// stand-in.
/// 72 (wave 5, R15t; a placeholder; the owner's Q3 and 3b of stage 12: "We
/// need these three hostiles to not flee under any cirumstances, else they
/// botch the mission."; its byte after R19's 71) appends one byte:
/// **whether bet2's three LBTs may withdraw into flee**, 0 the authored
/// withdrawal once none of their weapons can fire (both builds' and this
/// project's before) and 1 never (both columns). It is the same in both
/// columns, so a save that predates it takes it and its preset is
/// unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]): the withdrawal.
/// 73 (wave 5, R18b; a placeholder; the owner's Q15 of stage 12, "they
/// should probably climb out as they're not VTOL designs") appends nothing
/// after R15t's 72:
/// it gives **63's patrol byte a fifth value**, 4: the fighters climb out
/// along their ring, both columns' now; 3 stays R18's straight climb, so a
/// recording made at 70 to 72 replays exact, and **a career saved before
/// it that stored the clear ring**, both columns' then, takes the climb
/// out ([`take_corrections`]).
/// 74 (wave 5, R17b; a placeholder; the owner, told both builds throw a
/// debris card 1/g as fast and let it fall at the map's gravity: "Follow
/// both originals."; its byte after R15t's 72, 73 appending none) appends one
/// byte: **how a debris mover throws and falls**, 0 as at 1 g on every map
/// with the mover dropped with its slot (this project's before) and 1 both
/// builds', thrown 1/g as fast, falling at the map's gravity and carrying
/// its hidden card past its slot (both columns). It is the same in both
/// columns, so a save that predates it takes it and its preset is
/// unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]): the movers draw from the simulation's stream.
/// 75 (wave 5, R15u; a placeholder; after R17b's 74; the owner on bet2's
/// tank: "It has a turret, so it should be aiming that at the hostiles and
/// fighting back while moving in the player's direction", then "test it at
/// 1.5x armour perhaps") appends nothing: **66's tank drive byte takes a
/// fourth value, 3**, its turret fighting on its way with its bins filled
/// back to the rounds it was built with as its order sends it (both
/// columns), and **66's armour byte counts its rear-as-front factor in
/// quarters too**: 128 + k stays k whole times for k 1 to 31 (R15s's 132,
/// four times), and 160 to 255, whole factors 32 to 127 before 75, are
/// 159 + q from it, q quarters (x0.25 to x24). A career saved before it
/// that stored 2, both
/// columns' then, takes 3 ([`take_corrections`]), so its preset is
/// unchanged. **A recording that predates it replays as flown**: 2, the
/// turret with whatever rounds its fight left it, and its whole factor.
/// 76 (wave 5, R18d; a placeholder; the owner on R18c's moves for big1's
/// fighter 4: "option B is fine as long as the craft has enough clearance
/// between the buildings to take off cleanly without hitting anything. If
/// furhter repositioning is required to achieve that outcome, do it.")
/// appends nothing after R15u's 75: it gives **60's spawn clear byte a
/// third value**, 2: R12's starts clear, and a fighter that starts inside
/// scenery on the nearest ground from which its whole take-off is clean,
/// both columns' now; 1 stays R12's with the fighters as authored, so a
/// recording made at 60 to 75 replays exact, and **a career saved before it
/// that stored R12's rule**, both columns' then, takes the fighters' start
/// ([`take_corrections`]).
/// 77 (wave 5, R19s; a placeholder; the owner, of both builds' two other
/// writes of the order flags: "Yes, build those too as a recovery."; its
/// byte after R17b's 74, R15u's 75 and R18d's 76 appending nothing) appends
/// one byte: **whether the state entry makes both builds' two other writes
/// of the order flags**, `dead`'s latch and the player's group's mask, 0
/// neither (this project's before) and 1 both (both columns). It is the
/// same in both columns, so a save that predates it takes it and its preset
/// is unchanged. **A recording that predates it replays as flown**
/// ([`decode_ruleset`]): neither write.
/// 78 (wave 5, R17c; a placeholder; the owner, told both builds let a card
/// rise through spa3's cave roof: "Agreed, stop cards at the roof, but do so
/// for both enhanced and classic, as it reads as a bug otherwise."; its byte
/// after R19s's 77; then "Bounce actually.") appends one byte: **whether a
/// rising debris mover bounces off the underside of scenery**, 0 through it
/// (both builds' and this project's before) and 1 reflected off it (both
/// columns). It is the same in both columns, so a save that predates it
/// takes it and its preset is unchanged. **A recording that predates it
/// replays as flown** ([`decode_ruleset`]): a reflected card lands at other
/// ticks, and each landing tosses the simulation's coin.
/// 79 (the owner's tuning of bet2's tank, 2026-10-25: "find the sweet spot
/// where it's armour multiplier is low enough that it it does die in the
/// fight against the three hostile vehicles ... but stays alive for long
/// enough for the player to get to it"; then "have it change target to
/// dispense half of it's AC10 payload into one of the LBT's and the other
/// half into a second") appends nothing: **66's tank drive byte takes 7**,
/// its fight split between two LBTs with no rounds back on its way
/// (Enhanced's), and the columns part: Classic half its rounds back (5) at
/// x1.75, Enhanced the split at x5.25. A career saved before it that stored
/// both columns' armed drive at four times takes its column's
/// ([`take_corrections`]), so its preset is unchanged. **A recording that
/// predates it replays as flown**: the armed drive at four times.
/// 80 (the owner, 2026-10-25, on two Mechs bumping as both builds do:
/// "Classic too"; stage 5's Q16, "We'll note it for a later lane") appends
/// nothing: **30's pair frame byte takes 2 in both columns**, every pair
/// compared at its two origins, where 30 to 79 took 1, the origins only for
/// a pair with a vehicle in it. A career saved before it that stored 1,
/// both columns' then, takes 2 ([`take_corrections`]), so its preset is
/// unchanged. **A recording that predates it replays as flown**: two Mechs
/// at their positions.
/// 81 (wave 5; a placeholder; the owner's retiming of Gauss rifles, PPCs and
/// autocannons for Enhanced; its byte after R17c's 78, 79 and 80 appending
/// none) appends one byte: **how a mounted weapon class is paced**, 0 the
/// records as recovered (Classic's column) and 1 retimed (Enhanced's). It
/// parts the columns, so a save that predates it takes its column's, as the
/// tank does, and its preset is unchanged. **A recording that predates it
/// replays as flown** ([`decode_ruleset`]): the records as recovered.
/// 82 (the city uplift's layer 3, ADR 0108; the owner's raised roof tiers
/// for Enhanced) appends one byte: **the city roofs' tiers**, 0 bare
/// (Classic's column) and 1 raised as `mercs_terrain::roofs`'s
/// `TIER_VERSION` 1 lays them out (Enhanced's); a later layout takes a new
/// value, so a recording keeps the tiers it was flown with. It parts the
/// columns, so a save that predates it takes its column's, and its preset is
/// unchanged. **A recording that predates it replays as flown**: bare.
/// 83 (the Mech IK plan's M1, ADR 0109) appends one byte: **how a Mech's legs
/// are drawn**, 0 the recovered cycle (Classic's column) and 1 planted
/// (Enhanced's). Presentation only. It parts the columns, so a save that
/// predates it takes its column's and its preset is unchanged; a recording
/// that predates it replays as flown, recovered.
/// 84 (the multiplayer plan's phase 1, ADR 0111) appends one byte: **whose
/// random stream the cosmetic draws take**, 0 the simulation's (both
/// columns') and 1 the presentation's (a net game's). It parts nothing: a
/// save or a recording that predates it takes the simulation's.
/// 89 (ADR 0124; 85 to 88 are other branches' numbers and append nothing
/// here) appends one byte: **whether a lifting jet's climb survives the
/// ground snap**, 0 the original's snap and 1 the climb (both columns').
/// It parts nothing, so a save that predates it takes the climb and its
/// preset is unchanged. **A recording that predates it replays as flown**:
/// the original's snap.
/// 93 (ADR 0128; 90 to 92 are other branches' numbers and append nothing
/// here) appends one byte after 89's: **whether a slow walk-off is pushed
/// out from the face it left**, 0 the original's drop (Classic's column)
/// and 1 the push (Enhanced's). A save that predates it takes its column's
/// value, so no older save changes preset. **A recording that predates it
/// replays as flown**: the original's drop.
/// 94 (ADR 0163) appends one byte after 93's: **whether a missile that has
/// passed its target lets go of it**, 0 both builds' crawl (Classic's
/// column) and 1 the let-go (Enhanced's). A save that predates it takes its
/// column's value, so no older save changes preset. **A recording that
/// predates it replays as flown**: the crawl.
/// 95 (ADR 0167; its byte was placed after 93's before 94 had one, and now
/// stands after 94's) appends one byte: **how a body hit picks its torso**, 0 the
/// roll this project salted from the tick and 1 both builds' draw off the
/// shared stream (both columns'). It parts nothing, so a save that
/// predates it takes the draw and its preset is unchanged. **A recording
/// that predates it replays as flown**: the salted roll. Its **second
/// byte** (round nine's vehicle-muzzles; 95 was released nowhere, so it took
/// no number of its own): **whether a weapon whose muzzle hangs under a
/// thrown part fires on**, 0 both builds' rule (it fires on) and 1 the
/// owner's (destroyed with the part; both columns'). It parts nothing, so a
/// save that predates 95 takes the destruction; **a recording that predates
/// 95 replays as flown**: the weapon fires on.
/// 96 (ADR 0176; the owner's balance pass, Enhanced only) appends nothing:
/// **81's weapon pace byte takes 2**, the retiming with the balance pass's
/// rows laid over it (`mercs_sim::weapons::REBALANCED`), Enhanced's column,
/// where 81 to 95 took 1 there. A career saved before it that stored the
/// retiming, Enhanced's column then and never Classic's, takes the balance
/// pass ([`take_corrections`]), so its preset is unchanged. **A recording
/// that predates it replays as flown**: retimed. None stored 2 before 96;
/// it is read at any version from 81, as 79's tank drive's 7 is.
/// 97 (ADR 0177) appends one byte after 95's two: **where a weapon in a
/// location its chassis authors no muzzle for fires from**, 0 the stand-in
/// height and 1 its side pair's muzzle, else the aim node (both columns').
/// It parts nothing, so a save that predates it takes the borrowed muzzle.
/// **A recording that predates it replays as flown**: the stand-in.
/// 98 (ADR 0178; the original's rule, both presets) appends one byte
/// after 97's: **which body location a weapon is mounted in**, 0 the first
/// location whose critical codes hold it (this project before it) and 1
/// both builds' `MEK` join, the last, a leg weapon stored as its side
/// torso (both columns'). It parts nothing, so a save that predates it
/// takes the original's join. **A recording that predates it replays as
/// flown**: the first match.
/// 99 (ADR 0174; the owner's, both presets) appends one byte after 98's:
/// **whether the drive feels the slope it walks on**, 0 level (this
/// project before it, as the 8-bit build's term rounds to zero) and 1
/// gravity's pull along the heading's slope (both columns'). It parts
/// nothing, so a save that predates it takes the pull and its preset is
/// unchanged. **A recording that predates it replays as flown**: level.
/// 100 (ADR 0199; the owner's, Enhanced only) appends one byte after 99's:
/// **whether a guided missile leads its target**, 0 the original's pursuit
/// (Classic's column) and 1 the lead, where the target will be when the
/// missile arrives (Enhanced's). A save that predates it takes its
/// column's. **A recording that predates it replays as flown**: pursuit.
/// 101 (ADR 0204; the owner's, Enhanced only) appends one byte after
/// 100's: **whose bursts the spawner's crowd counts for the splash**, 0 one
/// crowd shared by every launcher, the original's (Classic's column), and 1
/// each launcher's own, so launchers fired together add up (Enhanced's). A
/// save that predates it takes its column's. **A recording that predates it
/// replays as flown**: shared.
/// 102 (ADR 0203; the owner's, both presets) appends one byte after 101's:
/// **how a standing box collider turned off the world's axes is
/// measured**, 0 the world box of its turned vertices, both builds', and 1
/// the box along its own axes, the piece it draws (both columns'). It
/// parts nothing, so a save that predates it takes the own frame and its
/// preset is unchanged. **A recording that predates it replays as flown**:
/// the world box.
/// 103 (ADR 0205; the owner's range pass, item 14 as he answered it,
/// Enhanced only) appends nothing: **81's weapon pace byte takes 3**, the
/// balance pass with the range pass's rows laid over it
/// (`mercs_sim::weapons::RANGED`: the LRMs and SRMs on the original's
/// cycles, the PPCs at the recovered bolt), Enhanced's column, where 96 to
/// 102 took 2 there. A career saved before it that stored the balance
/// pass, Enhanced's column then and never Classic's, takes the range pass
/// ([`take_corrections`]), so its preset is unchanged. **A recording that
/// predates it replays as flown**: rebalanced. None stored 3 before 103;
/// it is read at any version from 81, as 96's 2 is.
/// 104 (ADR 0210; the owner's "Enhanced only, RULE 104") appends one byte
/// after 102's: **what a shot under the floor plane meets where no surface
/// is within the support's band**, 0 the plane at `y = 0`, both builds'
/// (Classic's column), and 1 the relief's own height under the shot
/// (Enhanced's), so a shot over a relief basin more than 10 m deep flies
/// on. A save that predates it takes its column's. **A recording that
/// predates it replays as flown**: the plane.
/// 105 (ADR 0212; the owner's checklist 25 note on `out4scn1`) appends one
/// byte after 104's: **what an actor's ground is where no surface is within
/// the support's band of it**, 0 the plane at `y = 0`, both builds'
/// (Classic's column), and 1 the relief's own height under the actor
/// (Enhanced's), so one in the air over a relief basin more than 9 m deep
/// falls to the relief. A save that predates it takes its column's. **A
/// recording that predates it replays as flown**: the plane.
/// 106 (ADR 0213; the owner's "TURRETE can be moved to it's origin, classic
/// too") appends one byte after 105's: **where a chassis's root stands over
/// its own origin in plan**, 0 as the archive authors it and 1 the DropShip
/// emplacement's root on its origin, both columns'. A save that predates
/// it takes its column's, on the origin, and keeps its preset. **A
/// recording that predates it replays as flown**: authored.
/// 107 (ADR 0214; the owner's checklist 27, the escort that "stands still
/// and doesn't proceed to the next nav point") appends one byte after 106's:
/// **what a rule-taken AI state entry does**, 0 the saved slot kept and the
/// selector `0x2100` naming nothing, as this project ran, and 1 both builds'
/// entry, the slot cleared and `0x2100` the group's home, both columns'. A
/// save that predates it takes its column's, recovered, and keeps its
/// preset. **A recording that predates it replays as flown**: held.
/// 108 (the owner's checklist 27 and his "Yes" in 28: the mountains "raised
/// a bit too high above the ground relief") appends one byte after 107's:
/// **whether the terrain sheets a scene holds over its floor are set down**,
/// 0 as the archive places them and 1 each floating group of sheets moved
/// down to the authors' own centimetre, the owner's correction, both
/// columns'. A save that predates it takes its column's, set down, and
/// keeps its preset. **A recording that predates it replays as flown**:
/// authored.
/// 109 (the owner's checklist 30 and his "General rule", "Classic too": on
/// `dou1scn1` "the dropship flies directly through the mountains") appends
/// one byte after 108's: **whether a flying scripted path holds a margin
/// over the terrain under it**, 0 the path's own point as both builds write
/// it and 1 lifted over the terrain sheets under its footprint, the owner's
/// correction, both columns' (ADR 0220). A save that predates it takes its
/// column's, held, and keeps its preset. **A recording that predates it
/// replays as flown**: authored.
/// 110 (the owner's checklist 35: mcc5scn1's aircraft "seems to destroy
/// itself", mcc3scn1's artillery "placed slightly above the ground")
/// appends one byte after 109's: **where a height-pinned actor and an
/// emplacement rest**, 0 as both builds rest them and 1 a pinned actor on
/// the plane and an emplacement set on its surface, the owner's
/// corrections, Enhanced's column (ADR 0221). A save that predates it takes
/// its column's and keeps its preset. **A recording that predates it
/// replays as flown**: before.
/// 111 (the owner, 2026-12-04: guided missiles a Mech on its jets can juke,
/// Enhanced only) appends one byte after 110's: **how sharply a guided
/// missile turns**, 0 both builds' seeker and 1 its pull scaled down for
/// every guided shot but a Streak's, Enhanced's column (ADR 0226). A save
/// that predates it takes its column's and keeps its preset. **A recording
/// that predates it replays as flown**: recovered.
/// 112 (the owner, 2026-12-04: "recover the AMS behaviour for as the
/// original does it, (classic and enhanced) and tune for enhanced") appends
/// one byte after 111's: **the anti-missile system**, 0 this project's
/// before (an ordinary gun that stops nothing), 1 both builds' interceptor
/// (Classic's column), 2 the interceptor with Enhanced's odds (Enhanced's
/// column; ADR 0227). A save that predates it takes its column's and keeps
/// its preset. **A recording that predates it replays as flown**: absent.
/// 113 (the owner's flight of `mou1scn1`, 2026-12-06: the dish's arms "a bit
/// janky", fixed "for enhanced and classic") appends one byte after 112's:
/// **how a standing slender box collider is measured**, 0 both builds'
/// world box of its vertices, 1 a piece whose closed mesh's hull fills less
/// than 4 per cent of its box collides as its drawn triangles (both
/// columns; ADR 0234). A save that predates it takes its column's, drawn,
/// and keeps its preset. **A recording that predates it replays as
/// flown**: boxed.
/// 114 (the owner's checklist of 2026-12-06, of `bet2scn1`: the armoured
/// cars "always sit on top of the terrain relief, not on the original
/// ground-plane layer") appends one byte after 113's: **whether a scripted
/// ground vehicle rests on the relief**, 0 both builds' path (Classic's
/// column), 1 a path that drives rests on the relief where it rides the
/// open plane, raised and turned to it (Enhanced's column; ADR 0235). A
/// save that predates it takes its column's and keeps its preset. **A
/// recording that predates it replays as flown**: authored.
/// 115 (the owner's checklist of 2026-12-06, of `mou1scn1`: the missile
/// trackers "either over or undershoot" a target walking up or down a slope)
/// appends one byte after 114's: **whether a guided missile's lead takes the
/// ground's rise under a target walking on it**, 0 both builds' velocity
/// (Classic's column), 1 the rise of the face it walks on (Enhanced's column;
/// ADR 0236). A save that predates it takes its column's and keeps its
/// preset. **A recording that predates it replays as flown**: level.
/// 116 (the owner's checklist of 2026-12-06, of `tra3scn1`: Dead-Eye
/// "trample[s] and walk[s] on top of the trucks as he's destroying them")
/// appends one byte after 115's: **whether an AI Mech keeps off the path of
/// a ground vehicle it attacks**, 0 both builds' unstick, the charge at it,
/// 1 no charge and a place beside the path (both columns; ADR 0237). A save
/// that predates it takes its column's and keeps its preset. **A recording
/// that predates it replays as flown**: the charge.
/// 117 (the owner's checklist of 2026-12-06, of `rec1scn1`: "the hitbox of
/// a destroyed mech can still be present and block shots aimed at a mech
/// behind the position of the destroyed mech, despite it being long gone")
/// appends one byte after 116's: **whether a destroyed Mech with nothing
/// left on it is a target**, 0 the whole box until it is scattered, 1 no
/// target once its scatter list is wholly thrown (both columns; ADR 0238).
/// A save that predates it takes its column's and keeps its preset. **A
/// recording that predates it replays as flown**: the whole box.
/// 118 (the owner's checklist 3, "Yes", to "the AI does not lead its guns at
/// all") appends one byte after 117's: **whether an AI pilot of the leading
/// kind leads its target**, 0 unled (every pilot at its target, ten
/// degrees), 1 the 16-bit build's leading routine, the tilt unled (Classic's
/// column), 2 the 8-bit build's, the tilt led too (Enhanced's column; ADR
/// 0240). A save that predates it takes its column's and keeps its preset. **A
/// recording that predates it replays as flown**: unled.
/// 119 (the owner's checklist 3 of tra3scn1: Dead-Eye "never fires his medium
/// lasers") appends one byte after 118's: **whether an AI pilot whose record
/// has a mode fires through the group trigger**, 0 the cursor's slot only, 1
/// every ready weapon of the cursor's group (both columns; ADR 0241). A save
/// that predates it takes its column's and keeps its preset. **A recording
/// that predates it replays as flown**: the cursor's slot.
/// 120 (the owner, of the boxes that hold floor with nothing drawn: "Alright,
/// we'll set that up as a task for later", and "Yes" on checklist 3) appends
/// one byte after 119's: **how a standing boxed piece whose drawn shells are
/// sealed is measured**, 0 both builds' world box of its vertices, 1 a piece
/// whose every shell is sealed and whose box holds a wide floor with nothing
/// drawn over it collides as its drawn triangles (both columns; ADR 0242). A
/// save that predates it takes its column's, drawn, and keeps its preset. **A
/// recording that predates it replays as flown**: boxed.
/// 121 (the owner's "Yes" on checklist 3 to the shot-down pieces that rest
/// under the relief, found where a player sees it in rec2scn1's DropShips)
/// appends one byte after 120's: **whether a scripted craft that lands comes
/// to rest on the ground**, 0 both builds' end, where its task ended (Classic's
/// column), 1 a craft whose path ends coming down near the ground is let down
/// or lifted until its base stands on the highest ground under it (Enhanced's
/// column; ADR 0243). A save that predates it takes its column's and keeps its
/// preset. **A recording that predates it replays as flown**: where it ended.
/// 122 (the owner, of `RULE` 120's next step on checklist 4: "Go on.")
/// appends one byte after 121's: **how wide a floor a sealed piece's box must
/// hold to collide as it is drawn**, 0 `RULE` 120's 5,000 m2, 1 the lowered
/// threshold (both columns; ADR 0244). A save that predates it takes its
/// column's, lowered, and keeps its preset. **A recording that predates it
/// replays as flown**: `RULE` 120's.
/// 123 (the owner, of `RULE` 120's next step on checklist 4: "Go on.")
/// appends one byte after 122's: **how a standing boxed piece with an opening
/// in the air is measured**, 0 both builds' world box of its vertices, 1 a
/// piece this rule selects collides as its drawn triangles, each of an open
/// shell from either side (both columns; ADR 0245). A save that predates it
/// takes its column's, drawn, and keeps its preset. **A recording that
/// predates it replays as flown**: boxed.
/// 124 (a recovery, both builds' behaviour: lane r-standoff's read after the
/// owner's sig2scn1 flight on checklist 4) appends one byte after 123's:
/// **whether an AI actor's drive reverses while its manoeuvre holds the
/// reverse byte**, 0 the forward drive this project ran, 1 the original's,
/// the charge and the unstick walking backward from their target (both
/// columns; ADR 0246). A save that predates it takes its column's, reverse,
/// and keeps its preset. **A recording that predates it replays as flown**:
/// forward.
/// 125 (a recovery, both builds' behaviour: lane r-standoff's read) appends
/// one byte after 124's: **what an AI actor's arm 0 closes to**, 0 this
/// project's 15,000 for every actor, 1 the pilot record's distance, 15,000
/// where the record gives 0 (both columns; ADR 0247). A save that predates
/// it takes its column's, the record, and keeps its preset. **A recording
/// that predates it replays as flown**: flat.
/// 126 (the owner's departure after sig3scn1 on checklist 4) appends one byte
/// after 125's: **whether a flying craft named in the route table flies its
/// leg through the table's waypoints**, 0 both builds' straight line to the
/// goal, 1 the table's waypoints first (Classic's column 0, Enhanced's 1; ADR
/// 0248). A save that predates it takes its column's and keeps its preset.
/// **A recording that predates it replays as flown**: straight.
/// 127 (the owner on checklist 4: "Yes, the 8-bit build's tilt is good")
/// appends nothing: **Classic's column of 118's byte moves to the 8-bit
/// build's led tilt** (2, Enhanced's; ADR 0240). A Classic career saved
/// before it, which stored the 16-bit build's tilt (1) as its column, takes
/// the led one and stays Classic ([`take_corrections`]); a career that chose
/// its tilt otherwise keeps it. **A recording that predates it replays as
/// flown**: it stored its tilt.
/// 128 (the owner on checklist 4, "Yes", a departure he chose for Classic)
/// appends nothing: **Classic's column of 121's byte moves to the landing**
/// (1, Enhanced's; ADR 0243). A Classic career saved before it, which stored
/// both builds' end (0) as its column, takes the landing and stays Classic;
/// **a recording that predates it replays as flown**.
/// 129 (the owner on checklist 4, D4: "Sounds like we should change it")
/// appends one byte after 126's: **whether the player's group keys, `;` and
/// the promoted trigger sweep every ready weapon of the group**, 0 the port's
/// walk (one weapon a press), 1 the original's sweep (Classic's column 1,
/// Enhanced's 0; ADR 0241). A save that predates it takes its column's and
/// keeps its preset. **A recording that predates it replays as flown**: the
/// walk.
/// 130 (the owner on checklist 5, D3: "Seems to be good, but we should
/// recover that if we can also") appends nothing: **124's byte gains the
/// value 2, an AI Mech's reverse following its walk cycle** (both columns';
/// ADR 0256), 1 now being `RULE` 124's reverse at once. A career saved
/// before it that stored 1, both columns' from 124, takes 2
/// ([`take_corrections`]); one that stored 0 keeps it. **A recording that
/// predates it replays as flown**: the reverse at once.
/// 131 (the owner on checklist 5, D5, of `RULE` 123's next families: "Go
/// on.") appends one byte after 129's: **how wide a floor a piece with an
/// opening in the air must hold to collide as it is drawn**, 0 `RULE` 123's
/// 2,000 m2, 1 the lowered threshold (both columns; ADR 0257). A save that
/// predates it takes its column's, lowered, and keeps its preset. **A
/// recording that predates it replays as flown**: `RULE` 123's.
/// 132 (lane tanks-ai's finding under `RULE` 123, which the owner flies in
/// both presets) appends one byte after 131's: **what the AI's avoidance
/// probes at a piece drawn open**, 0 the drawn piece, 1 its old box
/// (Classic's column 1, Enhanced's 0; ADR 0258). A save that predates it
/// takes its column's and keeps its preset. **A recording that predates it
/// replays as flown**: the drawn piece.
/// 133 (the owner on checklist 6, D3: "Recover it in classic."; D4: "One
/// cursor under classic only is fine I think, we'll see how it lands and
/// then decide.") appends nothing: **129's byte gains the value 2, the
/// sweep with the original's chain trigger and one weapon cursor**
/// (Classic's column; ADR 0260). A Classic career saved at 129 to 132, which
/// stored the sweep (1) as its column, takes 2 ([`take_corrections`]); one
/// saved before 129 takes the column. **A recording that predates it
/// replays as flown**: the sweep and two cursors.
/// 134 (the owner on checklist 8, block 1: "one weapon is fired at a time
/// and marched through with each click of that weapon group's fire button,
/// they should only fire together in group fire mode.") appends nothing:
/// **129's byte gains the value 3, 133's chain trigger and one cursor with
/// a group's fire button following the chain fire and group fire toggle**
/// (Classic's column; ADR 0266). A Classic career saved at 129 to 133, which
/// stored the sweep (1) or the cursor (2) as its column, takes 3
/// ([`take_corrections`]). **A recording that predates it replays as
/// flown**.
/// 135 (the owner, 2026-12-09: "could we have a key for fire-mode toggle of
/// the selected group and have it reflected in the weapon group selection
/// number squares as it is in Mechwarrior 5 perhaps? That would be a good
/// solution for enhanced mode.") appends nothing: **129's byte gains the
/// value 4, the walk with a chain fire or group fire mode a weapon group**
/// (Enhanced's column; ADR 0267). An Enhanced career saved at 129 to 134,
/// which stored the walk (0) as its column, takes 4 ([`take_corrections`]).
/// **A recording that predates it replays as flown**: the walk, one toggle
/// for the whole Mech.
/// 136 (the owner on checklist 8, item 32: "perhaps they should prioritize
/// players over other bots if a player opens fire on them") appends one byte
/// after 132's: **whether a net game's bot turns on a human pilot who hits
/// it**, 0 it keeps its target, 1 it turns on him (both columns 1; ADR
/// 0268). A save that predates it takes its column's. **A recording that
/// predates it replays as flown**: the bot keeps its target.
/// 137 (the owner on checklist 9, block 8: "weapon group 1 should continue
/// firing and weapon group 2 (in either group fire or chain fire mode, as it
/// is currently set) should then also fire") appends nothing: **129's byte
/// gains the value 5, 135's modes with every held group key firing its own
/// group** (Enhanced's column; ADR 0272). An Enhanced career saved at 135 or
/// 136, which stored 135's modes (4) as its column, takes 5
/// ([`take_corrections`]). **A recording that predates it replays as
/// flown**: one group key's press at a time.
/// 138 (the owner on checklist 10, line 7.2: "three tracers leave the MG
/// barrel for each unit of ammo spent") appends one byte after 136's:
/// **whether a machine gun fires three rounds a unit**, 0 one, 1 three
/// (Classic's column 0, Enhanced's 1; ADR 0276). A save that predates it
/// takes its column's and keeps its preset. **A recording that predates it
/// replays as flown**: one round a unit.
/// 139 (checklist 11 E2, ADR 0276) adds value 2 to 138's byte. Classic
/// now fits three rounds to its cycle. A recording keeps the stored value.
/// 140 (checklist 12, items 2-3) returns Classic to 0 without adding
/// bytes. Distinguish a 139 Classic career from an explicit Cycle today.
/// 141 (the tester batch's item 27, the artillery on Crystal Storm) appends
/// one byte after 138's: **how an AI actor in `target` aims its torso**, 0
/// its legs (a plain pilot's torso not asked), 1 every pilot's torso turned
/// onto its target, the original's aim routines (both columns 1; ADR 0281).
/// A save that predates it takes its column's. **A recording that predates
/// it replays as flown**: the legs.
/// 142 (the tester batch's item 29, a weapon in several groups, set from a
/// grid) appends nothing: **129's byte gains the value 6, 137's keys with
/// a weapon in several groups or in none** (Enhanced's column; ADR 0282).
/// An Enhanced career saved at 137 to 141, which stored 137's keys (5) as
/// its column, takes 6 ([`take_corrections`]). **A recording that
/// predates it replays as flown**: one group a weapon.
/// 143 (the tester batch's item 30, strafing in the Pegasus) appends one
/// byte after 141's: **whether a hovercraft seat strafes**, 0 none (the
/// original's), 1 the sideways drive (Classic 0, Enhanced 1; ADR 0283). A
/// save that predates it takes its column's. **A recording that predates
/// it replays as flown**: none.
/// 144 (a tester of gra5scn1: the mission "is broken and doesn't
/// complete") appends nothing: **52's byte gains the value 2, the tables
/// repaired with gra5's protect closed** once its building is identified
/// and its three Mechs destroyed (both columns: built for Enhanced's, and
/// Classic's too by the owner's word before 144 shipped; ADR 0293). A
/// Classic or Enhanced career saved at 52 to 143, which stored the repairs
/// (1) as its column, takes 2 ([`take_corrections`]). **A recording that
/// predates it replays as flown**: gra5 runs on.
/// 145 (a tester of spa2scn1: "the two mercenary fighters do not respect
/// each other's space") appends one byte after 143's: **whether craft of
/// one flight keep their distance**, 0 none (the original's), 1 a fighter
/// gives way (Classic 0, Enhanced 1; ADR 0288). A save that predates it
/// takes its column's. **A recording that predates it replays as flown**:
/// none.
/// 146 (a tester of lut1scn1: the dummy Atlases "do not trigger an
/// explosion that damages/destroys" the Jaguars) appends one byte after
/// 145's: **where lut1scn1's Boom groups stand**, 0 their own markers (both
/// Windows releases'), 1 the bait's with their nukes' sweep alone dealing
/// damage (both columns 1, ADR 0309), 2 the bait's with the nuke effect's
/// whole splash (the DOS release's, a lever). A save that predates it takes
/// its column's. **A recording that predates it replays as flown**: their
/// own markers.
/// 147 (the owner: "Get MASC working in-game") appends one byte after 146's:
/// **whether a pilot's MASC works**, 0 not at all, 1 the original's (Classic
/// 0, Enhanced 1; ADR 0319). A save that predates it takes its column's. **A
/// recording that predates it replays as flown**: none.
/// 148 (the owner, after flying it) appends nothing: **147's byte gains the
/// value 2, MechWarrior Online's MASC** (Enhanced's column; ADR 0320), and
/// Classic's column is 1, the original's. A career saved at 147 whose column
/// stored the older value takes the new one ([`take_corrections`]). **A
/// recording that predates it replays as flown.**
/// 149 (the owner: "Build the original's fighter with its faults fixed,
/// single player first") appends one byte: **whether a hired aerotech pilot
/// flies**, 0 not at all, 1 he does (Classic 0, Enhanced 1; ADR 0321). A save
/// that predates it takes its column's. **A recording that predates it
/// replays as flown**: without him.
/// 150 (the owner: he should "answer aircraft and DropShips only, then
/// return to you", and "Should Classic get him too?", "yes to all") appends
/// one byte: **what a hired fighter does while he has no order**, 0 circles
/// the player and answers nobody, 1 answers a craft that comes after him, 2
/// flies at the player as the original's does, 3 answers as 1 and gets away
/// from anything else that shoots at him (Enhanced 3; ADR 0322), **and 4 more
/// where he flies the fighter his record names** and not the Stuka (both); and
/// Classic's column in 149's byte is 1, he flies. A Classic career saved at
/// 149, which stored 0 as its column, takes 1 ([`take_corrections`]). A save
/// that predates it takes its column's. **A recording that predates it
/// replays as flown**: 0, and 149's byte as stored.
/// 151 (the owner, asked whether the second wingman, who after a kill walked
/// to the wrong place, should be mended: "yes to all") appends one byte:
/// **whose rules have the leader's selector expanded**, 0 nobody's, 1 the
/// player's group's, 2 every group's, the original's (both columns 1; ADR
/// 0323). A save that predates it takes its column's. **A recording that
/// predates it replays as flown**: nobody's.
/// 152 (a player destroyed `sig1scn1`'s DropShips and nothing could end the
/// mission) appends one byte: **whether an order that waits for a lost
/// DropShip goes on**, 0 never, 1 when it would have arrived (Classic 0,
/// Enhanced 1; ADR 0324). A save that predates it takes its column's. **A
/// recording that predates it replays as flown**: it waits.
/// 153 (a fighter whose engines are shot out hung in the air for good)
/// appends one byte: **what an aerotech fighter without its engines does**,
/// 0 it hovers, 1 it comes down and is destroyed (Classic 0, Enhanced 1; ADR
/// 0325). A save that predates it takes its column's. **A recording that
/// predates it replays as flown**: it hovers.
/// 154 (sol1scn1's three champions started together in the middle of the
/// arena) appends one byte: **where they start**, 0 the 16-bit Titanium
/// archive's markers, 1 the DOS release's, each in its cave (both columns 1;
/// ADR 0328). A save that predates it takes its column's. **A recording that
/// predates it replays as flown**: in the middle.
/// 155 (dom1scn1's Clan Mech stood on the Inner Sphere Jenner's chassis)
/// appends one byte: **which chassis a Clan Jenner stands on**, 0 the one its
/// record names, 1 the Jenner IIC's (both columns 1; ADR 0329). A save that
/// predates it takes its column's. **A recording that predates it replays as
/// flown**: the Inner Sphere's.
/// 156 (on wou1scn1 every lancemate started inside the player, who could not
/// walk away) appends one byte: **whether a scene that loads no formations
/// has the archive's standard ones**, 0 no, 1 yes (both columns 1; ADR 0330).
/// A save that predates it takes its column's. **A recording that predates it
/// replays as flown**: without.
/// 157 (iva1scn1's Savannah Masters stuck on its hills) appends one byte:
/// **what an AI ground actor does that drives and gets nowhere**, 0 it
/// presses on (Classic's), 1 it backs off and goes round (Enhanced's; ADR
/// 0331). A save that predates it takes its column's. **A recording that
/// predates it replays as flown**: pressing on.
/// 158 (a company of sleeping Mechs shot one by one from far back) appends
/// one byte: **whether the held Mechs near one that is hit wake with it**, 0
/// each wakes for itself (Classic's), 1 those within 600 m wake together on
/// the Luthien missions (Enhanced's; ADR 0334). A save that predates it takes
/// its column's. **A recording that predates it replays as flown**: each held
/// Mech woke for itself.
/// 159 (a Mech shot asleep takes six to eight seconds to answer) appends one
/// byte: **how long a held Mech woken by an attack takes to start up**, 0 the
/// six to eight seconds of any start-up (Classic's), 1 three seconds
/// (Enhanced's; ADR 0334). A save that predates it takes its column's. **A
/// recording that predates it replays as flown**: a held Mech woken by an
/// attack started from cold.
/// 160 (several ER PPCs fired from far beyond their range) appends one byte:
/// **whether a shot does less damage past its listed range**, 0 all of it to
/// the end of its flight (Classic's), 1 from the listed range a straight line
/// down to nothing at double (Enhanced's; ADR 0335). A save that predates it
/// takes its column's. **A recording that predates it replays as flown**: a
/// shot did all of its damage to the end of its flight.
/// 161 (enemies that cannot answer a player who shoots from beyond their
/// range) appends one byte: **whether an AI pilot fires past his weapons'
/// listed range at who attacked him**, 0 never (Classic's), 1 with energy
/// weapons and Gauss rifles, to where the shot still does a quarter of its
/// damage (Enhanced's; ADR 0335). A save that predates it takes its column's.
/// **A recording that predates it replays as flown**: an AI pilot fired
/// inside his listed ranges alone.
const RULESET_VERSION: u16 = 161;
/// The version from which a hired aerotech pilot flies in Classic's column
/// too (`RULE` 150).
const CLASSIC_HIRED_FIGHTER_VERSION: u16 = 150;
/// The version from which Classic's column has the original's MASC and
/// Enhanced's MechWarrior Online's (`RULE` 148).
const MASC_COLUMNS_VERSION: u16 = 148;
/// The version from which Classic's column is the sweep with the original's
/// chain trigger and one cursor (`RULE` 133): a Classic career saved at 129
/// to 132 stored the sweep as its column.
const CLASSIC_ONE_CURSOR_VERSION: u16 = 133;
/// The version from which Classic's column is 133's cursor with a group's
/// fire button following the toggle (`RULE` 134): a Classic career saved at
/// 133 stored the cursor as its column.
const CLASSIC_GROUP_TOGGLE_VERSION: u16 = 134;
/// The version from which Enhanced's column is the walk with a fire mode a
/// weapon group (`RULE` 135): an Enhanced career saved at 129 to 134 stored
/// the walk as its column.
const ENHANCED_GROUP_MODES_VERSION: u16 = 135;
/// The version from which Enhanced's column is 135's modes with every held
/// group key firing its own group (`RULE` 137): an Enhanced career saved at
/// 135 or 136 stored 135's modes as its column.
const ENHANCED_KEYS_TOGETHER_VERSION: u16 = 137;
/// The version from which Enhanced's column is 137's keys with a weapon in
/// several groups or none (`RULE` 142): an Enhanced career saved at 137 to
/// 141 stored 137's keys as its column.
const ENHANCED_SHARED_GROUPS_VERSION: u16 = 142;
/// The version from which both columns close gra5's protect (`RULE` 144):
/// a Classic or Enhanced career saved at 52 to 143 stored the repairs alone
/// as its column.
const CLOSED_PROTECT_VERSION: u16 = 144;
/// The version from which an AI Mech's reverse follows its walk cycle in
/// both columns (`RULE` 130): a career saved before it stored the reverse
/// at once as its column.
const AI_BACKOFF_CYCLE_VERSION: u16 = 130;
/// The version from which Classic's column tilts by the led pitch (`RULE`
/// 127): a Classic career saved before it stored the 16-bit build's tilt as
/// its column.
const CLASSIC_LED_TILT_VERSION: u16 = 127;
/// The version from which Classic's column lands a scripted craft (`RULE`
/// 128): a Classic career saved before it stored both builds' end as its
/// column.
const CLASSIC_LANDING_VERSION: u16 = 128;
/// The version from which Classic's column takes the corrections; see
/// [`RULESET_VERSION`].
const CLASSIC_CORRECTED_VERSION: u16 = 22;
const READABLE_RULESET_VERSION: u16 = RULESET_VERSION;
const CAREER_VERSION: u16 = 1;
/// 2: repair targets; 3: the repair reference, always present; 4: the
/// reference behind a presence flag, then the `+0x994` lab gate. The writer
/// takes the lowest version that holds the record, so a save with no
/// lab-committed Mech keeps its bytes. 5: the damaged parts still fitted
/// (ADR 0336), after the gate; only a Mech that has one is written so, and
/// an older build refuses that save by its version.
const MECH_VERSION: u16 = 5;
const CREW_VERSION: u16 = 1;
const SUPPORT_VERSION: u16 = 1;
const ITEM_VERSION: u16 = 1;
const CONTRACT_VERSION: u16 = 2;

/// Which half a record chunk belongs to.
const HALF_OWNED: u8 = 0;
const HALF_OFFERED: u8 = 1;

/// The `HEAD` chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub format_version: u32,
    /// The `mercs-campaign` crate version that wrote the file.
    pub engine_version: String,
}

impl Header {
    #[must_use]
    pub fn current() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

/// A chunk this reader did not recognise, kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub tag: [u8; 4],
    pub body: Vec<u8>,
}

/// Everything a save holds.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveFile {
    pub header: Header,
    pub ruleset: Ruleset,
    pub career: Career,
    pub contract: Option<Contract>,
    /// Unknown chunks, in the order they were read; written out after the
    /// known ones in that order.
    pub unknown: Vec<Chunk>,
}

impl SaveFile {
    #[must_use]
    pub fn new(career: Career, ruleset: Ruleset, contract: Option<Contract>) -> Self {
        Self {
            header: Header::current(),
            ruleset,
            career,
            contract,
            unknown: Vec::new(),
        }
    }
}

/// Why a save could not be read. Each names the section it failed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The file does not open with a `HEAD` chunk.
    NotASave,
    /// A chunk's declared length runs past the file.
    BadLength {
        chunk: String,
        declared: u32,
        remaining: usize,
    },
    /// A body ran out before the named field.
    Truncated { chunk: String, field: &'static str },
    /// A value outside what the named field admits.
    Invalid { chunk: String, field: &'static str },
    /// The `HEAD` chunk names a format this reader postdates.
    NewerFormat { version: u32 },
    /// A known chunk carries a body version this reader cannot parse.
    NewerChunk { chunk: String, version: u16 },
    /// A chunk every save must have was absent.
    MissingChunk(&'static str),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotASave => write!(f, "not a career save: no HEAD chunk opens it"),
            Self::BadLength {
                chunk,
                declared,
                remaining,
            } => write!(
                f,
                "chunk {chunk} declares {declared} bytes with {remaining} remaining"
            ),
            Self::Truncated { chunk, field } => {
                write!(f, "chunk {chunk} ends before its field {field}")
            }
            Self::Invalid { chunk, field } => {
                write!(f, "chunk {chunk} carries an invalid {field}")
            }
            Self::NewerFormat { version } => write!(
                f,
                "save format version {version} is newer than this reader's {FORMAT_VERSION}"
            ),
            Self::NewerChunk { chunk, version } => write!(
                f,
                "chunk {chunk} is at version {version}, newer than this reader can parse"
            ),
            Self::MissingChunk(tag) => write!(f, "the save has no {tag} chunk"),
        }
    }
}

impl std::error::Error for SaveError {}

/// FNV-1a over the bytes: the save's fingerprint, pinned by a test so a
/// change to the encoding is a change somebody made on purpose.
#[must_use]
pub fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

// --- Writing ------------------------------------------------------------

/// A chunk body being written.
#[derive(Default)]
struct Body {
    bytes: Vec<u8>,
}

impl Body {
    fn u64(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }
    fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }
    fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn i16(&mut self, value: i16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn i32(&mut self, value: i32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn str(&mut self, value: &str) {
        let length = u32::try_from(value.len()).expect("a string under four gigabytes");
        self.u32(length);
        self.bytes.extend_from_slice(value.as_bytes());
    }
    fn option_i32(&mut self, value: Option<i32>) {
        self.bool(value.is_some());
        self.i32(value.unwrap_or(0));
    }
    fn option_str(&mut self, value: Option<&str>) {
        self.bool(value.is_some());
        self.str(value.unwrap_or(""));
    }
}

fn push_chunk(out: &mut Vec<u8>, tag: [u8; 4], body: &[u8]) {
    out.extend_from_slice(&tag);
    let length = u32::try_from(body.len()).expect("a chunk under four gigabytes");
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(body);
}

/// Serialise a save. Deterministic: the same value gives the same bytes.
#[must_use]
pub fn encode(file: &SaveFile) -> Vec<u8> {
    let mut out = Vec::new();

    let mut head = Body::default();
    head.u16(HEAD_VERSION);
    head.u32(file.header.format_version.max(FORMAT_VERSION));
    head.str(&file.header.engine_version);
    push_chunk(&mut out, TAG_HEAD, &head.bytes);

    let mut rule = Body::default();
    rule.u16(RULESET_VERSION);
    write_ruleset(&mut rule, &file.ruleset);
    push_chunk(&mut out, TAG_RULESET, &rule.bytes);

    let mut care = Body::default();
    care.u16(CAREER_VERSION);
    write_career(&mut care, &file.career);
    push_chunk(&mut out, TAG_CAREER, &care.bytes);
    push_chunk(&mut out, TAG_HISTORY, &records::write(&file.career.records));

    let mut phase = Body::default();
    phase.u16(1);
    phase.u32(file.career.deployment.serial);
    phase.option_str(file.career.deployment.root.as_deref());
    phase.u8(match file.career.deployment.result {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    });
    phase.u32(file.career.deployment.launched.len() as u32);
    for id in &file.career.deployment.launched {
        phase.i32(*id);
    }
    push_chunk(&mut out, TAG_DEPLOYMENT, &phase.bytes);
    let career = &file.career;
    let offered = file.contract.as_ref().map(|c| &c.offered);
    let empty = Offered::default();
    let offered = offered.unwrap_or(&empty);
    for (half, mechs) in [(HALF_OWNED, &career.hangar), (HALF_OFFERED, &offered.mechs)] {
        for mech in mechs {
            let mut body = Body::default();
            let damaged: Vec<u16> = mech.fitted_damaged().collect();
            let version = if !damaged.is_empty() {
                MECH_VERSION
            } else if mech.lab_committed {
                4
            } else if mech.repair_config.is_some() {
                3
            } else {
                2
            };
            body.u16(version);
            body.u8(half);
            write_mech(&mut body, mech);
            if version >= 4 {
                body.bool(mech.repair_config.is_some());
            }
            if let Some(reference) = &mech.repair_config {
                let mut target = mech.clone();
                target.config = reference.clone();
                target.repair_config = None;
                target.repair_levels = None;
                write_mech(&mut body, &target);
            }
            if version >= 4 {
                body.bool(mech.lab_committed);
            }
            if version >= 5 {
                write_damaged_parts(&mut body, &damaged);
            }
            push_chunk(&mut out, TAG_MECH, &body.bytes);
        }
    }
    for (half, crew) in [(HALF_OWNED, &career.crew), (HALF_OFFERED, &offered.crew)] {
        for person in crew {
            let mut body = Body::default();
            body.u16(CREW_VERSION);
            body.u8(half);
            write_person(&mut body, person);
            push_chunk(&mut out, TAG_CREW, &body.bytes);
        }
    }
    for (half, support) in [
        (HALF_OWNED, &career.support),
        (HALF_OFFERED, &offered.support),
    ] {
        for record in support {
            let mut body = Body::default();
            body.u16(SUPPORT_VERSION);
            body.u8(half);
            write_support(&mut body, record);
            push_chunk(&mut out, TAG_SUPPORT, &body.bytes);
        }
    }
    for (half, items) in [
        (HALF_OWNED, &career.inventory),
        (HALF_OFFERED, &offered.items),
    ] {
        for item in items {
            let mut body = Body::default();
            body.u16(ITEM_VERSION);
            body.u8(half);
            write_item(&mut body, item);
            push_chunk(&mut out, TAG_ITEM, &body.bytes);
        }
    }
    if let Some(contract) = &file.contract {
        let mut body = Body::default();
        body.u16(if has_random_data(contract) {
            CONTRACT_VERSION
        } else {
            1
        });
        write_contract(&mut body, contract);
        push_chunk(&mut out, TAG_CONTRACT, &body.bytes);
    }
    for record in &career.pending_salvage {
        push_chunk(&mut out, TAG_SALVAGE, &salvage_body(record));
    }
    if let Some(crest) = &career.crest {
        let mut body = Body::default();
        body.u16(1);
        body.bytes.extend_from_slice(&crest.rgba);
        push_chunk(&mut out, TAG_CREST, &body.bytes);
    }
    // Only choices, and only for Mechs still owned: a sold Mech's livery goes
    // with it, and a career with no choices writes no chunk at all.
    let owned: std::collections::BTreeSet<_> = career
        .hangar
        .iter()
        .filter_map(|mech| mech.identity)
        .collect();
    let kept: Vec<_> = career
        .liveries
        .iter()
        .filter(|(identity, livery)| owned.contains(identity) && !livery.is_default())
        .collect();
    if !kept.is_empty() {
        // Version 2 adds each record's windscreen coating, and is written
        // only when one is chosen, so a career without writes version 1
        // byte for byte as before, which a build that predates coatings reads.
        let coated = kept.iter().any(|(_, livery)| livery.visor.is_some());
        let mut body = Body::default();
        body.u16(if coated { 2 } else { 1 });
        body.u16(kept.len() as u16);
        for (identity, livery) in kept {
            body.i32(*identity);
            body.u8(livery.number.unwrap_or(u8::MAX));
            let name = livery.scheme.as_deref().unwrap_or("");
            body.u8(name.len() as u8);
            body.bytes.extend_from_slice(name.as_bytes());
            if coated {
                let visor = livery.visor.as_deref().unwrap_or("");
                body.u8(visor.len() as u8);
                body.bytes.extend_from_slice(visor.as_bytes());
            }
        }
        push_chunk(&mut out, TAG_LIVERY, &body.bytes);
    }
    // Only players whose crew record is still in the career.
    let joiners: Vec<_> = career
        .coop
        .joiners
        .iter()
        .filter(|j| {
            career
                .crew
                .iter()
                .any(|p| !p.is_player && p.identity == Some(j.crew))
        })
        .collect();
    if !joiners.is_empty() {
        let mut body = Body::default();
        body.u16(1);
        body.u16(joiners.len() as u16);
        for joiner in joiners {
            body.bytes.extend_from_slice(&joiner.key);
            body.i32(joiner.crew);
            match joiner.allowance {
                crate::coop::Allowance::Limit(limit) => {
                    body.u8(0);
                    body.i32(limit);
                }
                crate::coop::Allowance::Unlimited => {
                    body.u8(1);
                    body.i32(0);
                }
            }
            body.i32(joiner.spent);
            body.u32(joiner.missions);
            body.u32(joiner.kills);
        }
        push_chunk(&mut out, TAG_COOP, &body.bytes);
    }
    if let Some(calendar) = &career.calendar {
        let stamp = calendar.stamp();
        let mut body = Body::default();
        body.u16(1);
        body.i32(stamp.date.year);
        body.u8(stamp.date.month);
        body.u8(stamp.date.day);
        body.u8(match stamp.precision {
            crate::calendar::Precision::Day => 0,
            crate::calendar::Precision::Month => 1,
            crate::calendar::Precision::Year => 2,
        });
        body.u8(calendar.anchor_day());
        // The deployment being counted: its serial, what it takes, and what
        // has been charged. Always the same width, zeros where absent.
        let signed = calendar.signed();
        body.bool(signed.is_some());
        body.u32(signed.map_or(0, |s| s.serial));
        let (kind, window) = match signed.map(|s| s.job) {
            None | Some(crate::calendar::Job::Undated) => (0, None),
            Some(crate::calendar::Job::Generated) => (1, None),
            Some(crate::calendar::Job::Authored(window)) => (2, Some(window)),
        };
        body.u8(kind);
        for date in [window.map(|w| w.begin), window.map(|w| w.end)] {
            body.i32(date.map_or(0, |d| d.year));
            body.u8(date.map_or(0, |d| d.month));
            body.u8(date.map_or(0, |d| d.day));
        }
        body.bool(signed.is_some_and(|s| s.on_station));
        body.bool(signed.is_some_and(|s| s.charged));
        push_chunk(&mut out, TAG_CALENDAR, &body.bytes);
    }
    // Only an owned Mech with a group in group fire, or (version 2, item
    // 29) a weapon whose groups are not its one group: every group in chain
    // fire and one group a weapon is the record's own state and writes
    // nothing. Version 1's bytes where no Mech has a set.
    let records: Vec<_> = career
        .hangar
        .iter()
        .filter_map(|mech| {
            Some((
                mech.identity?,
                fire_mode_bits(mech.group_fire),
                mech.kept_weapon_sets(),
            ))
        })
        .filter(|(_, bits, sets)| *bits != 0 || !sets.is_empty())
        .collect();
    if !records.is_empty() {
        let version = if records.iter().any(|(_, _, sets)| !sets.is_empty()) {
            FIRE_MODES_VERSION
        } else {
            1
        };
        let mut body = Body::default();
        body.u16(version);
        body.u16(records.len() as u16);
        for (identity, bits, sets) in records {
            body.i32(identity);
            body.u8(bits);
            if version >= 2 {
                write_weapon_sets(&mut body, &sets);
            }
        }
        push_chunk(&mut out, TAG_FIRE_MODES, &body.bytes);
    }
    // Only owned Mechs' names: a sold Mech's goes with it, and a career
    // with no names writes no chunk at all.
    let names: Vec<_> = career
        .mech_names
        .iter()
        .filter(|(identity, _)| owned.contains(identity))
        .collect();
    if !names.is_empty() {
        let mut body = Body::default();
        body.u16(MECH_NAMES_VERSION);
        body.u16(names.len() as u16);
        for (identity, name) in names {
            body.i32(*identity);
            body.str(name);
        }
        push_chunk(&mut out, TAG_MECH_NAMES, &body.bytes);
    }
    // Only pending wrecks of named company Mechs: a pile without one writes
    // no chunk at all.
    let wreck_names: Vec<_> = career
        .pending_salvage
        .iter()
        .enumerate()
        .filter_map(|(index, record)| Some((index, record, record.name.as_deref()?)))
        .collect();
    if !wreck_names.is_empty() {
        let mut body = Body::default();
        body.u16(SALVAGE_NAMES_VERSION);
        body.u16(wreck_names.len() as u16);
        for (index, record, name) in wreck_names {
            body.u16(index as u16);
            body.u64(fingerprint(&salvage_body(record)));
            body.str(name);
        }
        push_chunk(&mut out, TAG_SALVAGE_NAMES, &body.bytes);
    }
    for chunk in &file.unknown {
        push_chunk(&mut out, chunk.tag, &chunk.body);
    }
    out
}

/// **A pending wreck's `SALV` body**: version 1, the chassis, the label, the
/// gift flag, the sections and the rolls. Its fingerprint is what an `SNAM`
/// record names the wreck by.
fn salvage_body(record: &crate::salvage::Recovery) -> Vec<u8> {
    let mut body = Body::default();
    body.u16(1);
    body.str(&record.chassis);
    body.str(&record.label);
    body.bool(record.gift);
    for section in record.sections {
        for value in section {
            body.i32(value);
        }
    }
    for value in record.rolls {
        body.u16(value);
    }
    body.bytes
}

/// A Mech's fire modes as one byte, a bit a group, the first group the
/// lowest (`WGRP` and the launch's version 2).
fn fire_mode_bits(modes: [bool; crate::career::WEAPON_GROUPS]) -> u8 {
    (0u8..)
        .zip(modes)
        .filter(|(_, group_fire)| *group_fire)
        .fold(0, |bits, (group, _)| bits | (1 << group))
}

/// The `SNAM` chunk's version: a count, then each named wreck's place in the
/// pending pile, the fingerprint of its `SALV` body ([`salvage_body`]) and
/// the name ([`crate::career::stored_mech_name`]), in the pile's order.
const SALVAGE_NAMES_VERSION: u16 = 1;

/// The `MNAM` chunk's version: a count, then each owned Mech's identity and
/// its name ([`crate::career::stored_mech_name`]).
const MECH_NAMES_VERSION: u16 = 1;

/// The `WGRP` chunk's version: 2 (tester feedback item 29) appends each
/// record's weapon sets ([`write_weapon_sets`]). The writer takes version 1
/// where no owned Mech has a set, so a career without shared groups writes
/// the bytes it wrote before them.
const FIRE_MODES_VERSION: u16 = 2;

/// **A Mech's weapon sets** ([`crate::career::Mech::shared_weapon_sets`]):
/// a count, then each weapon's equipment code and its set, a bit a group,
/// in code order (the `WGRP` chunk's version 2, the launch codec's version 3
/// and the co-op record's version 3).
fn write_weapon_sets(body: &mut Body, sets: &[(u32, u8)]) {
    body.u16(u16::try_from(sets.len()).unwrap_or(u16::MAX));
    for (code, set) in sets.iter().take(usize::from(u16::MAX)) {
        body.u32(*code);
        body.u8(*set);
    }
}

/// [`write_weapon_sets`] read back: refused where a set holds a bit past the
/// five groups or the codes are not in rising order (one state, one byte
/// sequence).
fn read_weapon_sets(
    cursor: &mut Cursor<'_>,
) -> Result<std::collections::BTreeMap<u32, u8>, SaveError> {
    let count = cursor.u16("weapon set count")?;
    let mut sets = std::collections::BTreeMap::new();
    let mut last = None;
    for _ in 0..count {
        let code = cursor.u32("weapon set code")?;
        let set = cursor.u8("weapon set")?;
        if set >> crate::career::WEAPON_GROUPS != 0 || last.is_some_and(|last| code <= last) {
            return Err(cursor.invalid("weapon set"));
        }
        last = Some(code);
        sets.insert(code, set);
    }
    Ok(sets)
}

/// **A Mech's damaged parts** ([`crate::career::Mech::fitted_damaged`]): a
/// count, then each part's critical code, in rising order (the `MECH` chunk's
/// version 5, the launch codec's version 5 and the co-op record's version 4).
fn write_damaged_parts(body: &mut Body, codes: &[u16]) {
    body.u16(u16::try_from(codes.len()).unwrap_or(u16::MAX));
    for code in codes.iter().take(usize::from(u16::MAX)) {
        body.u16(*code);
    }
}

/// [`write_damaged_parts`] read back: refused where the codes are not in
/// rising order (one state, one byte sequence) or name ammunition, which is
/// never damaged.
fn read_damaged_parts(
    cursor: &mut Cursor<'_>,
) -> Result<std::collections::BTreeSet<u16>, SaveError> {
    let count = cursor.u16("damaged part count")?;
    let mut codes = std::collections::BTreeSet::new();
    for _ in 0..count {
        let code = cursor.u16("damaged part")?;
        if !(1..10_000).contains(&code) || codes.last().is_some_and(|last| code <= *last) {
            return Err(cursor.invalid("damaged part"));
        }
        codes.insert(code);
    }
    Ok(codes)
}

/// [`fire_mode_bits`] read back; `None` for a bit past the five groups.
fn fire_modes_of(bits: u8) -> Option<[bool; crate::career::WEAPON_GROUPS]> {
    (bits >> crate::career::WEAPON_GROUPS == 0)
        .then(|| std::array::from_fn(|group| bits & (1 << group) != 0))
}

fn write_ruleset(body: &mut Body, ruleset: &Ruleset) {
    let rules = &ruleset.rules;
    body.f32(rules.durability_scale);
    body.u8(match rules.leg_loss {
        LegLoss::PerHitDraw => 0,
        LegLoss::HoldsOnce => 1,
    });
    body.u8(match rules.armour_facing {
        ArmourFacing::Legs => 0,
        ArmourFacing::Torso => 1,
    });
    body.u8(match rules.weapon_fire {
        WeaponFire::AimDistance => 0,
        WeaponFire::Converged => 1,
    });
    body.u8(match rules.ai_aim {
        AiAim::Fixed => 0,
        AiAim::Closing => 1,
    });
    body.u8(match rules.sound_pan {
        SoundPan::HardOver => 0,
        SoundPan::Soft => 1,
    });
    let presentation = &ruleset.presentation;
    body.u8(match presentation.texture_filter {
        TextureFilter::Nearest => 0,
        TextureFilter::Linear => 1,
    });
    body.u8(match presentation.fades {
        Fades::Lookup => 0,
        Fades::Analytic => 1,
    });
    body.bool(presentation.eight_bit_look);
    body.u8(match presentation.damage_shade {
        DamageShade::MapsOwn => 0,
        DamageShade::Graded => 1,
    });
    body.u8(match presentation.effect_depth {
        EffectDepth::InFront => 0,
        EffectDepth::Sorted => 1,
    });
    // Version 2.
    body.u8(match rules.ai_line_of_fire {
        AiLineOfFire::Ignored => 0,
        AiLineOfFire::Required => 1,
    });
    // Version 3.
    body.u8(match rules.wreck_clearance {
        WreckClearance::Ignored => 0,
        WreckClearance::KeepClear => 1,
    });
    // Version 4: the withdrawn ADR 0037's slot, reserved.
    body.u8(0);
    // Version 5.
    body.u8(match rules.reticle_lock {
        ReticleLock::AfterValidation => 0,
        ReticleLock::FirstPress => 1,
    });
    // Version 6, the presentation group's.
    body.u8(match presentation.death_card {
        DeathCard::Fixed => 0,
        DeathCard::FacesCamera => 1,
    });
    // Version 7.
    body.u8(match rules.flyer_contact {
        FlyerContact::Collides => 0,
        FlyerContact::GivesWay => 1,
    });
    // Version 8, the presentation group's.
    body.u8(match presentation.corner_marks {
        CornerMarks::Kept => 0,
        CornerMarks::Cleared => 1,
    });
    // Version 9, the presentation group's.
    body.u8(match presentation.mech_models {
        MechModels::Archive => 0,
        MechModels::Remade => 1,
    });
    // Version 10, the presentation group's.
    body.u8(match presentation.view_pitch {
        ViewPitch::Level => 0,
        ViewPitch::Centred => 1,
    });
    // Version 11, the presentation group's.
    body.u8(match presentation.hud {
        HudStyle::Original => 0,
        HudStyle::Enhanced => 1,
    });
    // Version 12: the relief's switch and its strength.
    body.u8(match rules.ground_relief {
        GroundRelief::Flat => 0,
        GroundRelief::Detailed => 1,
    });
    body.f32(rules.ground_relief_strength);
    // Version 13, the presentation group's.
    body.u8(match presentation.world_fan {
        WorldFan::Original => 0,
        WorldFan::Faces => 1,
    });
    // Version 14.
    body.u8(match rules.missile_lock {
        MissileLock::SelectedWeapon => 0,
        MissileLock::AnyLauncher => 1,
    });
    // Version 15, the presentation group's.
    body.u8(match presentation.light_law {
        LightLaw::Box => 0,
        LightLaw::Falloff => 1,
    });
    // Version 16.
    body.u8(match rules.hull_alignment {
        HullAlignment::Authored => 0,
        HullAlignment::Realigned => 1,
    });
    // Version 17, the presentation group's: the mission music.
    body.u8(match presentation.soundtrack {
        Soundtrack::Originals => 0,
        Soundtrack::Remade => 1,
    });
    body.u8(match presentation.music_loop {
        MusicLoop::Disc => 0,
        MusicLoop::Seamless => 1,
    });
    // Version 18.
    body.u8(match rules.missile_sight {
        MissileSight::Ignored => 0,
        MissileSight::Required => 1,
    });
    // Version 19, the presentation group's: the smoke and fire cards.
    body.u8(match presentation.effect_cards {
        EffectCards::Recovered => 0,
        EffectCards::Omitted => 1,
    });
    // Version 20.
    body.u8(match rules.nuke_markers {
        NukeMarkers::Solid => 0,
        NukeMarkers::PassThrough => 1,
    });
    // Version 21.
    body.u8(match rules.narc_beacon {
        NarcBeacon::Unplanted => 0,
        NarcBeacon::Planted => 1,
    });
    // Version 23 (22 appends nothing).
    body.u8(match rules.wreck_parts {
        WreckParts::Authored => 0,
        WreckParts::Gathered => 1,
    });
    // Version 24, the presentation group's: the sky.
    body.u8(match presentation.sky {
        SkyStyle::Original => 0,
        SkyStyle::Remade => 1,
        SkyStyle::Modern => 2,
    });
    // Version 25.
    body.u8(match rules.missile_aim {
        MissileAim::SphereCentre => 0,
        MissileAim::Original => 1,
        MissileAim::Strike => 2,
    });
    // Version 26, the presentation group's: the falls.
    body.u8(match presentation.falls {
        Falls::None => 0,
        Falls::Recovered => 1,
        Falls::Modern => 2,
    });
    // Version 27.
    body.u8(match rules.empty_sections {
        EmptySections::Lost => 0,
        EmptySections::Standing => 1,
    });
    // Version 28.
    body.u8(match rules.disable_on_leg {
        DisableOnLeg::Deadline => 0,
        DisableOnLeg::LegLost => 1,
    });
    // Version 29.
    body.u8(match rules.relief_ai {
        ReliefAi::Recovered => 0,
        ReliefAi::Aware => 1,
    });
    // Version 30: three bytes.
    body.u8(match rules.pair_frame {
        PairFrame::Positions => 0,
        PairFrame::Vehicles => 1,
        PairFrame::Origins => 2,
    });
    body.u8(match rules.flyer_class {
        FlyerClass::RestHeight => 0,
        FlyerClass::Drawn => 1,
    });
    body.u8(match rules.head_throw {
        HeadThrow::Kept => 0,
        HeadThrow::Thrown => 1,
    });
    // Version 31; its third value from version 33, its fourth from 35.
    body.u8(match rules.structure_footing {
        StructureFooting::Authored => 0,
        StructureFooting::Settled => 1,
        StructureFooting::SettledAll => 2,
        StructureFooting::SettledDoubtful => 3,
    });
    // Version 32: two bytes.
    body.u8(match rules.flyer_wrecks {
        FlyerWrecks::Hover => 0,
        FlyerWrecks::Fall => 1,
    });
    body.u8(match rules.walk_off {
        WalkOff::Follow => 0,
        WalkOff::Fall => 1,
    });
    // Version 34; its third value from version 44 (a placeholder).
    body.u8(match rules.buz1_mesa {
        Buz1Mesa::Authored => 0,
        Buz1Mesa::Lowered => 1,
        Buz1Mesa::Mended => 2,
    });
    // Version 36 (a placeholder; 35 is W13's).
    body.u8(match rules.splash_centre {
        SplashCentre::Position => 0,
        SplashCentre::Origin => 1,
    });
    body.u8(match rules.wreck_burn {
        WreckBurn::AtDeath => 0,
        WreckBurn::Follows => 1,
    });
    // Version 36, the presentation group's: the rotor.
    body.u8(match ruleset.presentation.rotor {
        Rotor::Flipbook => 0,
        Rotor::Spun => 1,
        Rotor::Blur => 2,
    });
    // Version 37.
    body.u8(match rules.ai_probe {
        AiProbe::Level => 0,
        AiProbe::Ground => 1,
    });
    // Version 38.
    body.u8(match rules.path_repairs {
        PathRepairs::Before => 0,
        PathRepairs::Corrected => 1,
    });
    // Version 39 (D6).
    body.u8(match rules.difficulty {
        Difficulty::Easy => 0,
        Difficulty::Medium => 1,
        Difficulty::Hard => 2,
        Difficulty::Unscaled => 3,
    });
    // Version 40 (D7).
    body.u8(match rules.splash_sphere {
        SplashSphere::Origin => 0,
        SplashSphere::BoxCentre => 1,
    });
    // Version 41 (B12), the presentation group's: the thermal view.
    body.u8(match ruleset.presentation.thermal {
        Thermal::Whole => 0,
        Thermal::Glass => 1,
    });
    // Version 43 (G9): two bytes.
    body.u8(match rules.actor_gravity {
        ActorGravity::Standard => 0,
        ActorGravity::Map => 1,
    });
    body.u8(match rules.spa2_repairs {
        Spa2Repairs::Before => 0,
        Spa2Repairs::Corrected => 1,
    });
    // Version 46 (G10): one byte.
    body.u8(match rules.spawn_drop {
        SpawnDrop::Fall => 0,
        SpawnDrop::OnSupport => 1,
    });
    // Version 49 (G11): one byte.
    body.u8(match rules.manoeuvre_gate {
        ManoeuvreGate::Every => 0,
        ManoeuvreGate::Mechs => 1,
    });
    // Version 50 (R10): one byte.
    body.u8(match rules.ai_steering {
        AiSteering::Recovered => 0,
        AiSteering::Round => 1,
    });
    // Version 51 (B13) appends nothing: Enhanced's Mech models moved to
    // the remade in version 9's byte.
    // Version 52 (G12): one byte.
    body.u8(match rules.objective_repairs {
        ObjectiveRepairs::Authored => 0,
        ObjectiveRepairs::Corrected => 1,
        // From version 144 (a file of before never stores it).
        ObjectiveRepairs::Closed => 2,
    });
    // Version 53 appends nothing here (W15's placeholder).
    // Version 54 (R11): two bytes.
    body.u8(match rules.spawn_placement {
        SpawnPlacement::Authored => 0,
        SpawnPlacement::Beside => 1,
    });
    body.u8(match rules.obstacle_side {
        ObstacleSide::Centre => 0,
        ObstacleSide::Clear => 1,
    });
    // Version 55 (W15): one byte.
    body.u8(match rules.world_collision {
        WorldCollision::Before => 0,
        WorldCollision::Recovered => 1,
    });
    // Version 56 (R11's follow-up): one byte.
    body.u8(match rules.ai_hold {
        AiHold::HandedBack => 0,
        AiHold::Held => 1,
    });
    // Version 57 (R11's second follow-up): one byte.
    body.u8(match rules.ai_reach {
        AiReach::FromCentre => 0,
        AiReach::WhereShort => 1,
    });
    // Version 59 (D9): one byte.
    body.u8(match rules.splash_heat {
        SplashHeat::Delivered => 0,
        SplashHeat::Unread => 1,
    });
    // Version 60 (R12): one byte.
    body.u8(match rules.spawn_clear {
        SpawnClear::Buildings => 0,
        SpawnClear::Geometry => 1,
        // Version 76 (R18d): the fighters' start clear, a value of 60's
        // byte.
        SpawnClear::Fighters => 2,
    });
    // Version 61 (G13): one byte.
    body.u8(match rules.unbound_targets {
        UnboundTargets::Pending => 0,
        UnboundTargets::Recovered => 1,
        UnboundTargets::Corrected => 2,
    });
    // Version 62 (R12's follow-up): one byte.
    body.u8(match rules.jump_landing {
        JumpLanding::Anywhere => 0,
        JumpLanding::Open => 1,
        // Version 66 (R15): the cheap test, a value of 62's byte.
        JumpLanding::Probed => 2,
    });
    // Version 63 (R13): three bytes.
    body.u8(match rules.craft_climb {
        CraftClimb::PerUpdate => 0,
        CraftClimb::AtItsRate => 1,
    });
    body.u8(match rules.craft_patrol {
        CraftPatrol::Held => 0,
        CraftPatrol::Circle => 1,
        CraftPatrol::Aerodynes => 2,
        // Version 70 (R18): the fighters' clear ring, a value of 63's byte.
        CraftPatrol::Clear => 3,
        // Version 73 (R18b): the climb out along the ring, a value of 63's
        // byte.
        CraftPatrol::ClimbOut => 4,
    });
    body.u8(match rules.craft_course {
        CraftCourse::Cached => 0,
        CraftCourse::Prompt => 1,
    });
    // Version 64 (R14): one byte.
    body.u8(match rules.formation_frame {
        FormationFrame::Unconverted => 0,
        FormationFrame::Scene => 1,
    });
    // Version 65 (D10): one byte, 0 uncapped, else the cap (never 0: the
    // lever refuses a cap of 0, which would read back as uncapped).
    body.u8(match rules.flamer_heat_cap {
        FlamerHeatCap::Uncapped => 0,
        FlamerHeatCap::At(cap) => cap.max(1),
    });
    // Version 66 (R15): two bytes, after D10's 65.
    // The drive: 0 held, 1 ordered (R15's), 2 ordered and fighting back
    // (R15s), 3 fighting back with its bins filled as it goes (R15u,
    // version 75), 7 its fight split between two LBTs (version 79).
    body.u8(match rules.tank_drive {
        TankDrive::Held => 0,
        TankDrive::Ordered => 1,
        TankDrive::Fighting => 2,
        TankDrive::Armed => 3,
        // R15u's ration: 4 a quarter, 5 half (Classic's since 79), 6 three
        // quarters of its built rounds.
        TankDrive::Rationed(q) => 3 + q.clamp(1, 3),
        TankDrive::Split => 7,
    });
    // The armour: 0 its own, 1 doubled (R15's first build's value, kept for
    // its recordings), 3 to 127 that many times front and rear (R15r's 20),
    // 128 + k its rear as its front, then k whole times (R15s; k 1 to 31,
    // and 32 to 127 before version 75), 159 + q its rear as its front, then
    // q quarters times (R15u, version 75; q 1 to 96, x0.25 to x24, not a
    // whole factor up to 31, which keeps its own value); 2 is no value. A
    // factor under 2 is its own armour.
    body.u8(match rules.tank_armour {
        TankArmour::AsAuthored | TankArmour::Times(0 | 1) => 0,
        TankArmour::Times(2) => 1,
        TankArmour::Times(k) => k.min(127),
        TankArmour::RearAsFront(q) => {
            let q = q.max(1);
            if q % 4 == 0 && q / 4 <= 31 {
                128 + (q / 4) as u8
            } else if q <= 96 {
                159 + q as u8
            } else {
                // Beyond x24 in quarters: the nearest whole factor, to 31.
                128 + ((q + 2) / 4).clamp(1, 31) as u8
            }
        }
    });
    // Version 67 (R16): two bytes, after R15's 66.
    body.u8(match rules.held_wake {
        HeldWake::Authored => 0,
        HeldWake::Sighted => 1,
    });
    body.u8(match rules.craft_defence {
        CraftDefence::Authored => 0,
        CraftDefence::Engaged => 1,
    });
    // Version 68 (G15r): one byte, after R16's 67: 0 the tables as
    // authored, 1 corrected.
    body.u8(match rules.dependency_repairs {
        DependencyRepairs::Authored => 0,
        DependencyRepairs::Corrected => 1,
    });
    // Version 69 (R17): one byte, after G15r's 68. 0 both builds' pace, 1
    // the ground maps', 2 to 99 that share of both builds' speed.
    body.u8(match rules.spa3_pace {
        Spa3Pace::Original => 0,
        Spa3Pace::Ground => 1,
        Spa3Pace::Percent(p) => p.clamp(2, 99),
    });
    // Version 70 (R18): one byte, after R17's 69.
    body.u8(match rules.craft_trail {
        CraftTrail::Nose => 0,
        CraftTrail::Engines => 1,
    });
    // Version 71 (R19): one byte, after R18's 70. 0 the stand-in's aim, 1
    // both builds' mark.
    body.u8(match rules.player_attack {
        PlayerAttack::Aimed => 0,
        PlayerAttack::Struck => 1,
    });
    // Version 72 (R15t): one byte, after R19's 71. 0 bet2's LBTs withdraw
    // as authored, 1 never.
    body.u8(match rules.lbt_flee {
        LbtFlee::Authored => 0,
        LbtFlee::Never => 1,
    });
    // Version 74 (R17b): one byte, after R15t's 72 (73 appends nothing).
    // 0 the 1 g throw, 1 both builds' map gravity.
    body.u8(match rules.debris_gravity {
        DebrisGravity::OneG => 0,
        DebrisGravity::Map => 1,
    });
    // Version 77 (R19s): one byte, after R17b's 74 (75 and 76 append
    // nothing). 0 the entry writes neither, 1 both builds' two.
    body.u8(match rules.entry_flags {
        EntryFlags::Before => 0,
        EntryFlags::BothBuilds => 1,
    });
    // Version 78 (R17c): one byte, after R19s's 77. 0 through the roof, 1
    // reflected off it.
    body.u8(match rules.debris_roof {
        DebrisRoof::Through => 0,
        DebrisRoof::Bounces => 1,
    });
    // Version 81: one byte, after R17c's 78 (79 and 80 append nothing). 0
    // the records as recovered, 1 retimed, 2 (from 96) rebalanced, 3
    // (from 103) ranged.
    body.u8(match rules.weapon_pace {
        WeaponPace::Recovered => 0,
        WeaponPace::Retimed => 1,
        WeaponPace::Rebalanced => 2,
        WeaponPace::Ranged => 3,
    });
    // Version 82: one byte. 0 bare, 1 the tiers of `TIER_VERSION` 1.
    body.u8(match rules.roof_tiers {
        RoofTiers::Bare => 0,
        RoofTiers::Raised => 1,
    });
    // Version 83: one byte. 0 the recovered cycle, 1 planted (ADR 0109).
    body.u8(match ruleset.presentation.mech_gait {
        MechGait::Recovered => 0,
        MechGait::Planted => 1,
    });
    // Version 84: one byte. 0 the simulation's draws, 1 the presentation's
    // (ADR 0111).
    body.u8(match rules.cosmetic_draws {
        CosmeticDraws::Simulation => 0,
        CosmeticDraws::Presentation => 1,
    });
    // Version 89: one byte. 0 the original's snap, 1 a lifting jet's climb
    // kept (ADR 0124).
    body.u8(match rules.jump_lift {
        JumpLift::Recovered => 0,
        JumpLift::Climb => 1,
    });
    // Version 93: one byte. 0 the original's drop, 1 a slow walk-off
    // pushed out from the face (ADR 0128).
    body.u8(match rules.walkoff_push {
        WalkOffPush::Recovered => 0,
        WalkOffPush::Clear => 1,
    });
    // Version 94: one byte. 0 the original's crawl, 1 a missile that has
    // passed its target lets go (ADR 0163).
    body.u8(match rules.missile_let_go {
        MissileLetGo::Crawl => 0,
        MissileLetGo::LetGo => 1,
    });
    // Version 95: one byte. 0 the salted torso roll, 1 the original's draw
    // (ADR 0167).
    body.u8(match rules.torso_draw {
        TorsoDraw::Salted => 0,
        TorsoDraw::Drawn => 1,
    });
    // Version 95's second byte. 0 a weapon whose muzzle another section
    // throws fires on, 1 it goes with the part (ADR 0167).
    body.u8(match rules.thrown_muzzles {
        ThrownMuzzles::FireOn => 0,
        ThrownMuzzles::Destroyed => 1,
    });
    // Version 97: one byte. 0 a weapon with no muzzle of its own fires from
    // the stand-in, 1 it borrows its side pair's or the aim node (ADR 0177).
    body.u8(match rules.missing_muzzles {
        MissingMuzzles::StandIn => 0,
        MissingMuzzles::Borrowed => 1,
    });
    // Version 98: one byte. 0 a weapon is mounted in the first location
    // holding its code, 1 where both builds' MEK join puts it (ADR 0178).
    body.u8(match rules.mek_join {
        MekJoin::FirstMatch => 0,
        MekJoin::Original => 1,
    });
    // Version 99: one byte. 0 the drive walks level, 1 it feels the slope
    // it walks on (ADR 0174).
    body.u8(match rules.slope_pull {
        SlopePull::Level => 0,
        SlopePull::Pulled => 1,
    });
    // Version 100: one byte. 0 a guided missile steers at its target, 1 it
    // leads it (ADR 0199).
    body.u8(match rules.missile_lead {
        MissileLead::Pursuit => 0,
        MissileLead::Lead => 1,
    });
    // Version 101: one byte. 0 one crowd of bursts shared by every
    // launcher, 1 each launcher's own (ADR 0204).
    body.u8(match rules.splash_crowd {
        SplashCrowd::Shared => 0,
        SplashCrowd::PerLauncher => 1,
    });
    // Version 102: one byte. 0 a standing turned box's world box, 1 its
    // own frame's (ADR 0203).
    body.u8(match rules.turned_boxes {
        TurnedBoxes::World => 0,
        TurnedBoxes::OwnFrame => 1,
    });
    // Version 104: one byte. 0 the floor plane under a shot with nothing
    // in band, 1 the relief under it (ADR 0210).
    body.u8(match rules.shot_ground {
        ShotGround::Plane => 0,
        ShotGround::Relief => 1,
    });
    // Version 105: one byte. 0 the floor plane under an actor with nothing
    // in band, 1 the relief under it (ADR 0212).
    body.u8(match rules.actor_ground {
        ActorGround::Plane => 0,
        ActorGround::Relief => 1,
    });
    // Version 106: one byte. 0 every root as authored, 1 the DropShip
    // emplacement's on its origin (ADR 0213).
    body.u8(match rules.chassis_roots {
        ChassisRoots::Authored => 0,
        ChassisRoots::OnOrigin => 1,
    });
    // Version 107: one byte. 0 the state entry as this project ran it, 1
    // both builds' (ADR 0214).
    body.u8(match rules.state_entry {
        StateEntry::Held => 0,
        StateEntry::Recovered => 1,
    });
    // Version 108: one byte. 0 the floating sheets as the archive places
    // them, 1 set down (`mercs_app::sheet_floats`).
    body.u8(match rules.sheet_floats {
        SheetFloats::Authored => 0,
        SheetFloats::SetDown => 1,
    });
    // Version 109: one byte. 0 a flying path as authored, 1 held over the
    // terrain under it (`mercs_sim::path_clearance`).
    body.u8(match rules.path_clearance {
        PathClearance::Authored => 0,
        PathClearance::Held => 1,
    });
    // Version 110: one byte. 0 both builds' rest, 1 a pinned actor on the
    // plane and an emplacement on its surface (`mercs_sim::actor_rest`).
    body.u8(match rules.actor_rest {
        ActorRest::Before => 0,
        ActorRest::Settled => 1,
    });
    // Version 111: one byte. 0 both builds' seeker, 1 a guided missile but a
    // Streak turning less sharply (`mercs_sim::missile_agility`).
    body.u8(match rules.missile_agility {
        MissileAgility::Recovered => 0,
        MissileAgility::Sluggish => 1,
    });
    // Version 112: one byte. 0 no interceptor, 1 both builds', 2 Enhanced's
    // odds (`mercs_sim::anti_missile`).
    body.u8(match rules.anti_missile {
        AntiMissile::Absent => 0,
        AntiMissile::Recovered => 1,
        AntiMissile::Tuned => 2,
    });
    // Version 113: one byte. 0 a slender box is its world box, 1 drawn
    // (`mercs_app::slender_boxes`).
    body.u8(match rules.slender_boxes {
        SlenderBoxes::Boxed => 0,
        SlenderBoxes::Drawn => 1,
    });
    // Version 114: one byte. 0 a scripted ground vehicle drives its path,
    // 1 it rests on the relief (`mercs_sim::path_ground`).
    body.u8(match rules.path_ground {
        PathGround::Authored => 0,
        PathGround::OnRelief => 1,
    });
    // Version 115: one byte. 0 a lead by the integration's velocity, 1 by
    // the ground's rise under a walker (`mercs_sim::lead_rise`).
    body.u8(match rules.lead_rise {
        LeadRise::Level => 0,
        LeadRise::Ground => 1,
    });
    // Version 116: one byte. 0 the charge at a ground vehicle, 1 a place
    // beside its path (`mercs_sim::path_keep_off`).
    body.u8(match rules.path_keep_off {
        PathKeepOff::Charges => 0,
        PathKeepOff::Beside => 1,
    });
    // Version 117: one byte. 0 a stripped wreck's whole box, 1 no target
    // (`mercs_sim::stripped_wreck`).
    body.u8(match rules.stripped_wreck {
        StrippedWreck::WholeBox => 0,
        StrippedWreck::NoTarget => 1,
    });
    // Version 118: one byte. 0 unled, 1 a leading pilot's bearing, 2 its
    // bearing and pitch (`mercs_sim::ai_lead`).
    body.u8(match rules.ai_lead {
        AiLead::Unled => 0,
        AiLead::Bearing => 1,
        AiLead::BearingAndPitch => 2,
    });
    // Version 119: one byte. 0 the cursor's slot, 1 a mode pilot's whole
    // group (`mercs_sim::ai_group_fire`).
    body.u8(match rules.ai_group_fire {
        AiGroupFire::Cursor => 0,
        AiGroupFire::Group => 1,
    });
    // Version 120: one byte. 0 a sealed box is its world box, 1 drawn
    // (`mercs_app::sealed_boxes`).
    body.u8(match rules.sealed_boxes {
        SealedBoxes::Boxed => 0,
        SealedBoxes::Drawn => 1,
    });
    // Version 121: one byte. 0 a craft that lands stays where its task
    // ended, 1 it comes to rest on the ground (`mercs_sim::path_ground`).
    body.u8(match rules.landing {
        Landing::Hover => 0,
        Landing::OnGround => 1,
    });
    // Version 122: one byte. 0 a sealed box's floor is `RULE` 120's, 1
    // lowered (`mercs_app::sealed_boxes`).
    body.u8(match rules.sealed_floor {
        SealedFloor::Wide => 0,
        SealedFloor::Lowered => 1,
    });
    // Version 123: one byte. 0 an open box is its world box, 1 drawn
    // (`mercs_app::open_boxes`).
    body.u8(match rules.open_boxes {
        OpenBoxes::Boxed => 0,
        OpenBoxes::Drawn => 1,
    });
    // Version 124: one byte. 0 the AI's drive forward in the charge and the
    // unstick, 1 reversing on the manoeuvre's byte at once, 2 (from 130)
    // reversing once the walk cycle reaches its reverse node
    // (`mercs_sim::ai_backoff`).
    body.u8(match rules.ai_backoff {
        AiBackoff::Forward => 0,
        AiBackoff::Reverse => 1,
        AiBackoff::Cycle => 2,
    });
    // Version 125: one byte. 0 arm 0's standoff 15,000 for every actor, 1 the
    // pilot record's (`mercs_sim::ai_standoff`).
    body.u8(match rules.ai_standoff {
        AiStandoff::Flat => 0,
        AiStandoff::Record => 1,
    });
    // Version 126: one byte. 0 a craft flies straight at its goal, 1 a craft
    // the route table names flies its waypoints first (`mercs_sim::craft_routes`).
    body.u8(match rules.craft_routes {
        CraftRoutes::Straight => 0,
        CraftRoutes::Routed => 1,
    });
    // Version 129: one byte. 0 the player's group keys walk (one weapon a
    // press), 1 they sweep the group, 2 (from 133) they sweep it with the
    // original's chain trigger and one cursor, 3 (from 134) the cursor with
    // a group's fire button following the toggle, 4 (from 135) the walk
    // with a fire mode a weapon group, 5 (from 137) those modes with every
    // held group key firing its own group, 6 (from 142) those keys with a
    // weapon in several groups or none (`mercs_sim::group_keys`).
    body.u8(match rules.group_keys {
        GroupKeys::Walk => 0,
        GroupKeys::Sweep => 1,
        GroupKeys::Cursor => 2,
        GroupKeys::Toggle => 3,
        GroupKeys::Groups => 4,
        GroupKeys::Together => 5,
        GroupKeys::Shared => 6,
    });
    // Version 131: one byte. 0 an open box's floor is `RULE` 123's, 1
    // lowered (`mercs_app::open_boxes`).
    body.u8(match rules.open_floor {
        OpenFloor::Wide => 0,
        OpenFloor::Lowered => 1,
    });
    // Version 132: one byte. 0 the AI probes a piece drawn open as drawn, 1
    // as its old box (`mercs_sim::open_probe`).
    body.u8(match rules.open_probe {
        OpenProbe::Drawn => 0,
        OpenProbe::Boxed => 1,
    });
    // Version 136: one byte. 0 a net game's bot keeps its target when a
    // pilot hits it, 1 it turns on him (`mercs_sim::bot_react`).
    body.u8(match rules.bot_react {
        BotReact::Kept => 0,
        BotReact::Pilot => 1,
    });
    // Version 138: one byte. 0 a machine gun fires one round a unit, 1
    // three (`mercs_sim::machine_gun_rounds`).
    body.u8(match rules.machine_gun_rounds {
        MachineGunRounds::One => 0,
        MachineGunRounds::Three => 1,
        MachineGunRounds::Cycle => 2,
    });
    // Version 141: one byte. 0 an AI actor in `target` takes its window
    // against its legs, a plain pilot's torso not asked; 1 every pilot's
    // torso turns onto its target (`mercs_sim::target_aim`).
    body.u8(match rules.target_aim {
        TargetAim::Legs => 0,
        TargetAim::Torso => 1,
    });
    // Version 143: one byte. 0 no sideways drive; 1 a hovercraft seat
    // strafes (`mercs_sim::hover_strafe`).
    body.u8(match rules.hover_strafe {
        HoverStrafe::Off => 0,
        HoverStrafe::Strafe => 1,
    });
    // Version 145: one byte. 0 nothing keeps craft apart; 1 a fighter gives
    // way to another of its flight (`mercs_sim::craft_spacing`).
    body.u8(match rules.craft_spacing {
        CraftSpacing::Off => 0,
        CraftSpacing::Kept => 1,
    });
    // Version 146: one byte. 0 lut1scn1's Boom groups at their own markers;
    // 1 on the bait, their nukes' sweep alone; 2 on the bait, the whole
    // effect (`mercs_sim::trap_markers`).
    body.u8(match rules.trap_markers {
        TrapMarkers::Windows => 0,
        TrapMarkers::Dos => 1,
        TrapMarkers::DosFull => 2,
    });
    // Version 147: one byte. 0 a pilot's MASC does nothing, 1 the original's,
    // 2 (from 148) MechWarrior Online's (`mercs_sim::masc`).
    body.u8(match rules.masc {
        Masc::Absent => 0,
        Masc::Original => 1,
        Masc::Online => 2,
    });
    // Version 149: one byte. 0 a hired aerotech pilot stays behind, 1 he
    // flies (`mercs_sim::hired_fighter`).
    body.u8(match rules.hired_fighter {
        HiredFighter::Absent => 0,
        HiredFighter::Flown => 1,
    });
    // Version 150: one byte. 0 with no order he circles the player and
    // answers nobody; 1 he answers a craft after him; 2 he flies at the
    // player; 3 he answers a craft and evades the rest (`mercs_sim::hired_fighter::HiredConduct`).
    // And 4 more where he flies the fighter his record names, not the Stuka
    // (`mercs_sim::hired_fighter::HiredModel`).
    let conduct = match rules.hired_conduct {
        HiredConduct::Escort => 0,
        HiredConduct::Defends => 1,
        HiredConduct::Direct => 2,
        HiredConduct::Evades => 3,
    };
    body.u8(match rules.hired_model {
        HiredModel::Stuka => conduct,
        HiredModel::Own => conduct + 4,
    });
    // Version 151: one byte. Whose rules send an actor to its group's leader
    // where they name him: 0 nobody's, 1 the player's group's, 2 every
    // group's (`mercs_sim::leader_selector`).
    body.u8(match rules.leader_selector {
        LeaderSelector::WorldSlot => 0,
        LeaderSelector::PlayersGroup => 1,
        LeaderSelector::EveryGroup => 2,
    });
    // Version 152: one byte. 0 an order that waits for a lost DropShip
    // waits for good, 1 it goes on (`mercs_sim::craft_arrivals`).
    body.u8(match rules.craft_arrivals {
        CraftArrivals::Awaited => 0,
        CraftArrivals::Granted => 1,
    });
    // Version 153: one byte. 0 a fighter without its engines hovers, 1 it
    // crashes (`mercs_sim::engine_loss`).
    body.u8(match rules.engine_loss {
        EngineLoss::Hovers => 0,
        EngineLoss::Crashes => 1,
    });
    // Version 154: one byte. 0 sol1's champions start in the middle of the
    // arena, 1 in their caves (`mercs_sim::arena_starts`).
    body.u8(match rules.arena_starts {
        ArenaStarts::Titanium => 0,
        ArenaStarts::Dos => 1,
    });
    // Version 155: one byte. 0 a Clan Jenner stands on the Inner Sphere's
    // chassis, 1 on the Jenner IIC's (`mercs_sim::clan_jenner`).
    body.u8(match rules.clan_jenner {
        ClanJenner::InnerSphere => 0,
        ClanJenner::Iic => 1,
    });
    // Version 156: one byte. 0 a scene that loads no formations has none, 1
    // the standard ones (`mercs_sim::scene_formations`).
    body.u8(match rules.scene_formations {
        SceneFormations::Authored => 0,
        SceneFormations::Standard => 1,
    });
    // Version 157: one byte. 0 an actor that gets nowhere presses on, 1 it
    // backs off and goes round (`mercs_sim::way_out`).
    body.u8(match rules.way_out {
        WayOut::Presses => 0,
        WayOut::BacksOff => 1,
    });
    // Version 158: one byte. Whether the held Mechs near one that is hit wake
    // with it: 0 each wakes for itself, 1 those within 600 m wake together on
    // the Luthien missions (`mercs_sim::wake_together`).
    body.u8(match rules.wake_together {
        WakeTogether::Alone => 0,
        WakeTogether::Together => 1,
    });
    // Version 159: one byte. How long a held Mech woken by an attack takes to
    // start up: 0 the six to eight seconds of any start-up, 1 three seconds
    // (`mercs_sim::quick_start`).
    body.u8(match rules.quick_start {
        QuickStart::Cold => 0,
        QuickStart::Quick => 1,
    });
    // Version 160: one byte. Whether a shot does less damage past its listed
    // range: 0 all of it to the end of its flight, 1 from the listed range a
    // straight line down to nothing at double (`mercs_sim::range_falloff`).
    body.u8(match rules.range_falloff {
        RangeFalloff::Whole => 0,
        RangeFalloff::Falls => 1,
    });
    // Version 161: one byte. Whether an AI pilot fires past his weapons'
    // listed range at who attacked him: 0 never, 1 with energy weapons and
    // Gauss rifles, to where the shot still does a quarter of its damage
    // (`mercs_sim::long_fire`).
    body.u8(match rules.long_fire {
        LongFire::Listed => 0,
        LongFire::Long => 1,
    });
}

fn write_career(body: &mut Body, career: &Career) {
    body.u8(career.mode.shell_mode() as u8);
    body.str(&career.slot_name);
    body.str(&career.unit_name);
    body.i32(career.balance);
    body.i32(career.identifier_counter);
    let rates = career.expense_rates;
    for rate in [
        rates.per_mech_a,
        rates.per_mech_b,
        rates.flat_a,
        rates.flat_b,
        rates.flat_c,
    ] {
        body.i32(rate);
    }
    body.i32(career.roster_size_limit);
    for done in career.named_scenario_completion {
        body.bool(done);
    }
    body.bool(career.free_play_unlocked);
    body.bool(career.terminated);
}

/// The launch codec's version ([`encode_launch`]). 2 appends each slot's
/// weapon-group fire modes (tester feedback item 23); 3 each slot's weapon
/// sets after them (item 29, [`write_weapon_sets`]). The writer takes the
/// lowest version that holds the launch, so one with no mode set keeps
/// version 1's bytes, one with no set version 2's, and a recording made
/// before them reads as it did.
///
/// 4 appends one slot after the lance's: the hired aerotech pilot's (`RULE`
/// 149, ADR 0321), written only for a launch he is in.
///
/// 5 appends each slot's damaged parts (ADR 0336) and says before that slot
/// whether there is one, since a launch without him may have them.
const LAUNCH_VERSION: u16 = 5;

/// **A launch as bytes**, for a recorded flight
/// (`docs/PLAN_SCRIPTED_CAMERA.md`): everything the mission build reads
/// from it, the Mechs in the save's own record and the ruleset in its own
/// column, so a recording made today replays the same mission. Not a save
/// chunk; a launch is never persisted with a career.
#[must_use]
pub fn encode_launch(launch: &crate::career::Launch) -> Vec<u8> {
    let mut body = Body::default();
    let moded = std::iter::once(&launch.player)
        .chain(&launch.lance)
        .any(|slot| fire_mode_bits(slot.mech.group_fire) != 0);
    let shared = std::iter::once(&launch.player)
        .chain(&launch.lance)
        .any(|slot| !slot.mech.shared_weapon_sets().is_empty());
    let damaged = std::iter::once(&launch.player)
        .chain(&launch.lance)
        .any(|slot| slot.mech.fitted_damaged().next().is_some());
    let version = if damaged {
        LAUNCH_VERSION
    } else if launch.aerotech.is_some() {
        4
    } else if shared {
        3
    } else if moded {
        2
    } else {
        1
    };
    body.u16(version);
    body.u16(RULESET_VERSION);
    write_ruleset(&mut body, &launch.ruleset);
    body.str(&launch.scene);
    body.i32(launch.star_index);
    let slot_of = |body: &mut Body, slot: &crate::career::LanceSlot| {
        write_slot(body, slot);
        if version >= 2 {
            body.u8(fire_mode_bits(slot.mech.group_fire));
        }
        if version >= 3 {
            write_weapon_sets(body, &slot.mech.shared_weapon_sets());
        }
        if version >= 5 {
            write_damaged_parts(body, &slot.mech.fitted_damaged().collect::<Vec<_>>());
        }
    };
    slot_of(&mut body, &launch.player);
    body.u32(u32::try_from(launch.lance.len()).expect("a lance under four billion"));
    for slot in &launch.lance {
        slot_of(&mut body, slot);
    }
    if version >= 5 {
        body.bool(launch.aerotech.is_some());
    }
    if let Some(aerotech) = &launch.aerotech {
        slot_of(&mut body, aerotech);
    }
    body.bool(launch.generated.is_some());
    if let Some(generated) = &launch.generated {
        body.u32(generated.seed);
        body.i32(generated.year);
        body.str(&generated.faction);
        body.str(&generated.briefing);
        body.u32(u32::try_from(generated.resources.len()).expect("resources under four billion"));
        for (name, bytes) in &generated.resources {
            body.str(name);
            write_blob(&mut body, bytes);
        }
    }
    body.bool(launch.crest.is_some());
    if let Some(crest) = &launch.crest {
        write_blob(&mut body, &crest.rgba);
    }
    body.bytes
}

/// **A ruleset as bytes**, in its own versioned column, for a recorded
/// flight's resolved rules.
#[must_use]
pub fn encode_ruleset(ruleset: &Ruleset) -> Vec<u8> {
    let mut body = Body::default();
    body.u16(RULESET_VERSION);
    write_ruleset(&mut body, ruleset);
    body.bytes
}

/// **A ruleset from [`encode_ruleset`]'s bytes**: a recorded flight's.
///
/// **A rule the bytes predate is the original's here, not the column's**
/// (2026-10-12). A career's save takes its preset's column for a setting
/// it predates, so it keeps its preset; a recording has to replay as it was
/// flown, and it was flown without the rule. So a version-13 recording
/// replays with the missile lock earned for the selected weapon alone
/// (ADR 0051), as the relief's version 12 already takes the flat floor
/// whatever the column.
pub fn decode_ruleset(bytes: &[u8]) -> Result<Ruleset, SaveError> {
    let mut cursor = Cursor {
        chunk: "ruleset",
        bytes,
        at: 0,
    };
    let version = cursor.version(READABLE_RULESET_VERSION)?;
    // As stored: a career's correction ([`take_corrections`]) is not a
    // recording's.
    let mut ruleset = read_ruleset_as_stored(&mut cursor, version)?;
    // Flown before the Mech models were recorded (version 9): drawn with
    // the archive's, which both columns were until version 51 (B13).
    if version < 9 {
        ruleset.presentation.mech_models = MechModels::Archive;
    }
    if version < 14 {
        ruleset.rules.missile_lock = MissileLock::SelectedWeapon;
    }
    // Flown before the hull's volumes followed its drawing (version 16):
    // they stood where the archive puts them.
    if version < 16 {
        ruleset.rules.hull_alignment = HullAlignment::Authored;
    }
    // Flown before the lock asked for a sight line (version 18): it locked
    // through anything, as the original does.
    if version < 18 {
        ruleset.rules.missile_sight = MissileSight::Ignored;
    }
    // Flown before Mechs passed through the nuke markers (version 20): they
    // were solid, as the original's sweep has them.
    if version < 20 {
        ruleset.rules.nuke_markers = NukeMarkers::Solid;
    }
    // Flown before a NARC hit planted its beacon (version 21): nothing did.
    // (Classic's lock through anything at 18, 19 and 20 is as stored.)
    if version < 21 {
        ruleset.rules.narc_beacon = NarcBeacon::Unplanted;
    }
    // Flown before the stray wreck part was gathered in (version 23): it
    // hung where the archive puts it.
    if version < 23 {
        ruleset.rules.wreck_parts = WreckParts::Authored;
    }
    // Flown before the sky was recorded (version 24): the original's, which
    // was every flight's unless `MERCS_SKY` said otherwise.
    if version < 24 {
        ruleset.presentation.sky = SkyStyle::Original;
    }
    // Flown before the missiles steered as the original's (version 25): at
    // the sphere's centre, every impact the swept test's.
    if version < 25 {
        ruleset.rules.missile_aim = MissileAim::SphereCentre;
    }
    // Flown before the falls were recorded (version 26): nothing fell.
    if version < 26 {
        ruleset.presentation.falls = Falls::None;
    }
    // Flown before an empty section stood until struck (version 27): lost
    // on the first tick.
    if version < 27 {
        ruleset.rules.empty_sections = EmptySections::Lost;
    }
    // Flown before a lost leg granted a disable objective (version 28): only
    // a missed leg's deadline did.
    if version < 28 {
        ruleset.rules.disable_on_leg = DisableOnLeg::Deadline;
    }
    // Flown before the AI was taught the relief (version 29): the recovered
    // rules. (The relief itself is as stored, from version 12.)
    if version < 29 {
        ruleset.rules.relief_ai = ReliefAi::Recovered;
    }
    // Flown before the pair test compared origins, the flyers were drawn and
    // a head kill threw the head (version 30): positions, the rest height,
    // the head kept.
    if version < 30 {
        ruleset.rules.pair_frame = PairFrame::Positions;
        ruleset.rules.flyer_class = FlyerClass::RestHeight;
        ruleset.rules.head_throw = HeadThrow::Kept;
    }
    // Flown before sig2's power plant was settled on the ground (version
    // 31): it stood where the archive puts it.
    if version < 31 {
        ruleset.rules.structure_footing = StructureFooting::Authored;
    }
    // Flown before a flyer killed in the air fell and a Mech off a cliff's
    // top fell by gravity (version 32): the wreck hovered and the band
    // followed the face.
    if version < 32 {
        ruleset.rules.flyer_wrecks = FlyerWrecks::Hover;
        ruleset.rules.walk_off = WalkOff::Follow;
    }
    // Flown before every other structure of the table was settled (version
    // 33): settled meant sig2's plant alone, where a career takes the column
    // ([`read_ruleset_as_stored`]).
    if version < 33
        && matches!(
            ruleset.rules.structure_footing,
            StructureFooting::SettledAll | StructureFooting::SettledDoubtful
        )
    {
        ruleset.rules.structure_footing = StructureFooting::Settled;
    }
    // Flown before `buz1scn1`'s mesa came down (version 34): on its
    // authored top, 1,859 m up.
    if version < 34 {
        ruleset.rules.buz1_mesa = Buz1Mesa::Authored;
    }
    // Flown before the wol trees and gra1's boat were settled (version 35):
    // settled meant the census's table without them, where a career takes
    // the column ([`read_ruleset_as_stored`]).
    if version < 35 && ruleset.rules.structure_footing == StructureFooting::SettledDoubtful {
        ruleset.rules.structure_footing = StructureFooting::SettledAll;
    }
    // Flown before a splash measured from the origin and a wreck's fire
    // followed it (version 36, a placeholder): from the position, the fire
    // where the death lit it but for a falling flyer's (V10's).
    if version < 36 {
        ruleset.rules.splash_centre = SplashCentre::Position;
        ruleset.rules.wreck_burn = WreckBurn::AtDeath;
    }
    // Flown before the AI's probe followed the ground (version 37): level
    // from its feet.
    if version < 37 {
        ruleset.rules.ai_probe = AiProbe::Level;
    }
    // Flown before the path tasks' corrections (version 38): spa2's carrier
    // unposed for its climb, the fly-on measured in the authored frame and
    // the cages carrying their Mechs up.
    if version < 38 {
        ruleset.rules.path_repairs = PathRepairs::Before;
    }
    // Flown before the original's difficulty (version 39): no multiplier,
    // and the durability the recording stored, Enhanced's 2.0 among them.
    if version < 39 {
        ruleset.rules.difficulty = Difficulty::Unscaled;
    }
    // Flown before a splash reached by the model's stored sphere (version
    // 40): the farthest corner from the model's origin. A recording keeps
    // the durability it stored; the career's correction is not a
    // recording's.
    if version < 40 {
        ruleset.rules.splash_sphere = SplashSphere::Origin;
    }
    // Flown before G9's version 43: every AI actor on the compiled 1.0,
    // spa2's Merc Mechs hidden for the mission and its carrier leaving at
    // its authored speed.
    if version < 43 {
        ruleset.rules.actor_gravity = ActorGravity::Standard;
        ruleset.rules.spa2_repairs = Spa2Repairs::Before;
    }
    // Flown before `buz1scn1`'s mesa was mended (version 44, a
    // placeholder): lowered meant W12's mesa, where a career takes the
    // column ([`read_ruleset_as_stored`]).
    if version < 44 && ruleset.rules.buz1_mesa == Buz1Mesa::Mended {
        ruleset.rules.buz1_mesa = Buz1Mesa::Lowered;
    }
    // Flown before G10's version 46: every spawn left at its marker's height
    // to fall.
    if version < 46 {
        ruleset.rules.spawn_drop = SpawnDrop::Fall;
    }
    // Flown before G11's version 49: the jump gate asked of every class.
    if version < 49 {
        ruleset.rules.manoeuvre_gate = ManoeuvreGate::Every;
    }
    // Flown before R10's version 50: the recovered pass.
    if version < 50 {
        ruleset.rules.ai_steering = AiSteering::Recovered;
    }
    // Flown before G12's version 52: the mission tables as authored.
    if version < 52 {
        ruleset.rules.objective_repairs = ObjectiveRepairs::Authored;
    }
    // Flown before R11's version 54: the start as authored, the centre's
    // side.
    if version < 54 {
        ruleset.rules.spawn_placement = SpawnPlacement::Authored;
        ruleset.rules.obstacle_side = ObstacleSide::Centre;
    }
    // Flown before W15's version 55: a destroyed static still swept and
    // stood on, a polygon of either facing stood on.
    if version < 55 {
        ruleset.rules.world_collision = WorldCollision::Before;
    }
    // Flown before R11's follow-up's version 56: the hand-back.
    if version < 56 {
        ruleset.rules.ai_hold = AiHold::HandedBack;
    }
    // Flown before R11's second follow-up's version 57: every probe from the
    // actor's centre.
    if version < 57 {
        ruleset.rules.ai_reach = AiReach::FromCentre;
    }
    // Flown before D9's version 59: a splash's heat into the struck Mech's.
    if version < 59 {
        ruleset.rules.splash_heat = SplashHeat::Delivered;
    }
    // Flown before R12's version 60: R11's start beside a building alone.
    if version < 60 {
        ruleset.rules.spawn_clear = SpawnClear::Buildings;
    }
    // Flown before G13's version 61: a record that bound nothing kept
    // pending.
    if version < 61 {
        ruleset.rules.unbound_targets = UnboundTargets::Pending;
    }
    // Flown before R12's follow-up's version 62: an AI jump pushed anywhere.
    if version < 62 {
        ruleset.rules.jump_landing = JumpLanding::Anywhere;
    }
    // Flown before R13's version 63: the controller's 300 a tick, a
    // waiting fighter standing still, the cached refresh.
    if version < 63 {
        ruleset.rules.craft_climb = CraftClimb::PerUpdate;
        ruleset.rules.craft_patrol = CraftPatrol::Held;
        ruleset.rules.craft_course = CraftCourse::Cached;
    }
    // Flown before R14's version 64: every formation slot turned unconverted.
    if version < 64 {
        ruleset.rules.formation_frame = FormationFrame::Unconverted;
    }
    // Flown before D10's version 65: every flamer's hit whole.
    if version < 65 {
        ruleset.rules.flamer_heat_cap = FlamerHeatCap::Uncapped;
    }
    // Flown before R15's version 66: bet2's tank held in its fight, on its
    // own armour. Its jump test is as stored
    // (the forecast from 62, anywhere before).
    if version < 66 {
        ruleset.rules.tank_drive = TankDrive::Held;
        ruleset.rules.tank_armour = TankArmour::AsAuthored;
    }
    // Flown before R16's version 67: lut4's ravine group and wol1's
    // defenders as both builds have them.
    if version < 67 {
        ruleset.rules.held_wake = HeldWake::Authored;
        ruleset.rules.craft_defence = CraftDefence::Authored;
    }
    // Flown before G15r's version 68: the mission tables as authored.
    if version < 68 {
        ruleset.rules.dependency_repairs = DependencyRepairs::Authored;
    }
    // Flown before R17's version 69: spa3 at both builds' pace.
    if version < 69 {
        ruleset.rules.spa3_pace = Spa3Pace::Original;
    }
    // Flown before R18's version 70: a class 8 craft's smoke at its nose.
    // Its patrol is as stored (the aerodynes from 63, held before).
    if version < 70 {
        ruleset.rules.craft_trail = CraftTrail::Nose;
    }
    // Flown before R19's version 71: the player attacking what lay under
    // his reticle on a tick he fired.
    if version < 71 {
        ruleset.rules.player_attack = PlayerAttack::Aimed;
    }
    // Flown before R15t's version 72: bet2's LBTs withdrawing as authored.
    if version < 72 {
        ruleset.rules.lbt_flee = LbtFlee::Authored;
    }
    // Flown before R17b's version 74: debris thrown and dropped as at 1 g.
    if version < 74 {
        ruleset.rules.debris_gravity = DebrisGravity::OneG;
    }
    // Flown before R19s's version 77: the entry writes neither.
    if version < 77 {
        ruleset.rules.entry_flags = EntryFlags::Before;
    }
    // Flown before R17c's version 78: debris rises through a roof.
    if version < 78 {
        ruleset.rules.debris_roof = DebrisRoof::Through;
    }
    // Flown before version 81: the weapon records as recovered.
    if version < 81 {
        ruleset.rules.weapon_pace = WeaponPace::Recovered;
    }
    // Flown before version 82: the roofs bare.
    if version < 82 {
        ruleset.rules.roof_tiers = RoofTiers::Bare;
    }
    // Flown before version 84: the simulation's draws.
    if version < 84 {
        ruleset.rules.cosmetic_draws = CosmeticDraws::Simulation;
    }
    // Flown before version 89: the original's snap.
    if version < 89 {
        ruleset.rules.jump_lift = JumpLift::Recovered;
    }
    // Flown before version 93: the original's drop off an edge.
    if version < 93 {
        ruleset.rules.walkoff_push = WalkOffPush::Recovered;
    }
    // Flown before version 94: the original's crawl after a miss.
    if version < 94 {
        ruleset.rules.missile_let_go = MissileLetGo::Crawl;
    }
    // Flown before version 95: the salted torso roll.
    if version < 95 {
        ruleset.rules.torso_draw = TorsoDraw::Salted;
    }
    // Flown before version 95: a weapon whose muzzle is thrown fires on.
    if version < 95 {
        ruleset.rules.thrown_muzzles = ThrownMuzzles::FireOn;
    }
    // Flown before version 97: a weapon with no muzzle fires from the
    // stand-in.
    if version < 97 {
        ruleset.rules.missing_muzzles = MissingMuzzles::StandIn;
    }
    // Flown before version 98: the first location holding a weapon's code.
    if version < 98 {
        ruleset.rules.mek_join = MekJoin::FirstMatch;
    }
    // Flown before version 99: the drive walks level.
    if version < 99 {
        ruleset.rules.slope_pull = SlopePull::Level;
    }
    // Flown before version 100: a guided missile steers at its target.
    if version < 100 {
        ruleset.rules.missile_lead = MissileLead::Pursuit;
    }
    // Flown before version 101: one crowd of bursts for every launcher.
    if version < 101 {
        ruleset.rules.splash_crowd = SplashCrowd::Shared;
    }
    // Flown before version 102: a standing turned box's world box.
    if version < 102 {
        ruleset.rules.turned_boxes = TurnedBoxes::World;
    }
    // Flown before version 104: the floor plane under a shot with nothing
    // in band.
    if version < 104 {
        ruleset.rules.shot_ground = ShotGround::Plane;
    }
    // Flown before version 105: the floor plane under an actor with
    // nothing in band.
    if version < 105 {
        ruleset.rules.actor_ground = ActorGround::Plane;
    }
    // Flown before version 106: every root as the archive authors it.
    if version < 106 {
        ruleset.rules.chassis_roots = ChassisRoots::Authored;
    }
    // Flown before version 107: the state entry as this project ran it.
    if version < 107 {
        ruleset.rules.state_entry = StateEntry::Held;
    }
    // Flown before version 108: the floating sheets where the archive
    // places them.
    if version < 108 {
        ruleset.rules.sheet_floats = SheetFloats::Authored;
    }
    // Flown before version 109: every path task where its path puts it.
    if version < 109 {
        ruleset.rules.path_clearance = PathClearance::Authored;
    }
    // Flown before version 110: both builds' rest.
    if version < 110 {
        ruleset.rules.actor_rest = ActorRest::Before;
    }
    // Flown before version 111: both builds' seeker.
    if version < 111 {
        ruleset.rules.missile_agility = MissileAgility::Recovered;
    }
    // Flown before version 112: no interceptor, an AMS fired as a gun.
    if version < 112 {
        ruleset.rules.anti_missile = AntiMissile::Absent;
    }
    // Flown before version 113: a slender box is its world box.
    if version < 113 {
        ruleset.rules.slender_boxes = SlenderBoxes::Boxed;
    }
    // Flown before version 114: a scripted ground vehicle drives its path.
    if version < 114 {
        ruleset.rules.path_ground = PathGround::Authored;
    }
    // Flown before version 115: a lead by the integration's velocity.
    if version < 115 {
        ruleset.rules.lead_rise = LeadRise::Level;
    }
    // Flown before version 116: the charge at a ground vehicle.
    if version < 116 {
        ruleset.rules.path_keep_off = PathKeepOff::Charges;
    }
    // Flown before version 117: a stripped wreck keeps its whole box.
    if version < 117 {
        ruleset.rules.stripped_wreck = StrippedWreck::WholeBox;
    }
    // Flown before version 118: every pilot aims at its target.
    if version < 118 {
        ruleset.rules.ai_lead = AiLead::Unled;
    }
    // Flown before version 119: every AI pilot fires the cursor's slot.
    if version < 119 {
        ruleset.rules.ai_group_fire = AiGroupFire::Cursor;
    }
    // Flown before version 120: a sealed box is its world box.
    if version < 120 {
        ruleset.rules.sealed_boxes = SealedBoxes::Boxed;
    }
    // Flown before version 121: a craft that lands stays where its task
    // ended.
    if version < 121 {
        ruleset.rules.landing = Landing::Hover;
    }
    // Flown before version 122: a sealed box's floor is `RULE` 120's.
    if version < 122 {
        ruleset.rules.sealed_floor = SealedFloor::Wide;
    }
    // Flown before version 123: an open box is its world box.
    if version < 123 {
        ruleset.rules.open_boxes = OpenBoxes::Boxed;
    }
    // Flown before version 124: the charge and the unstick drive forward.
    if version < 124 {
        ruleset.rules.ai_backoff = AiBackoff::Forward;
    }
    // Flown before version 125: arm 0 closes to 15,000 for every actor.
    if version < 125 {
        ruleset.rules.ai_standoff = AiStandoff::Flat;
    }
    // Flown before version 126: every craft flies straight at its goal.
    if version < 126 {
        ruleset.rules.craft_routes = CraftRoutes::Straight;
    }
    // Flown before version 129: the player's group keys walk.
    if version < 129 {
        ruleset.rules.group_keys = GroupKeys::Walk;
    }
    // Flown before version 131: an open box's floor is `RULE` 123's.
    if version < 131 {
        ruleset.rules.open_floor = OpenFloor::Wide;
    }
    // Flown before version 132: the AI probes a piece drawn open as drawn.
    if version < 132 {
        ruleset.rules.open_probe = OpenProbe::Drawn;
    }
    // Flown before version 136: a net game's bot keeps its target.
    if version < 136 {
        ruleset.rules.bot_react = BotReact::Kept;
    }
    // Flown before version 138: a machine gun's one round a unit.
    if version < 138 {
        ruleset.rules.machine_gun_rounds = MachineGunRounds::One;
    }
    // Flown before version 141: a plain pilot in `target` aims by its legs.
    if version < 141 {
        ruleset.rules.target_aim = TargetAim::Legs;
    }
    // Flown before version 143: no hovercraft seat strafed.
    if version < 143 {
        ruleset.rules.hover_strafe = HoverStrafe::Off;
    }
    // Flown before version 145: no craft gave way.
    if version < 145 {
        ruleset.rules.craft_spacing = CraftSpacing::Off;
    }
    // Flown before version 146: lut1scn1's trap at its own markers.
    if version < 146 {
        ruleset.rules.trap_markers = TrapMarkers::Windows;
    }
    // Flown before version 147: no MASC.
    if version < 147 {
        ruleset.rules.masc = Masc::Absent;
    }
    // Flown before version 149: no hired fighter.
    if version < 149 {
        ruleset.rules.hired_fighter = HiredFighter::Absent;
    }
    // Flown before version 150: he circles in the Stuka and answers nobody.
    if version < 150 {
        ruleset.rules.hired_conduct = HiredConduct::Escort;
        ruleset.rules.hired_model = HiredModel::Stuka;
    }
    // Flown before version 151: the leader's selector was world slot 1.
    if version < 151 {
        ruleset.rules.leader_selector = LeaderSelector::WorldSlot;
    }
    // Flown before version 152: no lost arrival granted.
    if version < 152 {
        ruleset.rules.craft_arrivals = CraftArrivals::Awaited;
    }
    // Flown before version 153: a fighter without its engines hovers.
    if version < 153 {
        ruleset.rules.engine_loss = EngineLoss::Hovers;
    }
    // Flown before version 154: sol1's champions start in the middle.
    if version < 154 {
        ruleset.rules.arena_starts = ArenaStarts::Titanium;
    }
    // Flown before version 155: a Clan Jenner is the Inner Sphere's.
    if version < 155 {
        ruleset.rules.clan_jenner = ClanJenner::InnerSphere;
    }
    // Flown before version 156: wou1's lance had no formation.
    if version < 156 {
        ruleset.rules.scene_formations = SceneFormations::Authored;
    }
    // Flown before version 157: an actor that gets nowhere presses on.
    if version < 157 {
        ruleset.rules.way_out = WayOut::Presses;
    }
    // Flown before version 158: each held Mech woke for itself.
    if version < 158 {
        ruleset.rules.wake_together = WakeTogether::Alone;
    }
    // Flown before version 159: a held Mech woken by an attack started from
    // cold.
    if version < 159 {
        ruleset.rules.quick_start = QuickStart::Cold;
    }
    // Flown before version 160: a shot did all of its damage to the end of
    // its flight.
    if version < 160 {
        ruleset.rules.range_falloff = RangeFalloff::Whole;
    }
    // Flown before version 161: an AI pilot fired inside his listed ranges
    // alone.
    if version < 161 {
        ruleset.rules.long_fire = LongFire::Listed;
    }
    Ok(ruleset)
}

/// **A co-op player's Mech and the company's inventory** (ADR 0222 §5), as
/// the lobby sends them for the player's Mechlab: the save's own records,
/// version-framed. Not save chunks.
///
/// **The Mech's record at version 2 carries its fire modes** (tester
/// feedback item 32), a byte after the lab's mark, a bit a group, so a co-op
/// player's lab shows and sets them; a Mech with none set is written at
/// version 1, byte for byte what it was. The inventory's record stays at
/// version 1.
#[must_use]
pub fn encode_coop_mech(mech: &Mech, inventory: &[Item]) -> (Vec<u8>, Vec<u8>) {
    let modes = fire_mode_bits(mech.group_fire);
    let sets = mech.shared_weapon_sets();
    let damaged: Vec<u16> = mech.fitted_damaged().collect();
    let version = if !damaged.is_empty() {
        COOP_MECH_VERSION
    } else if !sets.is_empty() {
        3
    } else if modes != 0 {
        2
    } else {
        1
    };
    let mut m = Body::default();
    m.u16(version);
    // The `MECH` chunk's body at its version 4, the half aside.
    write_mech(&mut m, mech);
    m.bool(mech.repair_config.is_some());
    if let Some(reference) = &mech.repair_config {
        let mut target = mech.clone();
        target.config = reference.clone();
        target.repair_config = None;
        target.repair_levels = None;
        write_mech(&mut m, &target);
    }
    m.bool(mech.lab_committed);
    if version >= 2 {
        m.u8(modes);
    }
    if version >= 3 {
        write_weapon_sets(&mut m, &sets);
    }
    if version >= 4 {
        write_damaged_parts(&mut m, &damaged);
    }
    let mut i = Body::default();
    i.u16(COOP_RECORD_VERSION);
    i.u32(u32::try_from(inventory.len()).unwrap_or(u32::MAX));
    for item in inventory {
        write_item(&mut i, item);
    }
    (m.bytes, i.bytes)
}

/// The bytes of [`encode_coop_mech`]'s inventory record for `items` items:
/// its version and count, then fifteen an item. The lobby's state refuses a
/// record past 64 KiB (`mercs_net::coop::MAX_INVENTORY_RECORD`), 4,368
/// items, which is what sets [`crate::career::DROPSHIP_CAPACITY_SLOTS`].
#[must_use]
pub const fn coop_inventory_bytes(items: usize) -> usize {
    6 + 15 * items
}

/// **[`encode_coop_mech`]'s Mech record alone**, with no inventory (a net
/// game's seated design, protocol 30: what the server derived and tells
/// every client, `mercs_net::msg::SlotDesign`).
pub fn decode_coop_mech_alone(mech: &[u8]) -> Result<Mech, SaveError> {
    let mut none = Body::default();
    none.u16(COOP_RECORD_VERSION);
    none.u32(0);
    decode_coop_mech(mech, &none.bytes).map(|(mech, _)| mech)
}

/// [`encode_coop_mech`]'s two records read back, refused by name where they
/// run out or a field is out of its range.
pub fn decode_coop_mech(mech: &[u8], inventory: &[u8]) -> Result<(Mech, Vec<Item>), SaveError> {
    let mut cursor = Cursor {
        chunk: "co-op Mech",
        bytes: mech,
        at: 0,
    };
    let version = cursor.version(COOP_MECH_VERSION)?;
    let mut read = read_mech(&mut cursor)?;
    if cursor.bool("repair target present")? {
        let mut levels = [[0; 3]; 8];
        for section in &mut levels {
            for value in section {
                *value = cursor.i32("repair target")?;
            }
        }
        read.repair_levels = Some(levels);
    }
    if cursor.bool("repair reference present")? {
        let reference = read_mech(&mut cursor)?;
        if cursor.bool("nested repair levels")? || reference.identity != read.identity {
            return Err(cursor.invalid("repair reference"));
        }
        read.repair_config = Some(reference.config);
    }
    read.lab_committed = cursor.bool("lab committed")?;
    if version >= 2 {
        read.group_fire =
            fire_modes_of(cursor.u8("fire modes")?).ok_or_else(|| cursor.invalid("fire modes"))?;
    }
    if version >= 3 {
        read.weapon_sets = read_weapon_sets(&mut cursor)?;
    }
    if version >= 4 {
        read.damaged_parts = read_damaged_parts(&mut cursor)?;
    }
    if cursor.at != mech.len() {
        return Err(cursor.invalid("co-op Mech length"));
    }
    let mut cursor = Cursor {
        chunk: "co-op inventory",
        bytes: inventory,
        at: 0,
    };
    cursor.version(COOP_RECORD_VERSION)?;
    let count = cursor.u32("co-op inventory count")?;
    let mut items = Vec::new();
    for _ in 0..count {
        items.push(read_item(&mut cursor)?);
    }
    if cursor.at != inventory.len() {
        return Err(cursor.invalid("co-op inventory length"));
    }
    Ok((read, items))
}

const COOP_RECORD_VERSION: u16 = 1;

/// The co-op Mech record's version: 2 carries the fire modes (item 32), 3
/// each weapon's sets after them (item 29), written only where a weapon's
/// groups are not its one group, so a guest's lab offers and sends them. 4
/// carries the damaged parts (ADR 0336), written only where there is one.
const COOP_MECH_VERSION: u16 = 4;

fn write_slot(body: &mut Body, slot: &crate::career::LanceSlot) {
    write_mech(body, &slot.mech);
    body.option_i32(slot.person);
    body.str(&slot.person_name);
    for attribute in slot.attributes {
        body.i16(attribute);
    }
    body.bool(slot.livery.is_some());
    if let Some((scheme, number, coating)) = &slot.livery {
        body.str(scheme);
        body.u8(*number);
        body.option_str(coating.as_deref());
    }
}

fn write_blob(body: &mut Body, bytes: &[u8]) {
    body.u32(u32::try_from(bytes.len()).expect("a blob under four gigabytes"));
    body.bytes.extend_from_slice(bytes);
}

fn write_mech(body: &mut Body, mech: &Mech) {
    body.option_i32(mech.identity);
    body.str(&mech.chassis_key);
    body.str(&mech.designation);
    body.i32(mech.era_year);
    body.i32(mech.technology_base);
    body.option_i32(mech.assigned_crew);
    body.bool(mech.pending_change);
    let config = &mech.config;
    body.i32(config.tonnage);
    body.i32(config.movement);
    body.i32(config.jump);
    body.i32(config.base_cooling);
    body.u32(config.weapon_count);
    body.u32(config.ammunition_count);
    body.u8(u8::try_from(config.pieces.len()).expect("a configuration with under 256 pieces"));
    for piece in &config.pieces {
        body.i32(piece.armor);
        body.i32(piece.rear_armor);
        body.i32(piece.internal);
        for slot in piece.critical_slots {
            body.u16(slot);
        }
        body.i16(piece.critical_slot_count);
        body.u16(piece.location_metadata);
    }
    body.u16(u16::try_from(config.weapons.len()).expect("under 65536 weapons"));
    for weapon in &config.weapons {
        body.u32(weapon.equipment_code);
        body.u32(weapon.weapon_class);
        body.u32(weapon.instance);
        body.u32(weapon.mount_metadata);
    }
    body.u16(u16::try_from(config.ammunition.len()).expect("under 65536 bins"));
    for bin in &config.ammunition {
        body.u32(bin.ammunition_code);
        body.u32(bin.weapon_code);
    }
    body.str(&config.display_name);
    for word in config.trailer_unknown {
        body.i32(word);
    }
    body.u32(u32::try_from(config.trailing_bytes).unwrap_or(u32::MAX));
    body.bool(mech.repair_levels.is_some());
    if let Some(levels) = mech.repair_levels {
        for section in levels {
            for value in section {
                body.i32(value);
            }
        }
    }
}

fn write_attributes(body: &mut Body, attributes: &[i16; ATTRIBUTE_SLOTS]) {
    for slot in attributes {
        body.i16(*slot);
    }
}

fn write_person(body: &mut Body, person: &Person) {
    body.option_str(person.resource.as_deref());
    body.str(&person.name);
    body.option_i32(person.identity);
    body.option_i32(person.assigned_mech);
    write_attributes(body, &person.attributes);
    body.i32(person.salary);
    body.str(&person.text_a);
    body.str(&person.text_b);
    body.str(&person.biography);
    body.bool(person.is_player);
}

fn write_support(body: &mut Body, record: &Support) {
    body.option_str(record.resource.as_deref());
    body.str(&record.name);
    body.option_i32(record.identity);
    body.i32(record.salary);
    body.bool(record.selected);
    write_attributes(body, &record.attributes);
    body.str(&record.text);
    body.str(&record.chassis_key);
    body.bool(record.removal);
    body.str(&record.biography);
}

fn write_item(body: &mut Body, item: &Item) {
    body.u8(item.class.code());
    body.i32(item.catalog_index);
    body.i32(item.value);
    body.option_i32(item.installed);
    body.bool(item.damaged);
}

fn has_random_data(contract: &Contract) -> bool {
    contract.generated.is_some()
        || contract
            .offers
            .iter()
            .any(|o| o.generated.is_some() || o.generation_error.is_some())
}

fn write_contract(body: &mut Body, contract: &Contract) {
    body.str(&contract.definition);
    body.i32(contract.campaign_year);
    body.i32(contract.header_scalar);
    body.i32(contract.award_a);
    body.i32(contract.award_b);
    for rate in contract.objective_rates {
        body.i32(rate);
    }
    body.i32(contract.expense_period_multiplier);
    body.i32(contract.campaign_type_selector);
    body.str(&contract.scenario);
    for name in &contract.presentation_names {
        body.str(name);
    }
    for list in [&contract.success_successors, &contract.failure_successors] {
        body.u8(u8::try_from(list.len()).expect("under 256 successors"));
        for name in list {
            body.str(name);
        }
    }
    body.str(&contract.news_text);
    body.str(&contract.body_text);
    body.u32(u32::try_from(contract.offers.len()).expect("under four billion offers"));
    for offer in &contract.offers {
        body.str(&offer.definition);
        body.str(&offer.faction);
        body.bool(offer.random);
        body.bool(offer.launchable);
    }
    body.bool(contract.chosen_offer.is_some());
    body.u32(u32::try_from(contract.chosen_offer.unwrap_or(0)).unwrap_or(u32::MAX));
    body.bool(contract.board_open);
    body.bool(contract.mission_pending);
    body.bool(contract.last_mission_success);
    if has_random_data(contract) {
        random_contract::write(body, contract.generated.as_ref());
        for offer in &contract.offers {
            random_contract::write(body, offer.generated.as_ref());
            body.option_str(offer.generation_error.as_deref());
        }
    }
}

// --- Reading ------------------------------------------------------------

/// A chunk body being read, naming its chunk in every error.
struct Cursor<'a> {
    chunk: &'static str,
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn u64(&mut self, field: &'static str) -> Result<u64, SaveError> {
        Ok(u64::from_le_bytes(self.take(8, field)?.try_into().unwrap()))
    }
    fn take(&mut self, count: usize, field: &'static str) -> Result<&'a [u8], SaveError> {
        let end = self.at.checked_add(count).ok_or(SaveError::Truncated {
            chunk: self.chunk.to_owned(),
            field,
        })?;
        let slice = self.bytes.get(self.at..end).ok_or(SaveError::Truncated {
            chunk: self.chunk.to_owned(),
            field,
        })?;
        self.at = end;
        Ok(slice)
    }
    fn u8(&mut self, field: &'static str) -> Result<u8, SaveError> {
        Ok(self.take(1, field)?[0])
    }
    fn bool(&mut self, field: &'static str) -> Result<bool, SaveError> {
        match self.u8(field)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(self.invalid(field)),
        }
    }
    fn u16(&mut self, field: &'static str) -> Result<u16, SaveError> {
        let bytes = self.take(2, field)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }
    fn i16(&mut self, field: &'static str) -> Result<i16, SaveError> {
        Ok(self.u16(field)? as i16)
    }
    fn u32(&mut self, field: &'static str) -> Result<u32, SaveError> {
        let bytes = self.take(4, field)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
    fn i32(&mut self, field: &'static str) -> Result<i32, SaveError> {
        Ok(self.u32(field)? as i32)
    }
    fn f32(&mut self, field: &'static str) -> Result<f32, SaveError> {
        Ok(f32::from_bits(self.u32(field)?))
    }
    fn str(&mut self, field: &'static str) -> Result<String, SaveError> {
        let length = self.u32(field)? as usize;
        let bytes = self.take(length, field)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| self.invalid(field))
    }
    fn option_i32(&mut self, field: &'static str) -> Result<Option<i32>, SaveError> {
        let present = self.bool(field)?;
        let value = self.i32(field)?;
        Ok(present.then_some(value))
    }
    fn option_str(&mut self, field: &'static str) -> Result<Option<String>, SaveError> {
        let present = self.bool(field)?;
        let value = self.str(field)?;
        Ok(present.then_some(value))
    }
    fn code<T>(
        &mut self,
        field: &'static str,
        decode: impl Fn(u8) -> Option<T>,
    ) -> Result<T, SaveError> {
        let value = self.u8(field)?;
        decode(value).ok_or_else(|| self.invalid(field))
    }
    fn invalid(&self, field: &'static str) -> SaveError {
        SaveError::Invalid {
            chunk: self.chunk.to_owned(),
            field,
        }
    }
    /// The body's own version, which must not exceed what this reader
    /// parses.
    fn version(&mut self, known: u16) -> Result<u16, SaveError> {
        let version = self.u16("version")?;
        if version > known {
            return Err(SaveError::NewerChunk {
                chunk: self.chunk.to_owned(),
                version,
            });
        }
        Ok(version)
    }
}

fn tag_name(tag: [u8; 4]) -> String {
    tag.iter()
        .map(|&b| {
            if b.is_ascii_graphic() {
                char::from(b)
            } else {
                '?'
            }
        })
        .collect()
}

/// Parse a save. Unknown chunks are retained; every known chunk is checked
/// against the bytes it actually has.
pub fn decode(bytes: &[u8]) -> Result<SaveFile, SaveError> {
    let mut at = 0;
    let mut header = None;
    let mut ruleset = None;
    let mut career = None;
    let mut contract = None;
    let mut unknown = Vec::new();
    let mut crest = None;
    let mut liveries: Option<std::collections::BTreeMap<_, _>> = None;
    let mut coop: Option<crate::coop::CoopRoster> = None;
    let mut calendar = None;
    let mut fire_modes: Option<std::collections::BTreeMap<i32, _>> = None;
    let mut mech_names: Option<std::collections::BTreeMap<i32, String>> = None;
    // Each pending wreck's `SALV` fingerprint, and the `SNAM` records naming
    // wrecks by place and fingerprint.
    let mut salvage_prints = Vec::new();
    let mut wreck_names: Option<Vec<(usize, u64, String)>> = None;
    let mut pending_salvage = Vec::new();
    let mut deployment = None;
    let mut history = None;
    let mut owned_mechs = Vec::new();
    let mut offered = Offered::default();
    let mut owned_crew = Vec::new();
    let mut owned_support = Vec::new();
    let mut owned_items = Vec::new();

    while at < bytes.len() {
        let Some(frame) = bytes.get(at..at + 8) else {
            return Err(if header.is_none() {
                SaveError::NotASave
            } else {
                SaveError::Truncated {
                    chunk: "(chunk header)".to_owned(),
                    field: "tag and length",
                }
            });
        };
        let tag = [frame[0], frame[1], frame[2], frame[3]];
        let declared = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
        at += 8;
        let remaining = bytes.len() - at;
        if header.is_none() && tag != TAG_HEAD {
            return Err(SaveError::NotASave);
        }
        let Some(body) = bytes.get(at..at + declared as usize) else {
            return Err(SaveError::BadLength {
                chunk: tag_name(tag),
                declared,
                remaining,
            });
        };
        at += declared as usize;

        match tag {
            TAG_HEAD => {
                let mut cursor = Cursor {
                    chunk: "HEAD",
                    bytes: body,
                    at: 0,
                };
                cursor.version(HEAD_VERSION)?;
                // One of each of these, as of `DPLY` and `CRST`: a second
                // would quietly win, and a second `HEAD` declaring format 1
                // would switch off what format 2 makes mandatory.
                if header.is_some() {
                    return Err(cursor.invalid("duplicate chunk"));
                }
                let format_version = cursor.u32("format version")?;
                if format_version > FORMAT_VERSION {
                    return Err(SaveError::NewerFormat {
                        version: format_version,
                    });
                }
                let engine_version = cursor.str("engine version")?;
                header = Some(Header {
                    format_version,
                    engine_version,
                });
            }
            TAG_RULESET => {
                let mut cursor = Cursor {
                    chunk: "RULE",
                    bytes: body,
                    at: 0,
                };
                let version = cursor.version(READABLE_RULESET_VERSION)?;
                if ruleset.is_some() {
                    return Err(cursor.invalid("duplicate chunk"));
                }
                ruleset = Some(corrected_classic(
                    read_ruleset(&mut cursor, version)?,
                    version,
                ));
            }
            TAG_CAREER => {
                let mut cursor = Cursor {
                    chunk: "CARE",
                    bytes: body,
                    at: 0,
                };
                cursor.version(CAREER_VERSION)?;
                if career.is_some() {
                    return Err(cursor.invalid("duplicate chunk"));
                }
                career = Some(read_career(&mut cursor)?);
            }
            TAG_MECH => {
                let mut cursor = Cursor {
                    chunk: "MECH",
                    bytes: body,
                    at: 0,
                };
                let version = cursor.version(MECH_VERSION)?;
                let half = cursor.u8("half")?;
                let mut mech = read_mech(&mut cursor)?;
                if version >= 2 && cursor.bool("repair target present")? {
                    let mut levels = [[0; 3]; 8];
                    for section in &mut levels {
                        for value in section {
                            *value = cursor.i32("repair target")?;
                        }
                    }
                    mech.repair_levels = Some(levels);
                }
                if version == 3 || (version >= 4 && cursor.bool("repair reference present")?) {
                    let reference = read_mech(&mut cursor)?;
                    if cursor.bool("nested repair levels")? || reference.identity != mech.identity {
                        return Err(cursor.invalid("repair reference"));
                    }
                    mech.repair_config = Some(reference.config);
                }
                if version >= 4 {
                    mech.lab_committed = cursor.bool("lab committed")?;
                }
                if version >= 5 {
                    mech.damaged_parts = read_damaged_parts(&mut cursor)?;
                }
                match half {
                    HALF_OWNED => owned_mechs.push(mech),
                    HALF_OFFERED => offered.mechs.push(mech),
                    _ => return Err(cursor.invalid("half")),
                }
            }
            TAG_CREW => {
                let mut cursor = Cursor {
                    chunk: "CREW",
                    bytes: body,
                    at: 0,
                };
                cursor.version(CREW_VERSION)?;
                let half = cursor.u8("half")?;
                let person = read_person(&mut cursor)?;
                match half {
                    HALF_OWNED => owned_crew.push(person),
                    HALF_OFFERED => offered.crew.push(person),
                    _ => return Err(cursor.invalid("half")),
                }
            }
            TAG_SUPPORT => {
                let mut cursor = Cursor {
                    chunk: "SUPP",
                    bytes: body,
                    at: 0,
                };
                cursor.version(SUPPORT_VERSION)?;
                let half = cursor.u8("half")?;
                let record = read_support(&mut cursor)?;
                match half {
                    HALF_OWNED => owned_support.push(record),
                    HALF_OFFERED => offered.support.push(record),
                    _ => return Err(cursor.invalid("half")),
                }
            }
            TAG_ITEM => {
                let mut cursor = Cursor {
                    chunk: "ITEM",
                    bytes: body,
                    at: 0,
                };
                cursor.version(ITEM_VERSION)?;
                let half = cursor.u8("half")?;
                let item = read_item(&mut cursor)?;
                match half {
                    HALF_OWNED => owned_items.push(item),
                    HALF_OFFERED => offered.items.push(item),
                    _ => return Err(cursor.invalid("half")),
                }
            }
            TAG_HISTORY => {
                if history.is_some() {
                    return Err(SaveError::Invalid {
                        chunk: "HIST".into(),
                        field: "duplicate history",
                    });
                }
                history = Some(records::read(body)?);
            }
            TAG_DEPLOYMENT => {
                let mut cursor = Cursor {
                    chunk: "DPLY",
                    bytes: body,
                    at: 0,
                };
                cursor.version(1)?;
                if deployment.is_some() {
                    return Err(cursor.invalid("duplicate deployment"));
                }
                let serial = cursor.u32("deployment serial")?;
                let root = cursor.option_str("deployment root")?;
                let result = match cursor.u8("settled result")? {
                    0 => None,
                    1 => Some(false),
                    2 => Some(true),
                    _ => return Err(cursor.invalid("settled result")),
                };
                let count = cursor.u32("launched count")?;
                if count > 12 {
                    return Err(cursor.invalid("launched count"));
                }
                let mut launched = Vec::new();
                for _ in 0..count {
                    launched.push(cursor.i32("launched identity")?);
                }
                if cursor.at != body.len()
                    || root.as_ref().is_some_and(|r| r.is_empty())
                    || (root.is_none() && (result.is_some() || !launched.is_empty()))
                    || (root.is_some() && serial == 0)
                {
                    return Err(cursor.invalid("deployment state"));
                }
                deployment = Some(crate::deployment::Deployment {
                    serial,
                    root,
                    result,
                    launched,
                });
            }
            TAG_SALVAGE => {
                let mut cursor = Cursor {
                    chunk: "SALV",
                    bytes: body,
                    at: 0,
                };
                cursor.version(1)?;
                if pending_salvage.len() >= 256 {
                    return Err(cursor.invalid("candidate count"));
                }
                let chassis = cursor.str("chassis")?;
                let label = cursor.str("label")?;
                let gift = cursor.bool("gift")?;
                let mut sections = [[0; 3]; 8];
                for section in &mut sections {
                    for value in section {
                        *value = cursor.i32("section")?;
                    }
                }
                let mut rolls = [0; 96];
                for value in &mut rolls {
                    *value = cursor.u16("roll")?;
                }
                if cursor.at != body.len() {
                    return Err(cursor.invalid("trailing bytes"));
                }
                salvage_prints.push(fingerprint(body));
                pending_salvage.push(crate::salvage::Recovery {
                    chassis,
                    label,
                    sections,
                    rolls,
                    gift,
                    company: None,
                    name: None,
                });
            }
            TAG_LIVERY => {
                let mut cursor = Cursor {
                    chunk: "LVRY",
                    bytes: body,
                    at: 0,
                };
                let version = cursor.version(2)?;
                if liveries.is_some() {
                    return Err(cursor.invalid("duplicate livery chunk"));
                }
                let count = cursor.u16("livery count")?;
                let mut read = std::collections::BTreeMap::new();
                for _ in 0..count {
                    let identity = cursor.i32("livery identity")?;
                    let number = match cursor.u8("livery number")? {
                        u8::MAX => None,
                        n => Some(n),
                    };
                    let length = usize::from(cursor.u8("livery scheme length")?);
                    let name = cursor.take(length, "livery scheme")?;
                    let scheme = if length == 0 {
                        None
                    } else {
                        Some(
                            std::str::from_utf8(name)
                                .map_err(|_| cursor.invalid("livery scheme"))?
                                .to_owned(),
                        )
                    };
                    let visor = if version >= 2 {
                        let length = usize::from(cursor.u8("livery visor length")?);
                        let name = cursor.take(length, "livery visor")?;
                        (length > 0)
                            .then(|| std::str::from_utf8(name).map(str::to_owned))
                            .transpose()
                            .map_err(|_| cursor.invalid("livery visor"))?
                    } else {
                        None
                    };
                    let livery = crate::livery::Livery {
                        scheme,
                        number,
                        visor,
                    };
                    if livery.is_default()
                        || !livery.valid()
                        || read.insert(identity, livery).is_some()
                    {
                        return Err(cursor.invalid("livery record"));
                    }
                }
                if cursor.at != body.len() {
                    return Err(cursor.invalid("livery chunk length"));
                }
                liveries = Some(read);
            }
            TAG_COOP => {
                let mut cursor = Cursor {
                    chunk: "COOP",
                    bytes: body,
                    at: 0,
                };
                cursor.version(1)?;
                if coop.is_some() {
                    return Err(cursor.invalid("duplicate co-op chunk"));
                }
                let count = cursor.u16("co-op count")?;
                let mut read = crate::coop::CoopRoster::default();
                for _ in 0..count {
                    let mut key = [0u8; 32];
                    key.copy_from_slice(cursor.take(32, "co-op key")?);
                    let crew = cursor.i32("co-op crew")?;
                    let kind = cursor.u8("co-op allowance kind")?;
                    let limit = cursor.i32("co-op allowance")?;
                    let allowance = match kind {
                        0 if limit >= 0 => crate::coop::Allowance::Limit(limit),
                        1 => crate::coop::Allowance::Unlimited,
                        _ => return Err(cursor.invalid("co-op allowance")),
                    };
                    let joiner = crate::coop::Joiner {
                        key,
                        crew,
                        allowance,
                        spent: cursor.i32("co-op spent")?,
                        missions: cursor.u32("co-op missions")?,
                        kills: cursor.u32("co-op kills")?,
                    };
                    if read.by_key(&key).is_some() || read.by_crew(crew).is_some() {
                        return Err(cursor.invalid("co-op record"));
                    }
                    read.joiners.push(joiner);
                }
                if cursor.at != body.len() {
                    return Err(cursor.invalid("co-op chunk length"));
                }
                coop = Some(read);
            }
            TAG_CALENDAR => {
                let mut cursor = Cursor {
                    chunk: "CLND",
                    bytes: body,
                    at: 0,
                };
                cursor.version(1)?;
                if calendar.is_some() {
                    return Err(cursor.invalid("duplicate calendar chunk"));
                }
                let date = crate::calendar::Date {
                    year: cursor.i32("calendar year")?,
                    month: cursor.u8("calendar month")?,
                    day: cursor.u8("calendar day")?,
                };
                let precision = match cursor.u8("calendar precision")? {
                    0 => crate::calendar::Precision::Day,
                    1 => crate::calendar::Precision::Month,
                    2 => crate::calendar::Precision::Year,
                    _ => return Err(cursor.invalid("calendar precision")),
                };
                let anchor_day = cursor.u8("calendar anchor day")?;
                let present = cursor.bool("calendar deployment present")?;
                let serial = cursor.u32("calendar deployment serial")?;
                let kind = cursor.u8("calendar deployment kind")?;
                let mut dates = [crate::calendar::Date {
                    year: 0,
                    month: 0,
                    day: 0,
                }; 2];
                for date in &mut dates {
                    date.year = cursor.i32("calendar deployment date")?;
                    date.month = cursor.u8("calendar deployment date")?;
                    date.day = cursor.u8("calendar deployment date")?;
                }
                let on_station = cursor.bool("calendar start reached")?;
                let charged = cursor.bool("calendar deployment charged")?;
                if cursor.at != body.len() {
                    return Err(cursor.invalid("calendar chunk length"));
                }
                let job = match kind {
                    0 => crate::calendar::Job::Undated,
                    1 => crate::calendar::Job::Generated,
                    2 => crate::calendar::Job::Authored(crate::calendar::Window {
                        begin: dates[0],
                        end: dates[1],
                    }),
                    _ => return Err(cursor.invalid("calendar deployment kind")),
                };
                // An absent deployment is all zeros, so one state is one
                // byte sequence.
                let blank = serial == 0 && kind == 0 && !on_station && !charged;
                if (!present && !blank)
                    || (present && serial == 0)
                    || (kind != 2 && dates.iter().any(|d| (d.year, d.month, d.day) != (0, 0, 0)))
                {
                    return Err(cursor.invalid("calendar deployment"));
                }
                let signed = present.then_some(crate::calendar::Signed {
                    serial,
                    job,
                    on_station,
                    charged,
                });
                calendar = Some(
                    crate::calendar::Calendar::from_fields(date, precision, anchor_day, signed)
                        .ok_or_else(|| cursor.invalid("calendar date"))?,
                );
            }
            TAG_FIRE_MODES => {
                let mut cursor = Cursor {
                    chunk: "WGRP",
                    bytes: body,
                    at: 0,
                };
                let version = cursor.version(FIRE_MODES_VERSION)?;
                if fire_modes.is_some() {
                    return Err(cursor.invalid("duplicate fire mode chunk"));
                }
                let count = cursor.u16("fire mode count")?;
                let mut read = std::collections::BTreeMap::new();
                for _ in 0..count {
                    let identity = cursor.i32("fire mode identity")?;
                    let modes = fire_modes_of(cursor.u8("fire modes")?)
                        .ok_or_else(|| cursor.invalid("fire modes"))?;
                    // Version 2 (item 29): the Mech's weapon sets.
                    let sets = if version >= 2 {
                        read_weapon_sets(&mut cursor)?
                    } else {
                        std::collections::BTreeMap::new()
                    };
                    // A Mech with no group in group fire and no set has no
                    // record, so one state is one byte sequence.
                    if !modes.contains(&true) && sets.is_empty() {
                        return Err(cursor.invalid("fire modes"));
                    }
                    if read.insert(identity, (modes, sets)).is_some() {
                        return Err(cursor.invalid("fire mode identity"));
                    }
                }
                if count == 0 || cursor.at != body.len() {
                    return Err(cursor.invalid("fire mode chunk length"));
                }
                fire_modes = Some(read);
            }
            TAG_MECH_NAMES => {
                let mut cursor = Cursor {
                    chunk: "MNAM",
                    bytes: body,
                    at: 0,
                };
                cursor.version(MECH_NAMES_VERSION)?;
                if mech_names.is_some() {
                    return Err(cursor.invalid("duplicate Mech name chunk"));
                }
                let count = cursor.u16("Mech name count")?;
                let mut read = std::collections::BTreeMap::new();
                for _ in 0..count {
                    let identity = cursor.i32("Mech name identity")?;
                    let name = cursor.str("Mech name")?;
                    // One name one byte sequence: what a rename stores.
                    if !crate::career::stored_mech_name(&name) {
                        return Err(cursor.invalid("Mech name"));
                    }
                    if read.insert(identity, name).is_some() {
                        return Err(cursor.invalid("Mech name identity"));
                    }
                }
                if count == 0 || cursor.at != body.len() {
                    return Err(cursor.invalid("Mech name chunk length"));
                }
                mech_names = Some(read);
            }
            TAG_SALVAGE_NAMES => {
                let mut cursor = Cursor {
                    chunk: "SNAM",
                    bytes: body,
                    at: 0,
                };
                cursor.version(SALVAGE_NAMES_VERSION)?;
                if wreck_names.is_some() {
                    return Err(cursor.invalid("duplicate wreck name chunk"));
                }
                let count = cursor.u16("wreck name count")?;
                let mut read: Vec<(usize, u64, String)> = Vec::new();
                for _ in 0..count {
                    let index = usize::from(cursor.u16("wreck name place")?);
                    let print = cursor.u64("wreck name fingerprint")?;
                    let name = cursor.str("wreck name")?;
                    if !crate::career::stored_mech_name(&name) {
                        return Err(cursor.invalid("wreck name"));
                    }
                    // In the pile's order, one record a wreck.
                    if read.last().is_some_and(|(last, _, _)| *last >= index) {
                        return Err(cursor.invalid("wreck name place"));
                    }
                    read.push((index, print, name));
                }
                if count == 0 || cursor.at != body.len() {
                    return Err(cursor.invalid("wreck name chunk length"));
                }
                wreck_names = Some(read);
            }
            TAG_CREST => {
                let mut cursor = Cursor {
                    chunk: "CRST",
                    bytes: body,
                    at: 0,
                };
                cursor.version(1)?;
                if crest.is_some() || body.len() != 2 + crate::crest::RGBA_LEN {
                    return Err(cursor.invalid("crest length or duplicate"));
                }
                crest = Some(crate::crest::CompanyCrest {
                    rgba: cursor.take(crate::crest::RGBA_LEN, "RGBA pixels")?.to_vec(),
                });
            }
            TAG_CONTRACT => {
                let mut cursor = Cursor {
                    chunk: "CONT",
                    bytes: body,
                    at: 0,
                };
                if contract.is_some() {
                    return Err(cursor.invalid("duplicate chunk"));
                }
                let version = cursor.version(CONTRACT_VERSION)?;
                let mut value = read_contract(&mut cursor)?;
                if version >= 2 {
                    value.generated = random_contract::read(&mut cursor)?;
                    for offer in &mut value.offers {
                        offer.generated = random_contract::read(&mut cursor)?;
                        offer.generation_error = cursor.option_str("generation error")?;
                        if offer.random && offer.launchable != offer.generated.is_some() {
                            return Err(cursor.invalid("random offer readiness"));
                        }
                        if let Some(g) = &offer.generated
                            && (!offer.random
                                || !g.resources.contains_key(&crate::progression::random_scene(
                                    &offer.definition,
                                )))
                        {
                            return Err(cursor.invalid("random offer scene"));
                        }
                    }
                    if let Some(g) = &value.generated
                        && !g.resources.contains_key(&value.scenario)
                    {
                        return Err(cursor.invalid("generated contract scene"));
                    }
                    if cursor.at != cursor.bytes.len() {
                        return Err(cursor.invalid("trailing contract data"));
                    }
                }
                contract = Some(value);
            }
            _ => unknown.push(Chunk {
                tag,
                body: body.to_vec(),
            }),
        }
    }

    let mut header = header.ok_or(SaveError::NotASave)?;
    if career.is_none() {
        return Err(SaveError::MissingChunk("CARE"));
    }
    if header.format_version >= 2 && deployment.is_none() {
        return Err(SaveError::MissingChunk("DPLY"));
    }
    if header.format_version >= 3 && history.is_none() {
        return Err(SaveError::MissingChunk("HIST"));
    }
    header.format_version = FORMAT_VERSION;
    let mut career = career.ok_or(SaveError::MissingChunk("CARE"))?;
    let history_missing = history.is_none();
    career.records = history.unwrap_or_default();
    career.hangar = owned_mechs;
    // Each owned Mech's fire modes. A record for a Mech no longer owned is
    // let go and not refused: a build that predates the chunk keeps it
    // verbatim through a sale it knows nothing of.
    if let Some(modes) = fire_modes {
        for mech in &mut career.hangar {
            if let Some((set, sets)) = mech.identity.and_then(|identity| modes.get(&identity)) {
                mech.group_fire = *set;
                mech.weapon_sets.clone_from(sets);
            }
        }
    }
    career.crew = owned_crew;
    career.support = owned_support;
    career.inventory = owned_items;
    if history_missing {
        if let Some(contract) = &contract {
            let player = career.player().map_or_else(String::new, |p| p.name.clone());
            crate::records::push_dispatch(&mut career.records.dispatches, contract, &player);
        }
    }
    career.crest = crest;
    career.liveries = liveries.unwrap_or_default();
    // Each owned Mech's given name. A record for a Mech no longer owned is
    // let go and not refused, as `WGRP`'s: a build that predates the chunk
    // keeps it verbatim through a sale it knows nothing of.
    career.mech_names = mech_names
        .unwrap_or_default()
        .into_iter()
        .filter(|(identity, _)| career.hangar.iter().any(|m| m.identity == Some(*identity)))
        .collect();
    career.coop = coop.unwrap_or_default();
    career.calendar = calendar;
    // Each player is one of the career's crew records, never the commander's.
    if career.coop.joiners.iter().any(|j| {
        !career
            .crew
            .iter()
            .any(|p| !p.is_player && p.identity == Some(j.crew))
    }) {
        return Err(SaveError::Invalid {
            chunk: "COOP".into(),
            field: "co-op player's crew record",
        });
    }
    // Each named wreck's name, where the pile still holds the wreck it was
    // written for. A record whose place holds another wreck, or none, is let
    // go and not refused: a build that predates the chunk keeps it verbatim
    // past the recovery it belonged to.
    for (index, print, name) in wreck_names.unwrap_or_default() {
        if salvage_prints.get(index) == Some(&print) {
            pending_salvage[index].name = Some(name);
        }
    }
    career.pending_salvage = pending_salvage;
    // **The counter is above every identity in use**, whatever the file says:
    // the allocator only ever hands out the counter, so one that had fallen
    // behind would issue an identity a loaded record already holds.
    let in_use = (career.hangar.iter().map(|mech| mech.identity))
        .chain(career.crew.iter().map(|person| person.identity))
        .chain(career.support.iter().map(|support| support.identity))
        .flatten()
        .max();
    if let Some(highest) = in_use {
        career.identifier_counter = career.identifier_counter.max(highest.saturating_add(1));
    }
    career.deployment = deployment.unwrap_or_else(|| {
        crate::deployment::Deployment::migrate(
            contract.as_ref(),
            !career.pending_salvage.is_empty(),
        )
    });
    if career.deployment.is_deployed() && contract.is_none() {
        return Err(SaveError::Invalid {
            chunk: "DPLY".into(),
            field: "deployment without contract",
        });
    }
    let has_offered = !(offered.mechs.is_empty()
        && offered.crew.is_empty()
        && offered.support.is_empty()
        && offered.items.is_empty());
    match contract.as_mut() {
        Some(contract) => contract.offered = offered,
        None if has_offered => {
            return Err(SaveError::Invalid {
                chunk: "CONT".to_owned(),
                field: "offered records with no contract",
            });
        }
        None => {}
    }
    Ok(SaveFile {
        header,
        ruleset: ruleset.unwrap_or_default(),
        career,
        contract,
        unknown,
    })
}

/// A career's ruleset: as stored, with the corrections a later version made
/// to its preset's column ([`take_corrections`]).
fn read_ruleset(cursor: &mut Cursor<'_>, version: u16) -> Result<Ruleset, SaveError> {
    let ruleset = read_ruleset_as_stored(cursor, version)?;
    Ok(take_corrections(ruleset, version))
}

/// **A correction moves a column, and a career on that column moves with
/// it**, so no older save changes preset on loading. `RULE` version 21 put
/// the lock's sight line into Classic's column (the owner's Q14): a Classic
/// career saved at 18, 19 or 20, which stored the original's lock as its
/// column, takes it. One that set the line itself keeps what it set.
///
/// `RULE` version 29 put the relief at strength 20 into Enhanced's column
/// (the owner's T1): a career saved before it whose relief is what both
/// columns had then, off at strength 1, and whose rules are not Classic's,
/// takes it. One that set the relief itself keeps what it set; a Classic
/// career keeps the flat floor, which is still its column.
///
/// `RULE` version 36 (a placeholder) put the soft sound pan into Classic's
/// column (the owner's Q19 of stage 6, a correction): a Classic career saved
/// before it, which stored the hard pan as its column, takes it. One whose
/// other rules are not Classic's keeps the pan it stored.
///
/// `RULE` version 39 (a placeholder, D6) put the original's difficulty,
/// MEDIUM, into both columns and Enhanced's durability to 1.0 (the owner:
/// "old Enhanced careers' 2.0 becoming 1.0"): an Enhanced career saved
/// before it, which stored 2.0 as its column, takes 1.0 with MEDIUM, so its
/// armour never stacks to x6. One whose other rules are not Enhanced's, a
/// Custom career, kept the factor it stored, until version 40.
///
/// `RULE` version 40 (a placeholder, D7; the owner's Q2 of stage 7, "Yes,
/// the same as enhanced.") widens that: **every career saved before it that
/// stored 2.0 takes 1.0**, whatever its other rules: an Enhanced one, a
/// Custom one (Enhanced's rules with any one moved, or no column at all),
/// one saved at 39 that chose 2.0 on the Gameplay page, and one otherwise
/// Classic, which is then Classic. Any other factor (1.5, 3.0) is kept, and
/// a career saved at 40 or later keeps whatever it stores. It runs first, so
/// the corrections below see the moved factor, as the columns a predated
/// setting takes already have ([`durability_as_corrected`]).
///
/// `RULE` version 51 (B13) put the remade Mechs into Enhanced's
/// presentation column and appended nothing; the owner's Q22 of stage 9
/// ("yes", B14) moves the careers on that column with it: **a career saved
/// before 51 whose presentation is Enhanced's column but for the archive's
/// Mechs**, which were Enhanced's column when it was saved, takes the
/// remade and reads as Enhanced again ([`remade_as_enhanced`]). The
/// presentation answers for itself, as the page's two presets do, so its
/// rules do not enter. A presentation with any other setting moved (Custom
/// when saved), a Classic one, and anything saved at 51 or later, where the
/// archive's could only have been chosen, keep what they stored.
///
/// `RULE` version 66 (a placeholder, R15) put R12's jump rule by the cheap
/// test into both columns (62's byte's value 2; the owner's Q7 of stage 11,
/// "A cheaper version is preferable."): **a career saved before it that
/// stored the forecast**, which was both columns' from 62, takes the probe.
/// One that stored the push anywhere keeps it.
///
/// `RULE` version 73 (a placeholder, R18b) put the fighters' climb out along
/// their ring into both columns (63's byte's value 4; the owner's Q15 of
/// stage 12): **a career saved before it that stored the clear ring**, both
/// columns' from 70, takes the climb out, and so does one saved before 70
/// that stored the aerodynes (taking 70's correction first).
///
/// `RULE` version 75 (a placeholder, R15u) put bet2's tank's armed drive
/// into both columns (66's drive byte's value 3): **a career saved before
/// it that stored the fighting drive**, both columns' from 66, takes the
/// armed one. One that stored held or ordered keeps it.
///
/// `RULE` version 79 (the owner's tuning) parted the columns' tank: **a
/// career saved before it that stored the armed drive at four times**, both
/// columns' from 75 (and from 66 with the fighting drive), takes Classic's
/// when the career is Classic's column and Enhanced's otherwise.
///
/// `RULE` version 80 put every pair at its origins into both columns (30's
/// byte's value 2; the owner, "Classic too"): **a career saved before it
/// that stored the narrow form**, both columns' from 30, takes the full one.
/// One that stored the positions keeps them.
///
/// `RULE` version 96 moved Enhanced's weapon pace to the balance pass (81's
/// byte's value 2, ADR 0176): **a career saved before it that stored the
/// retiming**, Enhanced's column from 81 and never Classic's, takes the
/// balance pass. One that stored the records as recovered keeps them.
///
/// `RULE` version 103 moved Enhanced's weapon pace to the range pass (81's
/// byte's value 3, ADR 0205): **a career saved before it that stored the
/// balance pass**, Enhanced's column from 96 and never Classic's, takes the
/// range pass, and so does one saved before 96 that stored the retiming
/// (taking 96's correction first). One that stored the records as
/// recovered keeps them.
///
/// `RULE` version 76 (a placeholder, R18d) put the fighters' start clear of
/// the scenery into both columns (60's byte's value 2; the owner on R18c's
/// moves): **a career saved before it that stored R12's rule**, both
/// columns' from 60, takes the fighters' start. One that stored R11's
/// buildings alone keeps it.
///
/// `RULE` versions 127 and 128 moved Classic's column to the 8-bit build's
/// led tilt and to the landing (118's and 121's bytes; the owner on
/// checklist 4): **a Classic career saved before either, which stored the
/// 16-bit build's tilt or both builds' end as its column, takes the new
/// column** and reads as Classic still, as the sight line (21) and the pan
/// (36) moved theirs. A career whose rules are not Classic's but for those
/// two (Custom, or Enhanced) keeps what it stored.
///
/// `RULE` version 130 moved both columns' backoff to the walk cycle's
/// reverse (124's byte's value 2, ADR 0256): **a career saved before it that
/// stored the reverse at once**, both columns' from 124, takes the cycle's.
/// One that stored the forward drive keeps it.
///
/// `RULE` version 133 moved Classic's group keys from the sweep to the sweep
/// with one cursor (129's byte's value 2, ADR 0260): **a Classic career saved
/// at 129 to 132 that stored the sweep** takes one cursor and reads as
/// Classic, as the tilt and the landing moved theirs.
///
/// `RULE` version 134 moved Classic's group keys to the cursor with a group's
/// fire button following the toggle (129's byte's value 3, ADR 0266): **a
/// Classic career saved at 129 to 133 that stored the sweep or the cursor**
/// takes the toggle and reads as Classic.
///
/// `RULE` version 135 moved Enhanced's group keys to the walk with a fire
/// mode a weapon group (129's byte's value 4, ADR 0267): **an Enhanced career
/// saved at 129 to 134 that stored the walk** takes the mode a group and
/// reads as Enhanced. A career saved before 129 has no byte and takes its
/// column already.
///
/// `RULE` version 137 moved Enhanced's group keys to 135's modes with every
/// held group key firing its own group (129's byte's value 5, ADR 0272):
/// **an Enhanced career saved at 135 or 136 that stored 135's modes** takes
/// the keys together and reads as Enhanced.
///
/// `RULE` version 144 closed gra5's protect in both columns (52's byte's
/// value 2, ADR 0293): **a Classic or Enhanced career saved at 52 to 143
/// that stored the repairs alone** (1, both columns' then) takes the
/// protect closed and reads as its preset. It is taken as closed while
/// every move above judges the career's preset, so a career that another
/// move also brings to its column (the tilt, the landing, the group keys)
/// takes both; a career that reads Custom after them all keeps the repairs
/// alone.
fn take_corrections(mut ruleset: Ruleset, version: u16) -> Ruleset {
    let repairs_as_stored = ruleset.rules.objective_repairs;
    ruleset.rules.objective_repairs =
        closed_protect_of(Some(repairs_as_stored), version).unwrap_or(repairs_as_stored);
    let closed_protect = ruleset.rules.objective_repairs != repairs_as_stored;
    ruleset.rules.ai_backoff =
        backoff_of(Some(ruleset.rules.ai_backoff), version).unwrap_or(ruleset.rules.ai_backoff);
    if version < 66 && ruleset.rules.jump_landing == JumpLanding::Open {
        ruleset.rules.jump_landing = JumpLanding::Probed;
    }
    if version < 75 && ruleset.rules.tank_drive == TankDrive::Fighting {
        ruleset.rules.tank_drive = TankDrive::Armed;
    }
    if version < 80 && ruleset.rules.pair_frame == PairFrame::Vehicles {
        ruleset.rules.pair_frame = PairFrame::Origins;
    }
    if version < 96 && ruleset.rules.weapon_pace == WeaponPace::Retimed {
        ruleset.rules.weapon_pace = WeaponPace::Rebalanced;
    }
    if version < 103 && ruleset.rules.weapon_pace == WeaponPace::Rebalanced {
        ruleset.rules.weapon_pace = WeaponPace::Ranged;
    }
    // Classic's tank for now, so the checks below that read the whole of
    // Classic's column still see a Classic career; Enhanced's at the end
    // unless the career is Classic.
    let tank_of_both_columns = version < 79
        && both_columns_tank_before_79(ruleset.rules.tank_drive, ruleset.rules.tank_armour);
    if tank_of_both_columns {
        ruleset.rules.tank_drive = Rules::CLASSIC.tank_drive;
        ruleset.rules.tank_armour = Rules::CLASSIC.tank_armour;
    }
    if version < 70 && ruleset.rules.craft_patrol == CraftPatrol::Aerodynes {
        ruleset.rules.craft_patrol = CraftPatrol::Clear;
    }
    if version < 73 && ruleset.rules.craft_patrol == CraftPatrol::Clear {
        ruleset.rules.craft_patrol = CraftPatrol::ClimbOut;
    }
    if version < 76 && ruleset.rules.spawn_clear == SpawnClear::Geometry {
        ruleset.rules.spawn_clear = SpawnClear::Fighters;
    }
    ruleset.presentation = remade_as_enhanced(ruleset.presentation, version);
    ruleset.rules.durability_scale =
        durability_as_corrected(ruleset.rules.durability_scale, version);
    let pan_as_column = Rules {
        sound_pan: classic_pan_of(ruleset.rules.sound_pan, version),
        ..ruleset.rules
    };
    let first_classic = Rules {
        missile_sight: MissileSight::Ignored,
        ..Rules::CLASSIC
    };
    if pan_as_column == Rules::CLASSIC || pan_as_column == first_classic {
        ruleset.rules.sound_pan = Rules::CLASSIC.sound_pan;
    }
    if (18..21).contains(&version) && ruleset.rules == first_classic {
        ruleset.rules.missile_sight = Rules::CLASSIC.missile_sight;
    }
    let as_both_columns_had_it = ruleset.rules.ground_relief == GroundRelief::Flat
        && ruleset.rules.ground_relief_strength == Rules::CLASSIC.ground_relief_strength;
    let classic = Rules {
        relief_ai: Rules::CLASSIC.relief_ai,
        ..ruleset.rules
    } == Rules::CLASSIC;
    if version < 29 && as_both_columns_had_it && !classic {
        ruleset.rules.ground_relief = Rules::ENHANCED.ground_relief;
        ruleset.rules.ground_relief_strength = Rules::ENHANCED.ground_relief_strength;
    }
    if tank_of_both_columns && ruleset.rules != Rules::CLASSIC {
        ruleset.rules.tank_drive = Rules::ENHANCED.tank_drive;
        ruleset.rules.tank_armour = Rules::ENHANCED.tank_armour;
    }
    let as_classic_now = Rules {
        // Upgrade only a career matching the old Classic column. The
        // recording decoder bypasses these corrections, including at 139.
        machine_gun_rounds: if version == 139
            && ruleset.rules.machine_gun_rounds == MachineGunRounds::Cycle
        {
            Rules::CLASSIC.machine_gun_rounds
        } else {
            ruleset.rules.machine_gun_rounds
        },
        ai_lead: classic_tilt_of(Some(ruleset.rules.ai_lead), version)
            .unwrap_or(ruleset.rules.ai_lead),
        landing: classic_landing_of(Some(ruleset.rules.landing), version)
            .unwrap_or(ruleset.rules.landing),
        group_keys: classic_group_keys_of(Some(ruleset.rules.group_keys), version)
            .unwrap_or(ruleset.rules.group_keys),
        // A career saved before 143 stored no hover strafe, and one that the
        // corrections above make Classic takes Classic's.
        hover_strafe: if version < 143 {
            Rules::CLASSIC.hover_strafe
        } else {
            ruleset.rules.hover_strafe
        },
        // Nor, before 145, the craft spacing.
        craft_spacing: if version < 145 {
            Rules::CLASSIC.craft_spacing
        } else {
            ruleset.rules.craft_spacing
        },
        // And from before 147 no MASC, whose columns part too; at 147 Classic's
        // column stored none, where it is the original's now.
        masc: if version < 147
            || (version < MASC_COLUMNS_VERSION && ruleset.rules.masc == Masc::Absent)
        {
            Rules::CLASSIC.masc
        } else {
            ruleset.rules.masc
        },
        // Nor, from before 149, a hired fighter; at 149 Classic's column
        // stored none, where he flies now.
        hired_fighter: if version < 149
            || (version < CLASSIC_HIRED_FIGHTER_VERSION
                && ruleset.rules.hired_fighter == HiredFighter::Absent)
        {
            Rules::CLASSIC.hired_fighter
        } else {
            ruleset.rules.hired_fighter
        },
        // Nor, from before 150, what he does with no order.
        hired_conduct: if version < 150 {
            Rules::CLASSIC.hired_conduct
        } else {
            ruleset.rules.hired_conduct
        },
        // Nor the fighter he flies.
        hired_model: if version < 150 {
            Rules::CLASSIC.hired_model
        } else {
            ruleset.rules.hired_model
        },
        // Nor, from before 152, the grant of a lost arrival.
        craft_arrivals: if version < 152 {
            Rules::CLASSIC.craft_arrivals
        } else {
            ruleset.rules.craft_arrivals
        },
        // Nor, from before 153, the crash of a fighter without its engines.
        engine_loss: if version < 153 {
            Rules::CLASSIC.engine_loss
        } else {
            ruleset.rules.engine_loss
        },
        // Nor, from before 157, the way out of an actor that gets nowhere.
        way_out: if version < 157 {
            Rules::CLASSIC.way_out
        } else {
            ruleset.rules.way_out
        },
        // Nor, from before 158, its rule.
        wake_together: if version < 158 {
            Rules::CLASSIC.wake_together
        } else {
            ruleset.rules.wake_together
        },
        // Nor, from before 159, its rule.
        quick_start: if version < 159 {
            Rules::CLASSIC.quick_start
        } else {
            ruleset.rules.quick_start
        },
        // Nor, from before 160, its rule.
        range_falloff: if version < 160 {
            Rules::CLASSIC.range_falloff
        } else {
            ruleset.rules.range_falloff
        },
        // Nor, from before 161, its rule.
        long_fire: if version < 161 {
            Rules::CLASSIC.long_fire
        } else {
            ruleset.rules.long_fire
        },
        ..ruleset.rules
    };
    if as_classic_now.preset() == crate::ruleset::Preset::Classic {
        ruleset.rules.ai_lead = as_classic_now.ai_lead;
        ruleset.rules.landing = as_classic_now.landing;
        ruleset.rules.group_keys = as_classic_now.group_keys;
        ruleset.rules.machine_gun_rounds = as_classic_now.machine_gun_rounds;
        ruleset.rules.hover_strafe = as_classic_now.hover_strafe;
        ruleset.rules.craft_spacing = as_classic_now.craft_spacing;
        ruleset.rules.masc = as_classic_now.masc;
        ruleset.rules.hired_fighter = as_classic_now.hired_fighter;
        ruleset.rules.hired_conduct = as_classic_now.hired_conduct;
        ruleset.rules.hired_model = as_classic_now.hired_model;
        ruleset.rules.craft_arrivals = as_classic_now.craft_arrivals;
        ruleset.rules.engine_loss = as_classic_now.engine_loss;
        ruleset.rules.way_out = as_classic_now.way_out;
        ruleset.rules.wake_together = as_classic_now.wake_together;
        ruleset.rules.quick_start = as_classic_now.quick_start;
        ruleset.rules.range_falloff = as_classic_now.range_falloff;
        ruleset.rules.long_fire = as_classic_now.long_fire;
    }
    // Enhanced's column walked with one toggle for the whole Mech to 134
    // (`RULE` 135 gave it a mode a group, ADR 0267).
    if version < ENHANCED_GROUP_MODES_VERSION && ruleset.rules.group_keys == GroupKeys::Walk {
        let as_enhanced_now = Rules {
            group_keys: Rules::ENHANCED.group_keys,
            ..ruleset.rules
        };
        if as_enhanced_now.preset() == crate::ruleset::Preset::Enhanced {
            ruleset.rules.group_keys = as_enhanced_now.group_keys;
        }
    }
    // Enhanced's column fired one group key's press at a time at 135 and
    // 136 (`RULE` 137 fires every held key's group, ADR 0272).
    if version < ENHANCED_KEYS_TOGETHER_VERSION && ruleset.rules.group_keys == GroupKeys::Groups {
        let as_enhanced_now = Rules {
            group_keys: Rules::ENHANCED.group_keys,
            ..ruleset.rules
        };
        if as_enhanced_now.preset() == crate::ruleset::Preset::Enhanced {
            ruleset.rules.group_keys = as_enhanced_now.group_keys;
        }
    }
    // Enhanced's column held one group a weapon from 137 to 141 (`RULE`
    // 142 gives a weapon several groups or none, ADR 0282).
    if version < ENHANCED_SHARED_GROUPS_VERSION && ruleset.rules.group_keys == GroupKeys::Together {
        let as_enhanced_now = Rules {
            group_keys: Rules::ENHANCED.group_keys,
            ..ruleset.rules
        };
        if as_enhanced_now.preset() == crate::ruleset::Preset::Enhanced {
            ruleset.rules.group_keys = as_enhanced_now.group_keys;
        }
    }
    // Enhanced's column was the original's MASC at 147 (`RULE` 148 gives it
    // MechWarrior Online's, ADR 0320).
    if version < MASC_COLUMNS_VERSION && ruleset.rules.masc == Masc::Original {
        let as_enhanced_now = Rules {
            masc: Rules::ENHANCED.masc,
            ..ruleset.rules
        };
        if as_enhanced_now.preset() == crate::ruleset::Preset::Enhanced {
            ruleset.rules.masc = as_enhanced_now.masc;
        }
    }
    // Both columns left gra5's protect open from 52 to 143 (`RULE` 144
    // closes it, ADR 0293): taken as closed above, kept only by a career
    // that reads as a column.
    if closed_protect && ruleset.rules.preset() == crate::ruleset::Preset::Custom {
        ruleset.rules.objective_repairs = repairs_as_stored;
    }
    ruleset
}

/// **Stored objective repairs as both columns read them now**: the repairs
/// alone stored at 52 to 143 were both columns' then, and are the protect
/// closed today (`RULE` 144); anything else as stored.
fn closed_protect_of(stored: Option<ObjectiveRepairs>, version: u16) -> Option<ObjectiveRepairs> {
    match stored {
        Some(ObjectiveRepairs::Corrected) if version < CLOSED_PROTECT_VERSION => {
            Some(ObjectiveRepairs::Closed)
        }
        stored => stored,
    }
}

/// **Stored group keys as Classic's column reads them now**: the sweep
/// stored before `RULE` version 133 and the cursor stored before 134 were
/// Classic's column then, and are the toggle today (the owner on checklists
/// 6 and 8); anything else as stored.
fn classic_group_keys_of(stored: Option<GroupKeys>, version: u16) -> Option<GroupKeys> {
    match stored {
        Some(GroupKeys::Sweep) if version < CLASSIC_ONE_CURSOR_VERSION => {
            Some(Rules::CLASSIC.group_keys)
        }
        Some(GroupKeys::Cursor) if version < CLASSIC_GROUP_TOGGLE_VERSION => {
            Some(Rules::CLASSIC.group_keys)
        }
        stored => stored,
    }
}

/// **A stored tilt as Classic's column reads it now**: the 16-bit build's
/// stored before `RULE` version 127 was Classic's column then, and is the
/// led one today (the owner on checklist 4); anything else as stored.
fn classic_tilt_of(stored: Option<AiLead>, version: u16) -> Option<AiLead> {
    match stored {
        Some(AiLead::Bearing) if version < CLASSIC_LED_TILT_VERSION => Some(Rules::CLASSIC.ai_lead),
        stored => stored,
    }
}

/// **A stored backoff as the columns read it now**: the reverse at once
/// stored before `RULE` version 130 was both columns' then, and is the walk
/// cycle's today (the owner on checklist 5); anything else as stored.
fn backoff_of(stored: Option<AiBackoff>, version: u16) -> Option<AiBackoff> {
    match stored {
        Some(AiBackoff::Reverse) if version < AI_BACKOFF_CYCLE_VERSION => Some(AiBackoff::Cycle),
        stored => stored,
    }
}

/// **A stored landing as Classic's column reads it now**: both builds' end
/// stored before `RULE` version 128 was Classic's column then, and is the
/// landing today (the owner on checklist 4); anything else as stored.
fn classic_landing_of(stored: Option<Landing>, version: u16) -> Option<Landing> {
    match stored {
        Some(Landing::Hover) if version < CLASSIC_LANDING_VERSION => Some(Rules::CLASSIC.landing),
        stored => stored,
    }
}

/// **Whether bet2's tank is both columns' at `RULE` 75 to 78**: its armed
/// drive, its rear as its front four times (the fighting drive before 75
/// is the armed one first).
fn both_columns_tank_before_79(drive: TankDrive, armour: TankArmour) -> bool {
    drive == TankDrive::Armed
        && armour == TankArmour::RearAsFront(crate::ruleset::TANK_ARMOUR_QUARTERS)
}

/// **bet2's tank as `column` reads it**: none stored (before version 66)
/// is the column's, and so are the fighting drive stored before 75 and the
/// armed drive at four times stored before 79 (both columns' then);
/// anything else as stored.
fn tank_as_column(
    stored: Option<(TankDrive, TankArmour)>,
    version: u16,
    column: Rules,
) -> (TankDrive, TankArmour) {
    let Some((drive, armour)) = stored else {
        return (column.tank_drive, column.tank_armour);
    };
    let drive = if version < 75 && drive == TankDrive::Fighting {
        TankDrive::Armed
    } else {
        drive
    };
    if version < 79 && both_columns_tank_before_79(drive, armour) {
        (column.tank_drive, column.tank_armour)
    } else {
        (drive, armour)
    }
}

/// **A stored durability as the corrections read it**: 2.0 stored before
/// `RULE` version 40 is 1.0, both columns' factor since version 39 (D6's
/// correction of an Enhanced career, widened by D7 to every career); any
/// other factor, and anything stored at 40 or later, as stored.
fn durability_as_corrected(stored: f32, version: u16) -> f32 {
    if version < 40 && stored == ENHANCED_DURABILITY_BEFORE_39 {
        Rules::ENHANCED.durability_scale
    } else {
        stored
    }
}

/// Enhanced's durability scale before `RULE` version 39: ADR 0014's
/// doubling.
const ENHANCED_DURABILITY_BEFORE_39: f32 = 2.0;

/// The `RULE` version from which Enhanced's presentation column draws the
/// remade Mechs (B13); a save before it stored the archive's as that column.
const ENHANCED_REMADE_MECHS_VERSION: u16 = 51;

/// **A stored presentation as Enhanced's column reads it now**: one saved
/// before [`ENHANCED_REMADE_MECHS_VERSION`] that is Enhanced's column in
/// every setting but its Mech models, which it stored as the archive's,
/// Enhanced's then, takes the remade (the owner's Q22 of stage 9, B14);
/// anything else as stored.
fn remade_as_enhanced(stored: Presentation, version: u16) -> Presentation {
    let enhanced = Presentation::ENHANCED;
    let on_the_column_of_then = stored.mech_models == MechModels::Archive
        && Presentation {
            mech_models: enhanced.mech_models,
            ..stored
        } == enhanced;
    if version < ENHANCED_REMADE_MECHS_VERSION && on_the_column_of_then {
        enhanced
    } else {
        stored
    }
}

/// **The sound pan as Classic's column reads it now**: the hard pan a save
/// before `RULE` version 36 stored as Classic's column is the soft law today
/// (the owner's Q19 of stage 6); anything else as stored.
fn classic_pan_of(stored: SoundPan, version: u16) -> SoundPan {
    if version < 36 && stored == SoundPan::HardOver {
        Rules::CLASSIC.sound_pan
    } else {
        stored
    }
}

/// A ruleset as its bytes say, a setting they predate taking its preset's
/// column; [`read_ruleset`] for a career, [`decode_ruleset`] for a
/// recording.
fn read_ruleset_as_stored(cursor: &mut Cursor<'_>, version: u16) -> Result<Ruleset, SaveError> {
    let durability_scale = cursor.f32("durability scale")?;
    if !(durability_scale.is_finite() && durability_scale > 0.0) {
        return Err(cursor.invalid("durability scale"));
    }
    let rules = Rules {
        durability_scale,
        leg_loss: cursor.code("leg loss", |c| match c {
            0 => Some(LegLoss::PerHitDraw),
            1 => Some(LegLoss::HoldsOnce),
            _ => None,
        })?,
        armour_facing: cursor.code("armour facing", |c| match c {
            0 => Some(ArmourFacing::Legs),
            1 => Some(ArmourFacing::Torso),
            _ => None,
        })?,
        weapon_fire: cursor.code("weapon fire", |c| match c {
            0 => Some(WeaponFire::AimDistance),
            1 => Some(WeaponFire::Converged),
            _ => None,
        })?,
        ai_aim: cursor.code("AI aim", |c| match c {
            0 => Some(AiAim::Fixed),
            1 => Some(AiAim::Closing),
            _ => None,
        })?,
        // All stored after the presentation group; read there.
        ai_line_of_fire: AiLineOfFire::Required,
        wreck_clearance: WreckClearance::KeepClear,
        flyer_contact: FlyerContact::GivesWay,
        reticle_lock: ReticleLock::FirstPress,
        missile_lock: MissileLock::AnyLauncher,
        sound_pan: cursor.code("sound pan", |c| match c {
            0 => Some(SoundPan::HardOver),
            1 => Some(SoundPan::Soft),
            _ => None,
        })?,
        // Both stored last, from version 12; read there.
        ground_relief: Rules::ENHANCED.ground_relief,
        ground_relief_strength: Rules::ENHANCED.ground_relief_strength,
        // From version 16; read there.
        hull_alignment: Rules::ENHANCED.hull_alignment,
        // From version 18; read there.
        missile_sight: Rules::ENHANCED.missile_sight,
        // From version 20; read there.
        nuke_markers: Rules::ENHANCED.nuke_markers,
        // From version 21; read there.
        narc_beacon: Rules::ENHANCED.narc_beacon,
        // From version 23; read there.
        wreck_parts: Rules::ENHANCED.wreck_parts,
        // From version 25; read there.
        missile_aim: Rules::ENHANCED.missile_aim,
        // From version 27; read there.
        empty_sections: Rules::ENHANCED.empty_sections,
        // From version 28; read there.
        disable_on_leg: Rules::ENHANCED.disable_on_leg,
        // From version 29; read there.
        relief_ai: Rules::ENHANCED.relief_ai,
        // From version 30; read there.
        pair_frame: Rules::ENHANCED.pair_frame,
        flyer_class: Rules::ENHANCED.flyer_class,
        head_throw: Rules::ENHANCED.head_throw,
        structure_footing: Rules::ENHANCED.structure_footing,
        // From version 32; read there.
        flyer_wrecks: Rules::ENHANCED.flyer_wrecks,
        walk_off: Rules::ENHANCED.walk_off,
        // From version 34; read there.
        buz1_mesa: Rules::ENHANCED.buz1_mesa,
        // From version 36; read there.
        splash_centre: Rules::ENHANCED.splash_centre,
        wreck_burn: Rules::ENHANCED.wreck_burn,
        // From version 37; read there.
        ai_probe: Rules::ENHANCED.ai_probe,
        // From version 38; read there.
        path_repairs: Rules::ENHANCED.path_repairs,
        // From version 39; read there.
        difficulty: Rules::ENHANCED.difficulty,
        // From version 40; read there.
        splash_sphere: Rules::ENHANCED.splash_sphere,
        // From version 43; read there.
        actor_gravity: Rules::ENHANCED.actor_gravity,
        spa2_repairs: Rules::ENHANCED.spa2_repairs,
        // From version 46; read there.
        spawn_drop: Rules::ENHANCED.spawn_drop,
        // From version 49; read there.
        manoeuvre_gate: Rules::ENHANCED.manoeuvre_gate,
        // From version 50; read there.
        ai_steering: Rules::ENHANCED.ai_steering,
        // From version 52; read there.
        objective_repairs: Rules::ENHANCED.objective_repairs,
        // From version 54; read there.
        spawn_placement: Rules::ENHANCED.spawn_placement,
        obstacle_side: Rules::ENHANCED.obstacle_side,
        // From version 55; read there.
        world_collision: Rules::ENHANCED.world_collision,
        // From version 56; read there.
        ai_hold: Rules::ENHANCED.ai_hold,
        // From version 57; read there.
        ai_reach: Rules::ENHANCED.ai_reach,
        // From version 59; read there.
        splash_heat: Rules::ENHANCED.splash_heat,
        // From version 60; read there.
        spawn_clear: Rules::ENHANCED.spawn_clear,
        // From version 61; read there.
        unbound_targets: Rules::ENHANCED.unbound_targets,
        // From version 62; read there.
        jump_landing: Rules::ENHANCED.jump_landing,
        // From version 63; read there.
        craft_climb: Rules::ENHANCED.craft_climb,
        craft_patrol: Rules::ENHANCED.craft_patrol,
        craft_course: Rules::ENHANCED.craft_course,
        // From version 64; read there.
        formation_frame: Rules::ENHANCED.formation_frame,
        // From version 65; read there.
        flamer_heat_cap: Rules::ENHANCED.flamer_heat_cap,
        // From version 66; read there.
        tank_drive: Rules::ENHANCED.tank_drive,
        tank_armour: Rules::ENHANCED.tank_armour,
        // From version 67; read there.
        held_wake: Rules::ENHANCED.held_wake,
        craft_defence: Rules::ENHANCED.craft_defence,
        // From version 68; read there.
        dependency_repairs: Rules::ENHANCED.dependency_repairs,
        // From version 69; read there.
        spa3_pace: Rules::ENHANCED.spa3_pace,
        // From version 70; read there.
        craft_trail: Rules::ENHANCED.craft_trail,
        // From version 71; read there.
        player_attack: Rules::ENHANCED.player_attack,
        // From version 72; read there.
        lbt_flee: Rules::ENHANCED.lbt_flee,
        // From version 74; read there.
        debris_gravity: Rules::ENHANCED.debris_gravity,
        // From version 77; read there.
        entry_flags: Rules::ENHANCED.entry_flags,
        // From version 78; read there.
        debris_roof: Rules::ENHANCED.debris_roof,
        // From version 81; read there, or the column's.
        weapon_pace: Rules::ENHANCED.weapon_pace,
        // From version 82; read there, or the column's.
        roof_tiers: Rules::ENHANCED.roof_tiers,
        // From version 84; read there, or the simulation's.
        cosmetic_draws: Rules::ENHANCED.cosmetic_draws,
        // From version 89; read there, or the climb.
        jump_lift: Rules::ENHANCED.jump_lift,
        // From version 93; read there, or the column's.
        walkoff_push: Rules::ENHANCED.walkoff_push,
        // From version 94; read there, or the column's.
        missile_let_go: Rules::ENHANCED.missile_let_go,
        // From version 95; read there, or the draw.
        torso_draw: Rules::ENHANCED.torso_draw,
        // From version 95's second byte; read there, or the destruction.
        thrown_muzzles: Rules::ENHANCED.thrown_muzzles,
        missing_muzzles: Rules::ENHANCED.missing_muzzles,
        // From version 98; read there, or the original's join.
        mek_join: Rules::ENHANCED.mek_join,
        // From version 99; read there, or the pull.
        slope_pull: Rules::ENHANCED.slope_pull,
        // From version 100; read there, or the column's.
        missile_lead: Rules::ENHANCED.missile_lead,
        // From version 101; read there, or the column's.
        splash_crowd: Rules::ENHANCED.splash_crowd,
        // From version 102; read there, or the column's.
        turned_boxes: Rules::ENHANCED.turned_boxes,
        // From version 104; read there, or the column's.
        shot_ground: Rules::ENHANCED.shot_ground,
        // From version 105; read there, or the column's.
        actor_ground: Rules::ENHANCED.actor_ground,
        // From version 106; read there, or the column's.
        chassis_roots: Rules::ENHANCED.chassis_roots,
        // From version 107; read there, or the column's.
        state_entry: Rules::ENHANCED.state_entry,
        // From version 108; read there, or the column's.
        sheet_floats: Rules::ENHANCED.sheet_floats,
        // From version 109; read there, or the column's.
        path_clearance: Rules::ENHANCED.path_clearance,
        // From version 110; read there, or the column's.
        actor_rest: Rules::ENHANCED.actor_rest,
        // From version 111; read there, or the column's.
        missile_agility: Rules::ENHANCED.missile_agility,
        // From version 112; read there, or the column's.
        anti_missile: Rules::ENHANCED.anti_missile,
        // From version 113; read there, or the column's.
        slender_boxes: Rules::ENHANCED.slender_boxes,
        // From version 114; read there, or the column's.
        path_ground: Rules::ENHANCED.path_ground,
        // From version 115; read there, or the column's.
        lead_rise: Rules::ENHANCED.lead_rise,
        // From version 116; read there, or the column's.
        path_keep_off: Rules::ENHANCED.path_keep_off,
        // From version 117; read there, or the column's.
        stripped_wreck: Rules::ENHANCED.stripped_wreck,
        // From version 118; read there, or the column's.
        ai_lead: Rules::ENHANCED.ai_lead,
        // From version 119; read there, or the column's.
        ai_group_fire: Rules::ENHANCED.ai_group_fire,
        // From version 120; read there, or the column's.
        sealed_boxes: Rules::ENHANCED.sealed_boxes,
        // From version 121; read there, or the column's.
        landing: Rules::ENHANCED.landing,
        // From version 122; read there, or the column's.
        sealed_floor: Rules::ENHANCED.sealed_floor,
        // From version 123; read there, or the column's.
        open_boxes: Rules::ENHANCED.open_boxes,
        // From version 124; read there, or the column's.
        ai_backoff: Rules::ENHANCED.ai_backoff,
        // From version 125; read there, or the column's.
        ai_standoff: Rules::ENHANCED.ai_standoff,
        // From version 126; read there, or the column's.
        craft_routes: Rules::ENHANCED.craft_routes,
        // From version 129; read there, or the column's.
        group_keys: Rules::ENHANCED.group_keys,
        // From version 131; read there, or the column's.
        open_floor: Rules::ENHANCED.open_floor,
        // From version 132; read there, or the column's.
        open_probe: Rules::ENHANCED.open_probe,
        // From version 136; read there, or the column's.
        bot_react: Rules::ENHANCED.bot_react,
        // From version 138; read there, or the column's.
        machine_gun_rounds: Rules::ENHANCED.machine_gun_rounds,
        // From version 141; read there, or the column's.
        target_aim: Rules::ENHANCED.target_aim,
        // From version 143; read there, or the column's.
        hover_strafe: Rules::ENHANCED.hover_strafe,
        // From version 145; read there, or the column's.
        craft_spacing: Rules::ENHANCED.craft_spacing,
        // From version 146; read there, or the column's.
        trap_markers: Rules::ENHANCED.trap_markers,
        masc: Rules::ENHANCED.masc,
        hired_fighter: Rules::ENHANCED.hired_fighter,
        hired_conduct: Rules::ENHANCED.hired_conduct,
        hired_model: Rules::ENHANCED.hired_model,
        leader_selector: Rules::ENHANCED.leader_selector,
        craft_arrivals: Rules::ENHANCED.craft_arrivals,
        engine_loss: Rules::ENHANCED.engine_loss,
        arena_starts: Rules::ENHANCED.arena_starts,
        clan_jenner: Rules::ENHANCED.clan_jenner,
        scene_formations: Rules::ENHANCED.scene_formations,
        way_out: Rules::ENHANCED.way_out,
        wake_together: Rules::ENHANCED.wake_together,
        quick_start: Rules::ENHANCED.quick_start,
        range_falloff: Rules::ENHANCED.range_falloff,
        long_fire: Rules::ENHANCED.long_fire,
    };
    let presentation = Presentation {
        texture_filter: cursor.code("texture filter", |c| match c {
            0 => Some(TextureFilter::Nearest),
            1 => Some(TextureFilter::Linear),
            _ => None,
        })?,
        fades: cursor.code("fades", |c| match c {
            0 => Some(Fades::Lookup),
            1 => Some(Fades::Analytic),
            _ => None,
        })?,
        eight_bit_look: cursor.bool("eight-bit look")?,
        damage_shade: cursor.code("damage shade", |c| match c {
            0 => Some(DamageShade::MapsOwn),
            1 => Some(DamageShade::Graded),
            _ => None,
        })?,
        effect_depth: cursor.code("effect depth", |c| match c {
            0 => Some(EffectDepth::InFront),
            1 => Some(EffectDepth::Sorted),
            _ => None,
        })?,
        // Stored after the rules; read there.
        death_card: DeathCard::FacesCamera,
        corner_marks: CornerMarks::Cleared,
        mech_models: MechModels::Archive,
        view_pitch: ViewPitch::Centred,
        hud: HudStyle::Enhanced,
        world_fan: WorldFan::Faces,
        light_law: LightLaw::Falloff,
        effect_cards: EffectCards::Omitted,
        sky: SkyStyle::Modern,
        falls: Falls::Modern,
        rotor: Rotor::Spun,
        thermal: Thermal::Glass,
        soundtrack: Soundtrack::Remade,
        music_loop: MusicLoop::Seamless,
        // From version 83; read there, or the column's.
        mech_gait: MechGait::Planted,
    };
    let line_of_fire = if version >= 2 {
        Some(cursor.code("AI line of fire", |c| match c {
            0 => Some(AiLineOfFire::Ignored),
            1 => Some(AiLineOfFire::Required),
            _ => None,
        })?)
    } else {
        None
    };
    let wreck_clearance = if version >= 3 {
        Some(cursor.code("wreck clearance", |c| match c {
            0 => Some(WreckClearance::Ignored),
            1 => Some(WreckClearance::KeepClear),
            _ => None,
        })?)
    } else {
        None
    };
    if version >= 4 {
        // The withdrawn ADR 0037's byte; see [`RULESET_VERSION`].
        cursor.code("withdrawn neutral stance", |c| (c <= 1).then_some(()))?;
    }
    let reticle_lock = if version >= 5 {
        Some(cursor.code("reticle lock", |c| match c {
            0 => Some(ReticleLock::AfterValidation),
            1 => Some(ReticleLock::FirstPress),
            _ => None,
        })?)
    } else {
        None
    };
    let death_card = if version >= 6 {
        Some(cursor.code("death card", |c| match c {
            0 => Some(DeathCard::Fixed),
            1 => Some(DeathCard::FacesCamera),
            _ => None,
        })?)
    } else {
        None
    };
    let flyer_contact = if version >= 7 {
        Some(cursor.code("flyer contact", |c| match c {
            0 => Some(FlyerContact::Collides),
            1 => Some(FlyerContact::GivesWay),
            _ => None,
        })?)
    } else {
        None
    };
    let corner_marks = if version >= 8 {
        Some(cursor.code("corner marks", |c| match c {
            0 => Some(CornerMarks::Kept),
            1 => Some(CornerMarks::Cleared),
            _ => None,
        })?)
    } else {
        None
    };
    let mech_models = if version >= 9 {
        Some(cursor.code("Mech models", |c| match c {
            0 => Some(MechModels::Archive),
            1 => Some(MechModels::Remade),
            _ => None,
        })?)
    } else {
        None
    };
    let view_pitch = if version >= 10 {
        Some(cursor.code("view pitch", |c| match c {
            0 => Some(ViewPitch::Level),
            1 => Some(ViewPitch::Centred),
            _ => None,
        })?)
    } else {
        None
    };
    let hud = if version >= 11 {
        Some(cursor.code("HUD", |c| match c {
            0 => Some(HudStyle::Original),
            1 => Some(HudStyle::Enhanced),
            _ => None,
        })?)
    } else {
        None
    };
    // **The relief is off at strength 1 in both columns**, so a save that
    // predates it takes that and its preset is unchanged either way.
    let (ground_relief, ground_relief_strength) = if version >= 12 {
        let relief = cursor.code("ground relief", |c| match c {
            0 => Some(GroundRelief::Flat),
            1 => Some(GroundRelief::Detailed),
            _ => None,
        })?;
        let strength = cursor.f32("ground relief strength")?;
        if !(strength.is_finite() && strength >= 0.0) {
            return Err(cursor.invalid("ground relief strength"));
        }
        (relief, strength)
    } else {
        (
            Rules::CLASSIC.ground_relief,
            Rules::CLASSIC.ground_relief_strength,
        )
    };
    let rules = Rules {
        ground_relief,
        ground_relief_strength,
        ..rules
    };
    let world_fan = if version >= 13 {
        Some(cursor.code("world fan", |c| match c {
            0 => Some(WorldFan::Original),
            1 => Some(WorldFan::Faces),
            _ => None,
        })?)
    } else {
        None
    };
    let missile_lock = if version >= 14 {
        Some(cursor.code("missile lock", |c| match c {
            0 => Some(MissileLock::SelectedWeapon),
            1 => Some(MissileLock::AnyLauncher),
            _ => None,
        })?)
    } else {
        None
    };
    let light_law = if version >= 15 {
        Some(cursor.code("light law", |c| match c {
            0 => Some(LightLaw::Box),
            1 => Some(LightLaw::Falloff),
            _ => None,
        })?)
    } else {
        None
    };
    // **Realigned in both columns**, so a save that predates it takes that
    // and its preset is unchanged either way; a recording is set back to
    // the authored placement by [`decode_ruleset`].
    let hull_alignment = if version >= 16 {
        cursor.code("hull alignment", |c| match c {
            0 => Some(HullAlignment::Authored),
            1 => Some(HullAlignment::Realigned),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.hull_alignment
    };
    let (soundtrack, music_loop) = if version >= 17 {
        (
            Some(cursor.code("soundtrack", |c| match c {
                0 => Some(Soundtrack::Originals),
                1 => Some(Soundtrack::Remade),
                _ => None,
            })?),
            Some(cursor.code("music loop", |c| match c {
                0 => Some(MusicLoop::Disc),
                1 => Some(MusicLoop::Seamless),
                _ => None,
            })?),
        )
    } else {
        (None, None)
    };
    let missile_sight = if version >= 18 {
        Some(cursor.code("missile sight", |c| match c {
            0 => Some(MissileSight::Ignored),
            1 => Some(MissileSight::Required),
            _ => None,
        })?)
    } else {
        None
    };
    let effect_cards = if version >= 19 {
        Some(cursor.code("effect cards", |c| match c {
            0 => Some(EffectCards::Recovered),
            1 => Some(EffectCards::Omitted),
            _ => None,
        })?)
    } else {
        None
    };
    // **Passed through in both columns**, so a save that predates it takes
    // that and its preset is unchanged either way; a recording is set back
    // to solid markers by [`decode_ruleset`].
    let nuke_markers = if version >= 20 {
        cursor.code("nuke markers", |c| match c {
            0 => Some(NukeMarkers::Solid),
            1 => Some(NukeMarkers::PassThrough),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.nuke_markers
    };
    let narc_beacon = if version >= 21 {
        Some(cursor.code("NARC beacon", |c| match c {
            0 => Some(NarcBeacon::Unplanted),
            1 => Some(NarcBeacon::Planted),
            _ => None,
        })?)
    } else {
        None
    };
    // **Gathered in both columns**, so a save that predates it takes that
    // and its preset is unchanged either way; a recording is set back to
    // the authored part by [`decode_ruleset`].
    let wreck_parts = if version >= 23 {
        cursor.code("wreck parts", |c| match c {
            0 => Some(WreckParts::Authored),
            1 => Some(WreckParts::Gathered),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.wreck_parts
    };
    let sky = if version >= 24 {
        Some(cursor.code("sky", |c| match c {
            0 => Some(SkyStyle::Original),
            1 => Some(SkyStyle::Remade),
            2 => Some(SkyStyle::Modern),
            _ => None,
        })?)
    } else {
        None
    };
    // **The original's in Classic, the sphere's centre in Enhanced** (the
    // owner's option 3), so a save that predates it takes its column, as the
    // lock's rule does; a recording is set back to the sphere's centre by
    // [`decode_ruleset`].
    let missile_aim = if version >= 25 {
        Some(cursor.code("missile aim", |c| match c {
            0 => Some(MissileAim::SphereCentre),
            1 => Some(MissileAim::Original),
            2 => Some(MissileAim::Strike),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 26: the falls.
    let falls = if version >= 26 {
        Some(cursor.code("falls", |c| match c {
            0 => Some(Falls::None),
            1 => Some(Falls::Recovered),
            2 => Some(Falls::Modern),
            _ => None,
        })?)
    } else {
        None
    };
    // **Standing in both columns**, so a save that predates it takes that
    // and its preset is unchanged either way; a recording is set back to
    // the sections lost by [`decode_ruleset`].
    let empty_sections = if version >= 27 {
        cursor.code("empty sections", |c| match c {
            0 => Some(EmptySections::Lost),
            1 => Some(EmptySections::Standing),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.empty_sections
    };
    // **The original's in Classic, the lost leg in Enhanced**, so a save
    // that predates it takes its column, as the missiles' aim does; a
    // recording is set back to the original's by [`decode_ruleset`].
    let disable_on_leg = if version >= 28 {
        Some(cursor.code("disable on leg", |c| match c {
            0 => Some(DisableOnLeg::Deadline),
            1 => Some(DisableOnLeg::LegLost),
            _ => None,
        })?)
    } else {
        None
    };
    // **The recovered rules in Classic, Enhanced's in Enhanced**, so a save
    // that predates it takes its column; a recording is set back to the
    // recovered rules by [`decode_ruleset`].
    let relief_ai = if version >= 29 {
        Some(cursor.code("relief AI", |c| match c {
            0 => Some(ReliefAi::Recovered),
            1 => Some(ReliefAi::Aware),
            _ => None,
        })?)
    } else {
        None
    };
    // **The same in both columns**, so a save that predates them takes them
    // and its preset is unchanged either way; a recording is set back to
    // the rules it was flown under by [`decode_ruleset`].
    let (pair_frame, flyer_class, head_throw) = if version >= 30 {
        (
            cursor.code("pair frame", |c| match c {
                0 => Some(PairFrame::Positions),
                1 => Some(PairFrame::Vehicles),
                2 => Some(PairFrame::Origins),
                _ => None,
            })?,
            cursor.code("flyer class", |c| match c {
                0 => Some(FlyerClass::RestHeight),
                1 => Some(FlyerClass::Drawn),
                _ => None,
            })?,
            cursor.code("head throw", |c| match c {
                0 => Some(HeadThrow::Kept),
                1 => Some(HeadThrow::Thrown),
                _ => None,
            })?,
        )
    } else {
        (
            Rules::CLASSIC.pair_frame,
            Rules::CLASSIC.flyer_class,
            Rules::CLASSIC.head_throw,
        )
    };
    // **Settled in both columns**, so a save that predates it takes that and
    // its preset is unchanged either way; a recording is set back to the
    // authored placement by [`decode_ruleset`]. Before version 33, 1 was the
    // column, every structure then settled: a career takes today's column,
    // and a recording is set back to sig2's plant alone by
    // [`decode_ruleset`]. Likewise before version 35 2 was the column, the
    // census's table without the wol trees and gra1's boat.
    let structure_footing = if version >= 31 {
        cursor.code("structure footing", |c| match c {
            0 => Some(StructureFooting::Authored),
            1 if version < 33 => Some(StructureFooting::SettledDoubtful),
            1 => Some(StructureFooting::Settled),
            2 if version < 33 => None,
            2 if version < 35 => Some(StructureFooting::SettledDoubtful),
            2 => Some(StructureFooting::SettledAll),
            3 if version >= 35 => Some(StructureFooting::SettledDoubtful),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.structure_footing
    };
    // **Both the same in both columns**, so a save that predates them takes
    // that and its preset is unchanged either way; a recording is set back
    // to the hovering wreck and the band on the face by [`decode_ruleset`].
    let (flyer_wrecks, walk_off) = if version >= 32 {
        (
            cursor.code("flyer wrecks", |c| match c {
                0 => Some(FlyerWrecks::Hover),
                1 => Some(FlyerWrecks::Fall),
                _ => None,
            })?,
            cursor.code("walk-off", |c| match c {
                0 => Some(WalkOff::Follow),
                1 => Some(WalkOff::Fall),
                _ => None,
            })?,
        )
    } else {
        (Rules::CLASSIC.flyer_wrecks, Rules::CLASSIC.walk_off)
    };
    // **The same in both columns**, so a save that predates it takes that
    // and its preset is unchanged either way; a recording is set back to the
    // tall mesa by [`decode_ruleset`]. Lowered stored before version 44 (a
    // placeholder) was the column of then: a career takes today's, mended,
    // and a recording is set back to W12's lowered mesa by
    // [`decode_ruleset`].
    let buz1_mesa = if version >= 34 {
        cursor.code("buz1 mesa", |c| match c {
            0 => Some(Buz1Mesa::Authored),
            1 if version < 44 => Some(Buz1Mesa::Mended),
            1 => Some(Buz1Mesa::Lowered),
            2 if version >= 44 => Some(Buz1Mesa::Mended),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.buz1_mesa
    };
    // **The same in both columns**, so a save that predates them takes them
    // and its preset is unchanged either way; a recording is set back to
    // V10's rules by [`decode_ruleset`].
    let (splash_centre, wreck_burn) = if version >= 36 {
        (
            cursor.code("splash centre", |c| match c {
                0 => Some(SplashCentre::Position),
                1 => Some(SplashCentre::Origin),
                _ => None,
            })?,
            cursor.code("wreck burn", |c| match c {
                0 => Some(WreckBurn::AtDeath),
                1 => Some(WreckBurn::Follows),
                _ => None,
            })?,
        )
    } else {
        (Rules::CLASSIC.splash_centre, Rules::CLASSIC.wreck_burn)
    };
    // Version 36, the presentation group's: the rotor.
    let rotor = if version >= 36 {
        Some(cursor.code("rotor", |c| match c {
            0 => Some(Rotor::Flipbook),
            1 => Some(Rotor::Spun),
            2 => Some(Rotor::Blur),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 37: the AI's probe. **Level in Classic, the ground in
    // Enhanced**, so a save that predates it takes its column; a recording
    // is set back to the level probe by [`decode_ruleset`].
    let ai_probe = if version >= 37 {
        Some(cursor.code("AI probe", |c| match c {
            0 => Some(AiProbe::Level),
            1 => Some(AiProbe::Ground),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 38: the path tasks' corrections, **the same in both
    // columns**; a recording is set back to the rules before by
    // [`decode_ruleset`].
    let path_repairs = if version >= 38 {
        cursor.code("path repairs", |c| match c {
            0 => Some(PathRepairs::Before),
            1 => Some(PathRepairs::Corrected),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.path_repairs
    };
    // Version 39: the original's difficulty, **MEDIUM in both columns**; a
    // recording is set back to none by [`decode_ruleset`].
    let difficulty = if version >= 39 {
        Some(cursor.code("difficulty", |c| match c {
            0 => Some(Difficulty::Easy),
            1 => Some(Difficulty::Medium),
            2 => Some(Difficulty::Hard),
            3 => Some(Difficulty::Unscaled),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 40: how far a splash reaches, **the stored sphere in both
    // columns**; a recording is set back to the corner from the origin by
    // [`decode_ruleset`].
    let splash_sphere = if version >= 40 {
        cursor.code("splash sphere", |c| match c {
            0 => Some(SplashSphere::Origin),
            1 => Some(SplashSphere::BoxCentre),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.splash_sphere
    };
    // Version 41 (B12), the presentation group's: the thermal view. A
    // save or recording that predates it takes its look's column
    // (`thermal_column` below).
    let thermal = if version >= 41 {
        Some(cursor.code("thermal view", |c| match c {
            0 => Some(Thermal::Whole),
            1 => Some(Thermal::Glass),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 43 (G9): the AI actors' gravity and spa2's drop, **the same
    // in both columns**; a recording is set back to the rules before by
    // [`decode_ruleset`].
    let (actor_gravity, spa2_repairs) = if version >= 43 {
        (
            cursor.code("actor gravity", |c| match c {
                0 => Some(ActorGravity::Standard),
                1 => Some(ActorGravity::Map),
                _ => None,
            })?,
            cursor.code("spa2 repairs", |c| match c {
                0 => Some(Spa2Repairs::Before),
                1 => Some(Spa2Repairs::Corrected),
                _ => None,
            })?,
        )
    } else {
        (Rules::CLASSIC.actor_gravity, Rules::CLASSIC.spa2_repairs)
    };
    // Version 46 (G10): what a spawn above its ground does, **the same in
    // both columns**; a recording is set back to the drop by
    // [`decode_ruleset`].
    let spawn_drop = if version >= 46 {
        cursor.code("spawn drop", |c| match c {
            0 => Some(SpawnDrop::Fall),
            1 => Some(SpawnDrop::OnSupport),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.spawn_drop
    };
    // Version 49 (G11): which actors the jump gate asks about, **the same in
    // both columns**; a recording is set back to every class by
    // [`decode_ruleset`].
    let manoeuvre_gate = if version >= 49 {
        cursor.code("manoeuvre gate", |c| match c {
            0 => Some(ManoeuvreGate::Every),
            1 => Some(ManoeuvreGate::Mechs),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.manoeuvre_gate
    };
    // Version 50 (R10): how the AI steers round an obstacle. **The
    // recovered pass in Classic, round it in Enhanced**, so a save that
    // predates it takes its column; a recording is set back to the recovered
    // pass by [`decode_ruleset`].
    let ai_steering = if version >= 50 {
        Some(cursor.code("AI steering", |c| match c {
            0 => Some(AiSteering::Recovered),
            1 => Some(AiSteering::Round),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 52 (G12): whether the mission tables' repairs apply, the
    // same in both columns (version 144 closed gra5's protect in both); a
    // save that predates it takes its column's, and a recording is set
    // back to the tables as authored by [`decode_ruleset`]. (Version 51
    // appends nothing.)
    let objective_repairs = if version >= 52 {
        Some(cursor.code("objective repairs", |c| match c {
            0 => Some(ObjectiveRepairs::Authored),
            1 => Some(ObjectiveRepairs::Corrected),
            // From version 144 (a file of before never stores it).
            2 => Some(ObjectiveRepairs::Closed),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 54 (R11): where an actor authored inside a building starts,
    // **by column** (a save that predates it takes its own preset's), and
    // which side of an obstacle the recovered pass turns to, **the same in
    // both columns**; a recording is set back to the start as authored and
    // the centre's side by [`decode_ruleset`]. (Version 53 appends nothing
    // here.)
    let (spawn_placement, obstacle_side) = if version >= 54 {
        (
            Some(cursor.code("spawn placement", |c| match c {
                0 => Some(SpawnPlacement::Authored),
                1 => Some(SpawnPlacement::Beside),
                _ => None,
            })?),
            cursor.code("obstacle side", |c| match c {
                0 => Some(ObstacleSide::Centre),
                1 => Some(ObstacleSide::Clear),
                _ => None,
            })?,
        )
    } else {
        (None, Rules::CLASSIC.obstacle_side)
    };
    // Version 55 (W15): what the world's collision takes, **the same in
    // both columns**; a recording is set back to the rules before it by
    // [`decode_ruleset`].
    let world_collision = if version >= 55 {
        cursor.code("world collision", |c| match c {
            0 => Some(WorldCollision::Before),
            1 => Some(WorldCollision::Recovered),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.world_collision
    };
    // Version 56 (R11's follow-up): whether the recovered pass holds its
    // course while its goal is blocked, **the same in both columns**; a
    // recording is set back to the hand-back by [`decode_ruleset`].
    let ai_hold = if version >= 56 {
        cursor.code("AI hold", |c| match c {
            0 => Some(AiHold::HandedBack),
            1 => Some(AiHold::Held),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.ai_hold
    };
    // Version 57 (R11's second follow-up): how far the recovered pass's
    // probes reach, **the same in both columns**; a recording is set back to
    // every probe from the centre by [`decode_ruleset`].
    let ai_reach = if version >= 57 {
        cursor.code("AI reach", |c| match c {
            0 => Some(AiReach::FromCentre),
            1 => Some(AiReach::WhereShort),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.ai_reach
    };
    // Version 59 (D9): what a splash does with its heat, **the same in both
    // columns**; a recording is set back to delivering it by
    // [`decode_ruleset`].
    let splash_heat = if version >= 59 {
        cursor.code("splash heat", |c| match c {
            0 => Some(SplashHeat::Delivered),
            1 => Some(SplashHeat::Unread),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.splash_heat
    };
    // Version 60 (R12): which starts the first step moves clear, **the same
    // in both columns**; a recording is set back to R11's buildings alone by
    // [`decode_ruleset`]. (Version 58 appends nothing here.)
    let spawn_clear = if version >= 60 {
        cursor.code("spawn clear", |c| match c {
            0 => Some(SpawnClear::Buildings),
            1 => Some(SpawnClear::Geometry),
            // Version 76 (R18d): and the fighters' start clear.
            2 => Some(SpawnClear::Fighters),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.spawn_clear
    };
    // Version 61 (G13): how a record that bound no target is answered,
    // **the same in both columns**; a recording is set back to pending by
    // [`decode_ruleset`].
    let unbound_targets = if version >= 61 {
        cursor.code("unbound targets", |c| match c {
            0 => Some(UnboundTargets::Pending),
            1 => Some(UnboundTargets::Recovered),
            2 => Some(UnboundTargets::Corrected),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.unbound_targets
    };
    // Version 62 (R12's follow-up): where an AI jump may carry the actor,
    // **the same in both columns**; a recording is set back to anywhere by
    // [`decode_ruleset`].
    let jump_landing = if version >= 62 {
        cursor.code("jump landing", |c| match c {
            0 => Some(JumpLanding::Anywhere),
            1 => Some(JumpLanding::Open),
            2 => Some(JumpLanding::Probed),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.jump_landing
    };
    // Version 63 (R13): the flying craft, **the same in both columns**; a
    // recording is set back to the rules before by [`decode_ruleset`].
    let (craft_climb, craft_patrol, craft_course) = if version >= 63 {
        (
            cursor.code("craft climb", |c| match c {
                0 => Some(CraftClimb::PerUpdate),
                1 => Some(CraftClimb::AtItsRate),
                _ => None,
            })?,
            cursor.code("craft patrol", |c| match c {
                0 => Some(CraftPatrol::Held),
                1 => Some(CraftPatrol::Circle),
                2 => Some(CraftPatrol::Aerodynes),
                // Version 70 (R18): the fighters' clear ring.
                3 => Some(CraftPatrol::Clear),
                // Version 73 (R18b): the climb out along the ring.
                4 => Some(CraftPatrol::ClimbOut),
                _ => None,
            })?,
            cursor.code("craft course", |c| match c {
                0 => Some(CraftCourse::Cached),
                1 => Some(CraftCourse::Prompt),
                _ => None,
            })?,
        )
    } else {
        (
            Rules::CLASSIC.craft_climb,
            Rules::CLASSIC.craft_patrol,
            Rules::CLASSIC.craft_course,
        )
    };
    // Version 64 (R14): which frame a formation slot is turned in, **the
    // same in both columns**; a recording is set back to the misread by
    // [`decode_ruleset`].
    let formation_frame = if version >= 64 {
        cursor.code("formation frame", |c| match c {
            0 => Some(FormationFrame::Unconverted),
            1 => Some(FormationFrame::Scene),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.formation_frame
    };
    // Version 65 (D10): how high a flamer may bring a struck Mech's heat,
    // **the same in both columns**; every value is one (0 uncapped, else
    // the cap); a recording is set back to uncapped by [`decode_ruleset`].
    let flamer_heat_cap = if version >= 65 {
        cursor.code("flamer heat cap", |c| {
            Some(match c {
                0 => FlamerHeatCap::Uncapped,
                cap => FlamerHeatCap::At(cap),
            })
        })?
    } else {
        Rules::CLASSIC.flamer_heat_cap
    };
    // Version 66 (R15): bet2's friendly tank's two rules, the same in both
    // columns until version 79 (the owner's tuning); a save before 66 takes
    // its column's, and a recording is set back to both builds' by
    // [`decode_ruleset`].
    let tank = if version >= 66 {
        Some((
            cursor.code("tank drive", |c| match c {
                0 => Some(TankDrive::Held),
                1 => Some(TankDrive::Ordered),
                2 => Some(TankDrive::Fighting),
                3 => Some(TankDrive::Armed),
                q @ 4..=6 => Some(TankDrive::Rationed(q - 3)),
                // None stored 7 before 79; read at any version, as 3 is.
                7 => Some(TankDrive::Split),
                _ => None,
            })?,
            cursor.code("tank armour", |c| match c {
                0 => Some(TankArmour::AsAuthored),
                1 => Some(TankArmour::Times(2)),
                2 | 128 => None,
                k @ 3..=127 => Some(TankArmour::Times(k)),
                // Whole factors 1 to 31 at every version (R15s's 132, four
                // times, is 16 quarters); 160 to 255 whole before version 75
                // and quarters from it.
                k @ 129..=159 => Some(TankArmour::RearAsFront(u16::from(k - 128) * 4)),
                k if version >= 75 => Some(TankArmour::RearAsFront(u16::from(k - 159))),
                k => Some(TankArmour::RearAsFront(u16::from(k - 128) * 4)),
            })?,
        ))
    } else {
        None
    };
    // Version 67 (R16): how a held group wakes and whether wol1's defenders
    // engage the helicopter, **the same in both columns**; a recording is
    // set back to both builds' by [`decode_ruleset`].
    let (held_wake, craft_defence) = if version >= 67 {
        (
            cursor.code("held wake", |c| match c {
                0 => Some(HeldWake::Authored),
                1 => Some(HeldWake::Sighted),
                _ => None,
            })?,
            cursor.code("craft defence", |c| match c {
                0 => Some(CraftDefence::Authored),
                1 => Some(CraftDefence::Engaged),
                _ => None,
            })?,
        )
    } else {
        (Rules::CLASSIC.held_wake, Rules::CLASSIC.craft_defence)
    };
    // Version 68 (G15r): whether the mission tables' dependency repairs
    // apply, **the same in both columns**; a recording is set back to the
    // tables as authored by [`decode_ruleset`].
    let dependency_repairs = if version >= 68 {
        cursor.code("dependency repairs", |c| match c {
            0 => Some(DependencyRepairs::Authored),
            1 => Some(DependencyRepairs::Corrected),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.dependency_repairs
    };
    // Version 69 (R17): how fast spa3's actors move, **the same in both
    // columns**; a recording is set back to both builds' by
    // [`decode_ruleset`].
    let spa3_pace = if version >= 69 {
        cursor.code("spa3 pace", |c| match c {
            0 => Some(Spa3Pace::Original),
            1 => Some(Spa3Pace::Ground),
            p @ 2..=99 => Some(Spa3Pace::Percent(p)),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.spa3_pace
    };
    // Version 70 (R18): where a class 8 craft's smoke leaves it, **the same
    // in both columns**; a recording is set back to the nose by
    // [`decode_ruleset`].
    let craft_trail = if version >= 70 {
        cursor.code("craft trail", |c| match c {
            0 => Some(CraftTrail::Nose),
            1 => Some(CraftTrail::Engines),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.craft_trail
    };
    // Version 71 (R19): when the player counts as attacking an actor,
    // **the same in both columns**; a recording is set back to the
    // stand-in by [`decode_ruleset`].
    let player_attack = if version >= 71 {
        cursor.code("player attack", |c| match c {
            0 => Some(PlayerAttack::Aimed),
            1 => Some(PlayerAttack::Struck),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.player_attack
    };
    // Version 72 (R15t): whether bet2's LBTs may withdraw into flee, **the
    // same in both columns**; a recording is set back to the authored
    // withdrawal by [`decode_ruleset`].
    let lbt_flee = if version >= 72 {
        cursor.code("lbt flee", |c| match c {
            0 => Some(LbtFlee::Authored),
            1 => Some(LbtFlee::Never),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.lbt_flee
    };
    // Version 74 (R17b): how a debris mover throws and falls, **the same
    // in both columns**; a recording is set back to the 1 g throw by
    // [`decode_ruleset`].
    let debris_gravity = if version >= 74 {
        cursor.code("debris gravity", |c| match c {
            0 => Some(DebrisGravity::OneG),
            1 => Some(DebrisGravity::Map),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.debris_gravity
    };
    // Version 77 (R19s): whether the state entry makes both builds' two
    // other writes of the order flags, **the same in both columns**; a
    // recording is set back to neither by [`decode_ruleset`].
    let entry_flags = if version >= 77 {
        cursor.code("entry flags", |c| match c {
            0 => Some(EntryFlags::Before),
            1 => Some(EntryFlags::BothBuilds),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.entry_flags
    };
    // Version 78 (R17c): whether a rising debris mover bounces off a roof,
    // **the same in both columns**; a recording is set back to rising
    // through by [`decode_ruleset`].
    let debris_roof = if version >= 78 {
        cursor.code("debris roof", |c| match c {
            0 => Some(DebrisRoof::Through),
            1 => Some(DebrisRoof::Bounces),
            _ => None,
        })?
    } else {
        Rules::CLASSIC.debris_roof
    };
    // Version 81: how a mounted weapon class is paced, **which parts the
    // columns**: none stored (before 81) is the column's, as the tank's is,
    // so no older career changes preset on loading; a recording is set back
    // to the records as recovered by [`decode_ruleset`]. Its 2, the balance
    // pass, is version 96's (a value, no byte); none stored it before, and
    // it is read at any version, as the tank drive's 7 is. Its 3, the range
    // pass, is version 103's, read the same way.
    let weapon_pace = if version >= 81 {
        Some(cursor.code("weapon pace", |c| match c {
            0 => Some(WeaponPace::Recovered),
            1 => Some(WeaponPace::Retimed),
            2 => Some(WeaponPace::Rebalanced),
            3 => Some(WeaponPace::Ranged),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 82: the city roofs' tiers, **which part the columns**, as the
    // weapon pace does.
    let roof_tiers = if version >= 82 {
        Some(cursor.code("roof tiers", |c| match c {
            0 => Some(RoofTiers::Bare),
            1 => Some(RoofTiers::Raised),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 83: how a Mech's legs are drawn, **which parts the columns**.
    let mech_gait = if version >= 83 {
        Some(cursor.code("mech gait", |c| match c {
            0 => Some(MechGait::Recovered),
            1 => Some(MechGait::Planted),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 84: whose stream the cosmetic draws take (ADR 0111), which
    // parts nothing.
    let cosmetic_draws = if version >= 84 {
        Some(cursor.code("cosmetic draws", |c| match c {
            0 => Some(CosmeticDraws::Simulation),
            1 => Some(CosmeticDraws::Presentation),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 89: whether a lifting jet's climb survives the snap (ADR
    // 0124), which parts nothing.
    let jump_lift = if version >= 89 {
        Some(cursor.code("jump lift", |c| match c {
            0 => Some(JumpLift::Recovered),
            1 => Some(JumpLift::Climb),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 93: whether a slow walk-off is pushed out from the face (ADR
    // 0128): Enhanced's push, Classic's drop.
    let walkoff_push = if version >= 93 {
        Some(cursor.code("walk-off push", |c| match c {
            0 => Some(WalkOffPush::Recovered),
            1 => Some(WalkOffPush::Clear),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 94: whether a missile that has passed its target lets go of
    // it (ADR 0163): Enhanced's let-go, Classic's crawl.
    let missile_let_go = if version >= 94 {
        Some(cursor.code("missile let-go", |c| match c {
            0 => Some(MissileLetGo::Crawl),
            1 => Some(MissileLetGo::LetGo),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 95: how a body hit picks its torso (ADR 0167), which parts
    // nothing.
    let torso_draw = if version >= 95 {
        Some(cursor.code("torso draw", |c| match c {
            0 => Some(TorsoDraw::Salted),
            1 => Some(TorsoDraw::Drawn),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 95's second byte: whether a weapon whose muzzle hangs under a
    // thrown part fires on (ADR 0167), which parts nothing.
    let thrown_muzzles = if version >= 95 {
        Some(cursor.code("thrown muzzles", |c| match c {
            0 => Some(ThrownMuzzles::FireOn),
            1 => Some(ThrownMuzzles::Destroyed),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 97: where a weapon with no muzzle of its own fires from (ADR
    // 0177), which parts nothing.
    let missing_muzzles = if version >= 97 {
        Some(cursor.code("missing muzzles", |c| match c {
            0 => Some(MissingMuzzles::StandIn),
            1 => Some(MissingMuzzles::Borrowed),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 98: which location a weapon is mounted in (ADR 0178), which
    // parts nothing.
    let mek_join = if version >= 98 {
        Some(cursor.code("MEK join", |c| match c {
            0 => Some(MekJoin::FirstMatch),
            1 => Some(MekJoin::Original),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 99: whether the drive feels the slope it walks on (ADR 0174),
    // which parts nothing.
    let slope_pull = if version >= 99 {
        Some(cursor.code("slope pull", |c| match c {
            0 => Some(SlopePull::Level),
            1 => Some(SlopePull::Pulled),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 100: whether a guided missile leads its target (ADR 0199),
    // which parts the columns.
    let missile_lead = if version >= 100 {
        Some(cursor.code("missile lead", |c| match c {
            0 => Some(MissileLead::Pursuit),
            1 => Some(MissileLead::Lead),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 101: whose bursts the spawner's crowd counts for the splash
    // (ADR 0204), which parts the columns.
    let splash_crowd = if version >= 101 {
        Some(cursor.code("splash crowd", |c| match c {
            0 => Some(SplashCrowd::Shared),
            1 => Some(SplashCrowd::PerLauncher),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 102: how a standing turned box is measured (ADR 0203),
    // which parts nothing.
    let turned_boxes = if version >= 102 {
        Some(cursor.code("turned boxes", |c| match c {
            0 => Some(TurnedBoxes::World),
            1 => Some(TurnedBoxes::OwnFrame),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 104: what a shot under the floor plane meets where nothing is
    // in band (ADR 0210).
    let shot_ground = if version >= 104 {
        Some(cursor.code("shot ground", |c| match c {
            0 => Some(ShotGround::Plane),
            1 => Some(ShotGround::Relief),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 105: what an actor's ground is where nothing is in band
    // (ADR 0212).
    let actor_ground = if version >= 105 {
        Some(cursor.code("actor ground", |c| match c {
            0 => Some(ActorGround::Plane),
            1 => Some(ActorGround::Relief),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 106: where a chassis's root stands over its origin (ADR
    // 0213).
    let chassis_roots = if version >= 106 {
        Some(cursor.code("chassis roots", |c| match c {
            0 => Some(ChassisRoots::Authored),
            1 => Some(ChassisRoots::OnOrigin),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 107: what a rule-taken AI state entry does (ADR 0214).
    let state_entry = if version >= 107 {
        Some(cursor.code("state entry", |c| match c {
            0 => Some(StateEntry::Held),
            1 => Some(StateEntry::Recovered),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 108: whether the floating sheets are set down.
    let sheet_floats = if version >= 108 {
        Some(cursor.code("sheet floats", |c| match c {
            0 => Some(SheetFloats::Authored),
            1 => Some(SheetFloats::SetDown),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 109: whether a flying path holds a margin over the terrain.
    let path_clearance = if version >= 109 {
        Some(cursor.code("path clearance", |c| match c {
            0 => Some(PathClearance::Authored),
            1 => Some(PathClearance::Held),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 110: where a height-pinned actor and an emplacement rest.
    let actor_rest = if version >= 110 {
        Some(cursor.code("actor rest", |c| match c {
            0 => Some(ActorRest::Before),
            1 => Some(ActorRest::Settled),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 111: how sharply a guided missile turns.
    let missile_agility = if version >= 111 {
        Some(cursor.code("missile agility", |c| match c {
            0 => Some(MissileAgility::Recovered),
            1 => Some(MissileAgility::Sluggish),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 112: the anti-missile system.
    let anti_missile = if version >= 112 {
        Some(cursor.code("anti-missile system", |c| match c {
            0 => Some(AntiMissile::Absent),
            1 => Some(AntiMissile::Recovered),
            2 => Some(AntiMissile::Tuned),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 113: how a slender box is measured.
    let slender_boxes = if version >= 113 {
        Some(cursor.code("slender boxes", |c| match c {
            0 => Some(SlenderBoxes::Boxed),
            1 => Some(SlenderBoxes::Drawn),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 114: whether a scripted ground vehicle rests on the relief.
    let path_ground = if version >= 114 {
        Some(cursor.code("path ground", |c| match c {
            0 => Some(PathGround::Authored),
            1 => Some(PathGround::OnRelief),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 115: whether a lead takes the ground's rise under a walker.
    let lead_rise = if version >= 115 {
        Some(cursor.code("lead rise", |c| match c {
            0 => Some(LeadRise::Level),
            1 => Some(LeadRise::Ground),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 116: whether an AI Mech keeps off a ground vehicle's path.
    let path_keep_off = if version >= 116 {
        Some(cursor.code("path keep-off", |c| match c {
            0 => Some(PathKeepOff::Charges),
            1 => Some(PathKeepOff::Beside),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 117: whether a destroyed Mech with nothing left on it is a
    // target.
    let stripped_wreck = if version >= 117 {
        Some(cursor.code("stripped wreck", |c| match c {
            0 => Some(StrippedWreck::WholeBox),
            1 => Some(StrippedWreck::NoTarget),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 118: whether an AI pilot of the leading kind leads its target.
    let ai_lead = if version >= 118 {
        Some(cursor.code("ai lead", |c| match c {
            0 => Some(AiLead::Unled),
            1 => Some(AiLead::Bearing),
            2 => Some(AiLead::BearingAndPitch),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 119: whether an AI pilot with a mode fires its whole group.
    let ai_group_fire = if version >= 119 {
        Some(cursor.code("ai group fire", |c| match c {
            0 => Some(AiGroupFire::Cursor),
            1 => Some(AiGroupFire::Group),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 120: how a sealed box is measured.
    let sealed_boxes = if version >= 120 {
        Some(cursor.code("sealed boxes", |c| match c {
            0 => Some(SealedBoxes::Boxed),
            1 => Some(SealedBoxes::Drawn),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 121: whether a craft that lands comes to rest on the ground.
    let landing = if version >= 121 {
        Some(cursor.code("landing", |c| match c {
            0 => Some(Landing::Hover),
            1 => Some(Landing::OnGround),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 122: how wide a floor a sealed box must hold.
    let sealed_floor = if version >= 122 {
        Some(cursor.code("sealed floor", |c| match c {
            0 => Some(SealedFloor::Wide),
            1 => Some(SealedFloor::Lowered),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 123: how an open box is measured.
    let open_boxes = if version >= 123 {
        Some(cursor.code("open boxes", |c| match c {
            0 => Some(OpenBoxes::Boxed),
            1 => Some(OpenBoxes::Drawn),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 124: whether the AI backs away.
    let ai_backoff = if version >= 124 {
        Some(cursor.code("ai backoff", |c| match c {
            0 => Some(AiBackoff::Forward),
            1 => Some(AiBackoff::Reverse),
            // From version 130 (a file of before never stores it).
            2 => Some(AiBackoff::Cycle),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 125: arm 0's standoff.
    let ai_standoff = if version >= 125 {
        Some(cursor.code("ai standoff", |c| match c {
            0 => Some(AiStandoff::Flat),
            1 => Some(AiStandoff::Record),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 126: the craft routes.
    let craft_routes = if version >= 126 {
        Some(cursor.code("craft routes", |c| match c {
            0 => Some(CraftRoutes::Straight),
            1 => Some(CraftRoutes::Routed),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 129: the group keys.
    let group_keys = if version >= 129 {
        Some(cursor.code("group keys", |c| match c {
            0 => Some(GroupKeys::Walk),
            1 => Some(GroupKeys::Sweep),
            // From version 133 (a file of before never stores it).
            2 => Some(GroupKeys::Cursor),
            // From version 134 (a file of before never stores it).
            3 => Some(GroupKeys::Toggle),
            // From version 135 (a file of before never stores it).
            4 => Some(GroupKeys::Groups),
            // From version 137 (a file of before never stores it).
            5 => Some(GroupKeys::Together),
            // From version 142 (a file of before never stores it).
            6 => Some(GroupKeys::Shared),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 131: how wide a floor an open box must hold.
    let open_floor = if version >= 131 {
        Some(cursor.code("open floor", |c| match c {
            0 => Some(OpenFloor::Wide),
            1 => Some(OpenFloor::Lowered),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 132: the open probe.
    let open_probe = if version >= 132 {
        Some(cursor.code("open probe", |c| match c {
            0 => Some(OpenProbe::Drawn),
            1 => Some(OpenProbe::Boxed),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 136: the bot's turn on a pilot who hits it.
    let bot_react = if version >= 136 {
        Some(cursor.code("bot react", |c| match c {
            0 => Some(BotReact::Kept),
            1 => Some(BotReact::Pilot),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 138: a machine gun's rounds a unit.
    let machine_gun_rounds = if version >= 138 {
        Some(cursor.code("machine gun rounds", |c| match c {
            0 => Some(MachineGunRounds::One),
            1 => Some(MachineGunRounds::Three),
            2 if version >= 139 => Some(MachineGunRounds::Cycle),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 141: how an AI actor in `target` aims its torso.
    let target_aim = if version >= 141 {
        Some(cursor.code("target aim", |c| match c {
            0 => Some(TargetAim::Legs),
            1 => Some(TargetAim::Torso),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 143: whether a hovercraft seat strafes.
    let hover_strafe = if version >= 143 {
        Some(cursor.code("hover strafe", |c| match c {
            0 => Some(HoverStrafe::Off),
            1 => Some(HoverStrafe::Strafe),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 145: whether craft of one flight keep their distance.
    let craft_spacing = if version >= 145 {
        Some(cursor.code("craft spacing", |c| match c {
            0 => Some(CraftSpacing::Off),
            1 => Some(CraftSpacing::Kept),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 146: where lut1scn1's Boom groups stand.
    let trap_markers = if version >= 146 {
        Some(cursor.code("trap markers", |c| match c {
            0 => Some(TrapMarkers::Windows),
            1 => Some(TrapMarkers::Dos),
            2 => Some(TrapMarkers::DosFull),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 147: whether a pilot's MASC works.
    let masc = if version >= 147 {
        Some(cursor.code("MASC", |c| match c {
            0 => Some(Masc::Absent),
            1 => Some(Masc::Original),
            // From version 148 (a file of before never stores it).
            2 => Some(Masc::Online),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 149: whether a hired aerotech pilot flies.
    let hired_fighter = if version >= 149 {
        Some(cursor.code("hired fighter", |c| match c {
            0 => Some(HiredFighter::Absent),
            1 => Some(HiredFighter::Flown),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 150: what a hired fighter does while he has no order, and 4
    // more where he flies the fighter his record names.
    let (hired_conduct, hired_model) = if version >= 150 {
        let (conduct, model) = cursor.code("hired conduct", |c| {
            let conduct = match c % 4 {
                0 => HiredConduct::Escort,
                1 => HiredConduct::Defends,
                2 => HiredConduct::Direct,
                _ => HiredConduct::Evades,
            };
            match c / 4 {
                0 => Some((conduct, HiredModel::Stuka)),
                1 => Some((conduct, HiredModel::Own)),
                _ => None,
            }
        })?;
        (Some(conduct), Some(model))
    } else {
        (None, None)
    };
    // Version 151: whose rules have the leader's selector expanded.
    let leader_selector = if version >= 151 {
        Some(cursor.code("leader selector", |c| match c {
            0 => Some(LeaderSelector::WorldSlot),
            1 => Some(LeaderSelector::PlayersGroup),
            2 => Some(LeaderSelector::EveryGroup),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 152: whether a lost arrival is granted.
    let craft_arrivals = if version >= 152 {
        Some(cursor.code("craft arrivals", |c| match c {
            0 => Some(CraftArrivals::Awaited),
            1 => Some(CraftArrivals::Granted),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 153: what a fighter without its engines does.
    let engine_loss = if version >= 153 {
        Some(cursor.code("engine loss", |c| match c {
            0 => Some(EngineLoss::Hovers),
            1 => Some(EngineLoss::Crashes),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 154: where sol1's champions start.
    let arena_starts = if version >= 154 {
        Some(cursor.code("arena starts", |c| match c {
            0 => Some(ArenaStarts::Titanium),
            1 => Some(ArenaStarts::Dos),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 155: which chassis a Clan Jenner stands on.
    let clan_jenner = if version >= 155 {
        Some(cursor.code("clan jenner", |c| match c {
            0 => Some(ClanJenner::InnerSphere),
            1 => Some(ClanJenner::Iic),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 156: whether a scene without formations has the standard ones.
    let scene_formations = if version >= 156 {
        Some(cursor.code("scene formations", |c| match c {
            0 => Some(SceneFormations::Authored),
            1 => Some(SceneFormations::Standard),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 157: what an actor that gets nowhere does.
    let way_out = if version >= 157 {
        Some(cursor.code("way out", |c| match c {
            0 => Some(WayOut::Presses),
            1 => Some(WayOut::BacksOff),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 158: whether the held Mechs near one that is hit wake with it.
    let wake_together = if version >= 158 {
        Some(cursor.code("waking together", |c| match c {
            0 => Some(WakeTogether::Alone),
            1 => Some(WakeTogether::Together),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 159: how long a held Mech woken by an attack takes to start up.
    let quick_start = if version >= 159 {
        Some(cursor.code("quick start", |c| match c {
            0 => Some(QuickStart::Cold),
            1 => Some(QuickStart::Quick),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 160: whether a shot does less damage past its listed range.
    let range_falloff = if version >= 160 {
        Some(cursor.code("fall-off", |c| match c {
            0 => Some(RangeFalloff::Whole),
            1 => Some(RangeFalloff::Falls),
            _ => None,
        })?)
    } else {
        None
    };
    // Version 161: whether an AI pilot fires past his weapons' listed range
    // at who attacked him.
    let long_fire = if version >= 161 {
        Some(cursor.code("long fire", |c| match c {
            0 => Some(LongFire::Listed),
            1 => Some(LongFire::Long),
            _ => None,
        })?)
    } else {
        None
    };
    // A setting the version predates takes Classic's value when everything
    // the save does record is Classic's, and the default, Enhanced's,
    // otherwise. So no older save changes preset on loading. Each group
    // answers for itself, as the page's two presets do.
    let classic = (Rules {
        // 2.0 stored before version 40 is 1.0 (D7; [`take_corrections`]),
        // so a career otherwise Classic is Classic here too.
        durability_scale: durability_as_corrected(rules.durability_scale, version),
        ai_line_of_fire: line_of_fire.unwrap_or(AiLineOfFire::Ignored),
        wreck_clearance: wreck_clearance.unwrap_or(WreckClearance::Ignored),
        reticle_lock: reticle_lock.unwrap_or(ReticleLock::AfterValidation),
        flyer_contact: flyer_contact.unwrap_or(FlyerContact::Collides),
        missile_lock: missile_lock.unwrap_or(MissileLock::SelectedWeapon),
        // A Classic career saved at 18, 19 or 20 stored the original's lock
        // through anything as its column (see [`take_corrections`]): it is
        // still Classic when choosing the column a later setting takes.
        missile_sight: match missile_sight {
            Some(MissileSight::Ignored) if version < 21 => Rules::CLASSIC.missile_sight,
            stored => stored.unwrap_or(Rules::CLASSIC.missile_sight),
        },
        narc_beacon: narc_beacon.unwrap_or(Rules::CLASSIC.narc_beacon),
        missile_aim: missile_aim.unwrap_or(Rules::CLASSIC.missile_aim),
        disable_on_leg: disable_on_leg.unwrap_or(Rules::CLASSIC.disable_on_leg),
        relief_ai: relief_ai.unwrap_or(Rules::CLASSIC.relief_ai),
        // Classic's column played the hard pan before version 36 (the
        // owner's Q19 moved it to the soft law): a Classic career of then
        // is still Classic when choosing the column a later setting takes.
        sound_pan: classic_pan_of(rules.sound_pan, version),
        splash_centre,
        wreck_burn,
        ai_probe: ai_probe.unwrap_or(Rules::CLASSIC.ai_probe),
        path_repairs,
        difficulty: difficulty.unwrap_or(Rules::CLASSIC.difficulty),
        splash_sphere,
        actor_gravity,
        spa2_repairs,
        spawn_drop,
        manoeuvre_gate,
        ai_steering: ai_steering.unwrap_or(Rules::CLASSIC.ai_steering),
        // Both columns' repairs alone from 52 to 143 (`RULE` 144 closed
        // gra5's protect in both; [`take_corrections`]): a Classic career
        // of then is still Classic when choosing the column a later
        // setting takes.
        objective_repairs: closed_protect_of(objective_repairs, version)
            .unwrap_or(Rules::CLASSIC.objective_repairs),
        spawn_placement: spawn_placement.unwrap_or(Rules::CLASSIC.spawn_placement),
        obstacle_side,
        world_collision,
        ai_hold,
        ai_reach,
        splash_heat,
        // R12's rule stored before version 76, both columns' then, is the
        // fighters' start clear ([`take_corrections`]; R18d): a Classic
        // career of then is still Classic when choosing the column a later
        // setting takes.
        spawn_clear: match spawn_clear {
            SpawnClear::Geometry if version < 76 => SpawnClear::Fighters,
            stored => stored,
        },
        unbound_targets,
        // And the forecast stored before 66, both columns' then, is the
        // probe; it mattered once the columns' tanks parted at 79, which a
        // save before 66 takes from its column.
        jump_landing: match jump_landing {
            JumpLanding::Open if version < 66 => JumpLanding::Probed,
            stored => stored,
        },
        craft_climb,
        // The aerodynes stored before version 70, both columns' then, are
        // the clear ring ([`take_corrections`]): a Classic career of then is
        // still Classic when choosing the column a later setting takes.
        craft_patrol: match craft_patrol {
            CraftPatrol::Aerodynes if version < 70 => CraftPatrol::ClimbOut,
            // And the clear ring stored before 73, both columns' then, is
            // the climb out (R18b).
            CraftPatrol::Clear if version < 73 => CraftPatrol::ClimbOut,
            stored => stored,
        },
        craft_course,
        formation_frame,
        flamer_heat_cap,
        // Its fighting drive stored before version 75 and its armed drive at
        // four times before 79, both columns' then, are the column's
        // ([`take_corrections`]): a Classic career of then is still Classic
        // when choosing the column a later setting takes.
        tank_drive: tank_as_column(tank, version, Rules::CLASSIC).0,
        tank_armour: tank_as_column(tank, version, Rules::CLASSIC).1,
        held_wake,
        craft_defence,
        dependency_repairs,
        spa3_pace,
        craft_trail,
        player_attack,
        lbt_flee,
        debris_gravity,
        entry_flags,
        debris_roof,
        weapon_pace: weapon_pace.unwrap_or(WeaponPace::Recovered),
        roof_tiers: roof_tiers.unwrap_or(RoofTiers::Bare),
        cosmetic_draws: cosmetic_draws.unwrap_or(CosmeticDraws::Simulation),
        jump_lift: jump_lift.unwrap_or(JumpLift::Climb),
        walkoff_push: walkoff_push.unwrap_or(WalkOffPush::Recovered),
        missile_let_go: missile_let_go.unwrap_or(MissileLetGo::Crawl),
        torso_draw: torso_draw.unwrap_or(TorsoDraw::Drawn),
        thrown_muzzles: thrown_muzzles.unwrap_or(ThrownMuzzles::Destroyed),
        missing_muzzles: missing_muzzles.unwrap_or(MissingMuzzles::Borrowed),
        mek_join: mek_join.unwrap_or(MekJoin::Original),
        slope_pull: slope_pull.unwrap_or(SlopePull::Pulled),
        missile_lead: missile_lead.unwrap_or(MissileLead::Pursuit),
        splash_crowd: splash_crowd.unwrap_or(SplashCrowd::Shared),
        turned_boxes: turned_boxes.unwrap_or(TurnedBoxes::OwnFrame),
        shot_ground: shot_ground.unwrap_or(ShotGround::Plane),
        actor_ground: actor_ground.unwrap_or(ActorGround::Plane),
        chassis_roots: chassis_roots.unwrap_or(ChassisRoots::OnOrigin),
        state_entry: state_entry.unwrap_or(StateEntry::Recovered),
        sheet_floats: sheet_floats.unwrap_or(SheetFloats::SetDown),
        path_clearance: path_clearance.unwrap_or(PathClearance::Held),
        actor_rest: actor_rest.unwrap_or(ActorRest::Before),
        missile_agility: missile_agility.unwrap_or(MissileAgility::Recovered),
        anti_missile: anti_missile.unwrap_or(AntiMissile::Recovered),
        slender_boxes: slender_boxes.unwrap_or(SlenderBoxes::Drawn),
        path_ground: path_ground.unwrap_or(PathGround::Authored),
        lead_rise: lead_rise.unwrap_or(LeadRise::Level),
        path_keep_off: path_keep_off.unwrap_or(PathKeepOff::Beside),
        stripped_wreck: stripped_wreck.unwrap_or(StrippedWreck::NoTarget),
        // Classic's column tilted by the target's own pitch from 118 to 126
        // and left a craft where its task ended from 121 to 127 (`RULE` 127
        // and 128 moved both; [`take_corrections`]): a Classic career of
        // then is still Classic when choosing the column a later setting
        // takes.
        ai_lead: classic_tilt_of(ai_lead, version).unwrap_or(Rules::CLASSIC.ai_lead),
        ai_group_fire: ai_group_fire.unwrap_or(AiGroupFire::Group),
        sealed_boxes: sealed_boxes.unwrap_or(SealedBoxes::Drawn),
        landing: classic_landing_of(landing, version).unwrap_or(Rules::CLASSIC.landing),
        sealed_floor: sealed_floor.unwrap_or(SealedFloor::Lowered),
        open_boxes: open_boxes.unwrap_or(OpenBoxes::Drawn),
        // Both columns reversed at once from 124 to 129 (`RULE` 130 moved
        // both; [`take_corrections`]).
        ai_backoff: backoff_of(ai_backoff, version).unwrap_or(Rules::CLASSIC.ai_backoff),
        ai_standoff: ai_standoff.unwrap_or(AiStandoff::Record),
        craft_routes: craft_routes.unwrap_or(CraftRoutes::Straight),
        // Classic's column swept from 129 to 132 (`RULE` 133 moved it to
        // one cursor, 134 to the toggle; [`take_corrections`]).
        group_keys: classic_group_keys_of(group_keys, version).unwrap_or(Rules::CLASSIC.group_keys),
        open_floor: open_floor.unwrap_or(OpenFloor::Lowered),
        open_probe: open_probe.unwrap_or(OpenProbe::Boxed),
        bot_react: bot_react.unwrap_or(BotReact::Pilot),
        machine_gun_rounds: machine_gun_rounds.unwrap_or(Rules::CLASSIC.machine_gun_rounds),
        target_aim: target_aim.unwrap_or(Rules::CLASSIC.target_aim),
        hover_strafe: hover_strafe.unwrap_or(Rules::CLASSIC.hover_strafe),
        craft_spacing: craft_spacing.unwrap_or(Rules::CLASSIC.craft_spacing),
        trap_markers: trap_markers.unwrap_or(Rules::CLASSIC.trap_markers),
        masc: masc.unwrap_or(Rules::CLASSIC.masc),
        hired_fighter: hired_fighter.unwrap_or(Rules::CLASSIC.hired_fighter),
        hired_conduct: hired_conduct.unwrap_or(Rules::CLASSIC.hired_conduct),
        hired_model: hired_model.unwrap_or(Rules::CLASSIC.hired_model),
        leader_selector: leader_selector.unwrap_or(Rules::CLASSIC.leader_selector),
        craft_arrivals: craft_arrivals.unwrap_or(Rules::CLASSIC.craft_arrivals),
        engine_loss: engine_loss.unwrap_or(Rules::CLASSIC.engine_loss),
        arena_starts: arena_starts.unwrap_or(Rules::CLASSIC.arena_starts),
        clan_jenner: clan_jenner.unwrap_or(Rules::CLASSIC.clan_jenner),
        scene_formations: scene_formations.unwrap_or(Rules::CLASSIC.scene_formations),
        way_out: way_out.unwrap_or(Rules::CLASSIC.way_out),
        wake_together: wake_together.unwrap_or(Rules::CLASSIC.wake_together),
        quick_start: quick_start.unwrap_or(Rules::CLASSIC.quick_start),
        range_falloff: range_falloff.unwrap_or(Rules::CLASSIC.range_falloff),
        long_fire: long_fire.unwrap_or(Rules::CLASSIC.long_fire),
        ..rules
    }) == Rules::CLASSIC;
    let column = if classic {
        Rules::CLASSIC
    } else {
        Rules::ENHANCED
    };
    let rules = Rules {
        ai_line_of_fire: line_of_fire.unwrap_or(column.ai_line_of_fire),
        wreck_clearance: wreck_clearance.unwrap_or(column.wreck_clearance),
        reticle_lock: reticle_lock.unwrap_or(column.reticle_lock),
        flyer_contact: flyer_contact.unwrap_or(column.flyer_contact),
        missile_lock: missile_lock.unwrap_or(column.missile_lock),
        missile_sight: missile_sight.unwrap_or(column.missile_sight),
        narc_beacon: narc_beacon.unwrap_or(column.narc_beacon),
        hull_alignment,
        nuke_markers,
        wreck_parts,
        missile_aim: missile_aim.unwrap_or(column.missile_aim),
        empty_sections,
        disable_on_leg: disable_on_leg.unwrap_or(column.disable_on_leg),
        relief_ai: relief_ai.unwrap_or(column.relief_ai),
        pair_frame,
        flyer_class,
        head_throw,
        structure_footing,
        flyer_wrecks,
        walk_off,
        buz1_mesa,
        splash_centre,
        wreck_burn,
        ai_probe: ai_probe.unwrap_or(column.ai_probe),
        path_repairs,
        difficulty: difficulty.unwrap_or(column.difficulty),
        splash_sphere,
        actor_gravity,
        spa2_repairs,
        spawn_drop,
        manoeuvre_gate,
        ai_steering: ai_steering.unwrap_or(column.ai_steering),
        objective_repairs: objective_repairs.unwrap_or(column.objective_repairs),
        spawn_placement: spawn_placement.unwrap_or(column.spawn_placement),
        obstacle_side,
        world_collision,
        ai_hold,
        ai_reach,
        splash_heat,
        spawn_clear,
        unbound_targets,
        jump_landing,
        craft_climb,
        craft_patrol,
        craft_course,
        formation_frame,
        flamer_heat_cap,
        tank_drive: tank.map_or(column.tank_drive, |t| t.0),
        tank_armour: tank.map_or(column.tank_armour, |t| t.1),
        held_wake,
        craft_defence,
        dependency_repairs,
        spa3_pace,
        craft_trail,
        player_attack,
        lbt_flee,
        debris_gravity,
        entry_flags,
        debris_roof,
        weapon_pace: weapon_pace.unwrap_or(column.weapon_pace),
        roof_tiers: roof_tiers.unwrap_or(column.roof_tiers),
        cosmetic_draws: cosmetic_draws.unwrap_or(CosmeticDraws::Simulation),
        jump_lift: jump_lift.unwrap_or(JumpLift::Climb),
        walkoff_push: walkoff_push.unwrap_or(column.walkoff_push),
        missile_let_go: missile_let_go.unwrap_or(column.missile_let_go),
        torso_draw: torso_draw.unwrap_or(TorsoDraw::Drawn),
        thrown_muzzles: thrown_muzzles.unwrap_or(ThrownMuzzles::Destroyed),
        missing_muzzles: missing_muzzles.unwrap_or(MissingMuzzles::Borrowed),
        mek_join: mek_join.unwrap_or(MekJoin::Original),
        slope_pull: slope_pull.unwrap_or(SlopePull::Pulled),
        missile_lead: missile_lead.unwrap_or(column.missile_lead),
        splash_crowd: splash_crowd.unwrap_or(column.splash_crowd),
        turned_boxes: turned_boxes.unwrap_or(column.turned_boxes),
        shot_ground: shot_ground.unwrap_or(column.shot_ground),
        actor_ground: actor_ground.unwrap_or(column.actor_ground),
        chassis_roots: chassis_roots.unwrap_or(column.chassis_roots),
        state_entry: state_entry.unwrap_or(column.state_entry),
        sheet_floats: sheet_floats.unwrap_or(column.sheet_floats),
        path_clearance: path_clearance.unwrap_or(column.path_clearance),
        actor_rest: actor_rest.unwrap_or(column.actor_rest),
        missile_agility: missile_agility.unwrap_or(column.missile_agility),
        anti_missile: anti_missile.unwrap_or(column.anti_missile),
        slender_boxes: slender_boxes.unwrap_or(column.slender_boxes),
        path_ground: path_ground.unwrap_or(column.path_ground),
        lead_rise: lead_rise.unwrap_or(column.lead_rise),
        path_keep_off: path_keep_off.unwrap_or(column.path_keep_off),
        stripped_wreck: stripped_wreck.unwrap_or(column.stripped_wreck),
        ai_lead: ai_lead.unwrap_or(column.ai_lead),
        ai_group_fire: ai_group_fire.unwrap_or(column.ai_group_fire),
        sealed_boxes: sealed_boxes.unwrap_or(column.sealed_boxes),
        landing: landing.unwrap_or(column.landing),
        sealed_floor: sealed_floor.unwrap_or(column.sealed_floor),
        open_boxes: open_boxes.unwrap_or(column.open_boxes),
        ai_backoff: ai_backoff.unwrap_or(column.ai_backoff),
        ai_standoff: ai_standoff.unwrap_or(column.ai_standoff),
        craft_routes: craft_routes.unwrap_or(column.craft_routes),
        group_keys: group_keys.unwrap_or(column.group_keys),
        open_floor: open_floor.unwrap_or(column.open_floor),
        open_probe: open_probe.unwrap_or(column.open_probe),
        bot_react: bot_react.unwrap_or(column.bot_react),
        machine_gun_rounds: machine_gun_rounds.unwrap_or(column.machine_gun_rounds),
        target_aim: target_aim.unwrap_or(column.target_aim),
        hover_strafe: hover_strafe.unwrap_or(column.hover_strafe),
        craft_spacing: craft_spacing.unwrap_or(column.craft_spacing),
        trap_markers: trap_markers.unwrap_or(column.trap_markers),
        masc: masc.unwrap_or(column.masc),
        hired_fighter: hired_fighter.unwrap_or(column.hired_fighter),
        hired_conduct: hired_conduct.unwrap_or(column.hired_conduct),
        hired_model: hired_model.unwrap_or(column.hired_model),
        leader_selector: leader_selector.unwrap_or(column.leader_selector),
        craft_arrivals: craft_arrivals.unwrap_or(column.craft_arrivals),
        engine_loss: engine_loss.unwrap_or(column.engine_loss),
        arena_starts: arena_starts.unwrap_or(column.arena_starts),
        clan_jenner: clan_jenner.unwrap_or(column.clan_jenner),
        scene_formations: scene_formations.unwrap_or(column.scene_formations),
        way_out: way_out.unwrap_or(column.way_out),
        wake_together: wake_together.unwrap_or(column.wake_together),
        quick_start: quick_start.unwrap_or(column.quick_start),
        range_falloff: range_falloff.unwrap_or(column.range_falloff),
        long_fire: long_fire.unwrap_or(column.long_fire),
        ..rules
    };
    let as_classic = Presentation {
        death_card: death_card.unwrap_or(DeathCard::Fixed),
        corner_marks: corner_marks.unwrap_or(CornerMarks::Kept),
        mech_models: mech_models.unwrap_or(MechModels::Archive),
        view_pitch: view_pitch.unwrap_or(ViewPitch::Level),
        hud: hud.unwrap_or(HudStyle::Original),
        world_fan: world_fan.unwrap_or(WorldFan::Original),
        light_law: light_law.unwrap_or(LightLaw::Box),
        effect_cards: effect_cards.unwrap_or(EffectCards::Recovered),
        sky: sky.unwrap_or(SkyStyle::Original),
        falls: falls.unwrap_or(Falls::Recovered),
        rotor: rotor.unwrap_or(Rotor::Flipbook),
        thermal: thermal.unwrap_or(Thermal::Whole),
        soundtrack: soundtrack.unwrap_or(Soundtrack::Originals),
        music_loop: music_loop.unwrap_or(MusicLoop::Disc),
        mech_gait: mech_gait.unwrap_or(MechGait::Recovered),
        ..presentation
    };
    // **The death card is not the look's era** (ADR 0039, round nine):
    // Classic's column turned it to the eye then, and a Classic career
    // saved before recorded the fixed card, its column of then.
    let classic_column = |look: Presentation| {
        Presentation {
            death_card: Presentation::CLASSIC.death_card,
            ..look
        } == Presentation::CLASSIC
    };
    // Before version 22 Classic's column was the uncorrected one, which is
    // what a Classic career of then recorded.
    let classic = classic_column(as_classic)
        || (version < CLASSIC_CORRECTED_VERSION && as_classic == Presentation::CLASSIC_UNCORRECTED);
    let column = if classic {
        Presentation::CLASSIC
    } else {
        Presentation::ENHANCED
    };
    // **The sky follows the look's column**, the music set aside as
    // `Presentation::look_preset` sets it aside: a Classic career that plays
    // the remade set keeps the original's sky.
    let sky_column = {
        let look = Presentation {
            soundtrack: Presentation::CLASSIC.soundtrack,
            music_loop: Presentation::CLASSIC.music_loop,
            ..as_classic
        };
        if classic
            || classic_column(look)
            || (version < CLASSIC_CORRECTED_VERSION && look == Presentation::CLASSIC_UNCORRECTED)
        {
            Presentation::CLASSIC.sky
        } else {
            Presentation::ENHANCED.sky
        }
    };
    // **The falls follow the look's column** likewise (W7), the sky set
    // aside with the music: a Classic career that chose another sky still
    // takes the recovered falls, Classic's correction.
    let falls_column = {
        let look = Presentation {
            soundtrack: Presentation::CLASSIC.soundtrack,
            music_loop: Presentation::CLASSIC.music_loop,
            sky: Presentation::CLASSIC.sky,
            ..as_classic
        };
        if classic
            || classic_column(look)
            || (version < CLASSIC_CORRECTED_VERSION && look == Presentation::CLASSIC_UNCORRECTED)
        {
            Presentation::CLASSIC.falls
        } else {
            Presentation::ENHANCED.falls
        }
    };
    // **The rotor follows the look's column** likewise (V11), the sky and
    // the falls set aside with the music: a Classic career that chose
    // another sky or falls still takes the 8-bit build's blur.
    let rotor_column = {
        let look = Presentation {
            soundtrack: Presentation::CLASSIC.soundtrack,
            music_loop: Presentation::CLASSIC.music_loop,
            sky: Presentation::CLASSIC.sky,
            falls: Presentation::CLASSIC.falls,
            ..as_classic
        };
        if classic
            || classic_column(look)
            || (version < CLASSIC_CORRECTED_VERSION && look == Presentation::CLASSIC_UNCORRECTED)
        {
            Presentation::CLASSIC.rotor
        } else {
            Presentation::ENHANCED.rotor
        }
    };
    // **The thermal view follows the look's column** likewise (B12), the
    // sky, the falls and the rotor set aside with the music.
    let thermal_column = {
        let look = Presentation {
            soundtrack: Presentation::CLASSIC.soundtrack,
            music_loop: Presentation::CLASSIC.music_loop,
            sky: Presentation::CLASSIC.sky,
            falls: Presentation::CLASSIC.falls,
            rotor: Presentation::CLASSIC.rotor,
            ..as_classic
        };
        if classic
            || classic_column(look)
            || (version < CLASSIC_CORRECTED_VERSION && look == Presentation::CLASSIC_UNCORRECTED)
        {
            Presentation::CLASSIC.thermal
        } else {
            Presentation::ENHANCED.thermal
        }
    };
    // **The legs follow the look's column** (version 83), the music, sky,
    // falls, rotor and thermal set aside as each is: a Classic career that
    // took one of those keeps the original's walk cycle.
    let gait_column = {
        let look = Presentation {
            soundtrack: Presentation::CLASSIC.soundtrack,
            music_loop: Presentation::CLASSIC.music_loop,
            sky: Presentation::CLASSIC.sky,
            falls: Presentation::CLASSIC.falls,
            rotor: Presentation::CLASSIC.rotor,
            thermal: Presentation::CLASSIC.thermal,
            ..as_classic
        };
        let uncorrected = Presentation {
            soundtrack: Presentation::CLASSIC.soundtrack,
            music_loop: Presentation::CLASSIC.music_loop,
            ..Presentation::CLASSIC_UNCORRECTED
        };
        if classic
            || classic_column(look)
            || (version < CLASSIC_CORRECTED_VERSION && look == uncorrected)
        {
            Presentation::CLASSIC.mech_gait
        } else {
            Presentation::ENHANCED.mech_gait
        }
    };
    let presentation = Presentation {
        death_card: death_card.unwrap_or(column.death_card),
        corner_marks: corner_marks.unwrap_or(column.corner_marks),
        mech_models: mech_models.unwrap_or(column.mech_models),
        view_pitch: view_pitch.unwrap_or(column.view_pitch),
        hud: hud.unwrap_or(column.hud),
        world_fan: world_fan.unwrap_or(column.world_fan),
        light_law: light_law.unwrap_or(column.light_law),
        effect_cards: effect_cards.unwrap_or(column.effect_cards),
        sky: sky.unwrap_or(sky_column),
        falls: falls.unwrap_or(falls_column),
        rotor: rotor.unwrap_or(rotor_column),
        thermal: thermal.unwrap_or(thermal_column),
        soundtrack: soundtrack.unwrap_or(column.soundtrack),
        music_loop: music_loop.unwrap_or(column.music_loop),
        mech_gait: mech_gait.unwrap_or(gait_column),
        ..presentation
    };
    Ok(Ruleset {
        rules,
        presentation,
    })
}

/// **A career's ruleset with Classic's corrections**: one saved before
/// [`CLASSIC_CORRECTED_VERSION`] whose presentation is Classic's column of
/// then (its soundtrack and loop aside, as [`Presentation::look_preset`]
/// sets them aside) was played Classic, and Classic now takes the owner's
/// three corrections (2026-10-14), so it loads with them, its music as it
/// was. Any other presentation, Custom included, keeps what it recorded; so
/// does a save of the current version, whose column was the corrected one
/// when it was written. **It takes round nine's correction too**, the death
/// card turned to the eye (ADR 0039): Classic's column now. A Classic
/// career saved from version 22 on keeps the fixed card it recorded, as
/// moving it needs a version to tell its column of then from a chosen card.
fn corrected_classic(ruleset: Ruleset, version: u16) -> Ruleset {
    let before = Presentation::CLASSIC_UNCORRECTED;
    let presentation = ruleset.presentation;
    // The death card aside: one saved before version 6 stored none and takes
    // Classic's column, the turned card, at the read.
    let classic_look = Presentation {
        soundtrack: before.soundtrack,
        music_loop: before.music_loop,
        death_card: before.death_card,
        ..presentation
    } == before;
    if version < CLASSIC_CORRECTED_VERSION && classic_look {
        let corrected = Presentation::CLASSIC;
        Ruleset {
            presentation: Presentation {
                texture_filter: corrected.texture_filter,
                damage_shade: corrected.damage_shade,
                effect_depth: corrected.effect_depth,
                death_card: corrected.death_card,
                ..presentation
            },
            ..ruleset
        }
    } else {
        ruleset
    }
}

fn read_career(cursor: &mut Cursor<'_>) -> Result<Career, SaveError> {
    let mode = cursor.code("mode", |c| Mode::from_shell_mode(i32::from(c)))?;
    let slot_name = cursor.str("slot name")?;
    let unit_name = cursor.str("unit name")?;
    let balance = cursor.i32("balance")?;
    let identifier_counter = cursor.i32("identifier counter")?;
    let expense_rates = ExpenseRates {
        per_mech_a: cursor.i32("per-Mech rate A")?,
        per_mech_b: cursor.i32("per-Mech rate B")?,
        flat_a: cursor.i32("flat rate A")?,
        flat_b: cursor.i32("flat rate B")?,
        flat_c: cursor.i32("flat rate C")?,
    };
    let roster_size_limit = cursor.i32("roster size limit")?;
    let mut named_scenario_completion = [false; NAMED_SCENARIOS];
    for done in &mut named_scenario_completion {
        *done = cursor.bool("named-scenario completion")?;
    }
    let free_play_unlocked = cursor.bool("free play")?;
    let terminated = cursor.bool("terminated")?;
    Ok(Career {
        records: Default::default(),
        deployment: Default::default(),
        crest: None,
        liveries: Default::default(),
        mech_names: Default::default(),
        coop: Default::default(),
        calendar: None,
        pending_salvage: Vec::new(),
        mode,
        slot_name,
        unit_name,
        balance,
        identifier_counter,
        expense_rates,
        roster_size_limit,
        hangar: Vec::new(),
        crew: Vec::new(),
        support: Vec::new(),
        inventory: Vec::new(),
        named_scenario_completion,
        free_play_unlocked,
        terminated,
    })
}

/// **A launch from [`encode_launch`]'s bytes**, refused by name where they
/// run out or a field is out of its range, as a save's chunk is.
pub fn decode_launch(bytes: &[u8]) -> Result<crate::career::Launch, SaveError> {
    let mut cursor = Cursor {
        chunk: "launch",
        bytes,
        at: 0,
    };
    let version = cursor.version(LAUNCH_VERSION)?;
    let rules = cursor.version(READABLE_RULESET_VERSION)?;
    let ruleset = read_ruleset(&mut cursor, rules)?;
    let scene = cursor.str("scene")?;
    let star_index = cursor.i32("star index")?;
    let slot_of = |cursor: &mut Cursor<'_>| {
        let mut slot = read_slot(cursor)?;
        if version >= 2 {
            slot.mech.group_fire = fire_modes_of(cursor.u8("fire modes")?)
                .ok_or_else(|| cursor.invalid("fire modes"))?;
        }
        if version >= 3 {
            slot.mech.weapon_sets = read_weapon_sets(cursor)?;
        }
        if version >= 5 {
            slot.mech.damaged_parts = read_damaged_parts(cursor)?;
        }
        Ok::<_, SaveError>(slot)
    };
    let player = slot_of(&mut cursor)?;
    let count = cursor.u32("lance count")?;
    let mut lance = Vec::new();
    for _ in 0..count {
        lance.push(slot_of(&mut cursor)?);
    }
    let aerotech = if version == 4 || (version >= 5 && cursor.bool("aerotech")?) {
        Some(slot_of(&mut cursor)?)
    } else {
        None
    };
    let generated = if cursor.bool("generated")? {
        let seed = cursor.u32("contract seed")?;
        let year = cursor.i32("contract year")?;
        let faction = cursor.str("contract faction")?;
        let briefing = cursor.str("contract briefing")?;
        let count = cursor.u32("contract resources")?;
        let mut resources = std::collections::BTreeMap::new();
        for _ in 0..count {
            let name = cursor.str("resource name")?;
            let bytes = read_blob(&mut cursor, "resource bytes")?;
            resources.insert(name, bytes);
        }
        Some(crate::random_contract::Generated {
            seed,
            year,
            faction,
            briefing,
            resources,
        })
    } else {
        None
    };
    let crest = if cursor.bool("crest")? {
        Some(crate::crest::CompanyCrest {
            rgba: read_blob(&mut cursor, "crest")?,
        })
    } else {
        None
    };
    Ok(crate::career::Launch {
        generated,
        crest,
        scene,
        player,
        lance,
        aerotech,
        star_index,
        ruleset,
    })
}

fn read_slot(cursor: &mut Cursor<'_>) -> Result<crate::career::LanceSlot, SaveError> {
    let mut mech = read_mech(cursor)?;
    // `write_mech` ends with the repair levels, which the record's reader
    // takes after `read_mech` (its versions 2 and on).
    if cursor.bool("repair target present")? {
        let mut levels = [[0; 3]; 8];
        for section in &mut levels {
            for value in section {
                *value = cursor.i32("repair target")?;
            }
        }
        mech.repair_levels = Some(levels);
    }
    let person = cursor.option_i32("pilot")?;
    let person_name = cursor.str("pilot name")?;
    let mut attributes = [0i16; ATTRIBUTE_SLOTS];
    for attribute in &mut attributes {
        *attribute = cursor.i16("attribute")?;
    }
    let livery = if cursor.bool("livery")? {
        let scheme = cursor.str("livery scheme")?;
        let number = cursor.u8("livery number")?;
        let coating = cursor.option_str("livery coating")?;
        Some((scheme, number, coating))
    } else {
        None
    };
    Ok(crate::career::LanceSlot {
        mech,
        person,
        person_name,
        attributes,
        livery,
    })
}

fn read_blob(cursor: &mut Cursor<'_>, field: &'static str) -> Result<Vec<u8>, SaveError> {
    let length = cursor.u32(field)? as usize;
    Ok(cursor.take(length, field)?.to_vec())
}

fn read_mech(cursor: &mut Cursor<'_>) -> Result<Mech, SaveError> {
    let identity = cursor.option_i32("identity")?;
    let chassis_key = cursor.str("chassis key")?;
    let designation = cursor.str("designation")?;
    let era_year = cursor.i32("era year")?;
    let technology_base = cursor.i32("technology base")?;
    let assigned_crew = cursor.option_i32("assigned crew")?;
    let pending_change = cursor.bool("pending change")?;
    let tonnage = cursor.i32("tonnage")?;
    let movement = cursor.i32("movement")?;
    let jump = cursor.i32("jump")?;
    let base_cooling = cursor.i32("base cooling")?;
    let weapon_count = cursor.u32("weapon count")?;
    let ammunition_count = cursor.u32("ammunition count")?;
    let piece_count = cursor.u8("piece count")?;
    let mut pieces = Vec::new();
    for _ in 0..piece_count {
        let armor = cursor.i32("piece armour")?;
        let rear_armor = cursor.i32("piece rear armour")?;
        let internal = cursor.i32("piece internal")?;
        let mut critical_slots = [0u16; 12];
        for slot in &mut critical_slots {
            *slot = cursor.u16("critical slot")?;
        }
        let critical_slot_count = cursor.i16("critical slot count")?;
        let location_metadata = cursor.u16("location metadata")?;
        pieces.push(MekPiece {
            armor,
            rear_armor,
            internal,
            critical_slots,
            critical_slot_count,
            location_metadata,
        });
    }
    let weapons_len = cursor.u16("weapon records")?;
    let mut weapons = Vec::new();
    for _ in 0..weapons_len {
        weapons.push(MekWeapon {
            equipment_code: cursor.u32("weapon equipment code")?,
            weapon_class: cursor.u32("weapon class")?,
            instance: cursor.u32("weapon instance")?,
            mount_metadata: cursor.u32("weapon mount metadata")?,
        });
    }
    let bins_len = cursor.u16("ammunition records")?;
    let mut ammunition = Vec::new();
    for _ in 0..bins_len {
        ammunition.push(MekAmmunition {
            ammunition_code: cursor.u32("ammunition code")?,
            weapon_code: cursor.u32("ammunition weapon code")?,
        });
    }
    let display_name = cursor.str("display name")?;
    let mut trailer_unknown = [0i32; 5];
    for word in &mut trailer_unknown {
        *word = cursor.i32("trailer")?;
    }
    let trailing_bytes = cursor.u32("trailing bytes")? as usize;
    Ok(Mech {
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
        identity,
        chassis_key,
        designation,
        era_year,
        technology_base,
        assigned_crew,
        pending_change,
        lab_committed: false,
        config: MekConfig {
            tonnage,
            movement,
            jump,
            base_cooling,
            weapon_count,
            ammunition_count,
            pieces,
            weapons,
            ammunition,
            display_name,
            trailer_unknown,
            trailing_bytes,
        },
    })
}

fn read_attributes(cursor: &mut Cursor<'_>) -> Result<[i16; ATTRIBUTE_SLOTS], SaveError> {
    let mut attributes = [0i16; ATTRIBUTE_SLOTS];
    for slot in &mut attributes {
        *slot = cursor.i16("attribute")?;
    }
    Ok(attributes)
}

fn read_person(cursor: &mut Cursor<'_>) -> Result<Person, SaveError> {
    Ok(Person {
        resource: cursor.option_str("resource")?,
        name: cursor.str("name")?,
        identity: cursor.option_i32("identity")?,
        assigned_mech: cursor.option_i32("assigned Mech")?,
        attributes: read_attributes(cursor)?,
        salary: cursor.i32("salary")?,
        text_a: cursor.str("text A")?,
        text_b: cursor.str("text B")?,
        biography: cursor.str("biography")?,
        is_player: cursor.bool("player marker")?,
    })
}

fn read_support(cursor: &mut Cursor<'_>) -> Result<Support, SaveError> {
    Ok(Support {
        resource: cursor.option_str("resource")?,
        name: cursor.str("name")?,
        identity: cursor.option_i32("identity")?,
        salary: cursor.i32("salary")?,
        selected: cursor.bool("selected")?,
        attributes: read_attributes(cursor)?,
        text: cursor.str("text")?,
        chassis_key: cursor.str("chassis key")?,
        removal: cursor.bool("removal")?,
        biography: cursor.str("biography")?,
    })
}

fn read_item(cursor: &mut Cursor<'_>) -> Result<Item, SaveError> {
    Ok(Item {
        class: cursor.code("class", ItemClass::from_code)?,
        catalog_index: cursor.i32("catalog index")?,
        value: cursor.i32("value")?,
        installed: cursor.option_i32("installed handle")?,
        damaged: cursor.bool("damaged")?,
    })
}

fn read_contract(cursor: &mut Cursor<'_>) -> Result<Contract, SaveError> {
    let definition = cursor.str("definition")?;
    let campaign_year = cursor.i32("campaign year")?;
    let header_scalar = cursor.i32("header scalar")?;
    let award_a = cursor.i32("award A")?;
    let award_b = cursor.i32("award B")?;
    let objective_rates = [
        cursor.i32("objective rate 1")?,
        cursor.i32("objective rate 2")?,
        cursor.i32("objective rate 4")?,
    ];
    let expense_period_multiplier = cursor.i32("expense period multiplier")?;
    let campaign_type_selector = cursor.i32("campaign type selector")?;
    let scenario = cursor.str("scenario")?;
    let mut presentation_names: [String; 6] = Default::default();
    for name in &mut presentation_names {
        *name = cursor.str("presentation name")?;
    }
    let mut lists = [Vec::new(), Vec::new()];
    for list in &mut lists {
        let count = cursor.u8("successor count")?;
        for _ in 0..count {
            list.push(cursor.str("successor")?);
        }
    }
    let [success_successors, failure_successors] = lists;
    let news_text = cursor.str("news text")?;
    let body_text = cursor.str("body text")?;
    let offer_count = cursor.u32("offer count")?;
    let mut offers = Vec::new();
    for _ in 0..offer_count {
        offers.push(Offer {
            generated: None,
            generation_error: None,
            definition: cursor.str("offer")?,
            faction: cursor.str("offer faction")?,
            random: cursor.bool("offer random")?,
            launchable: cursor.bool("offer launchable")?,
        });
    }
    let chosen = cursor.bool("chosen offer")?;
    let chosen_index = cursor.u32("chosen offer")? as usize;
    let chosen_offer = if chosen {
        if chosen_index >= offers.len() {
            return Err(cursor.invalid("chosen offer"));
        }
        Some(chosen_index)
    } else {
        None
    };
    let board_open = cursor.bool("board open")?;
    let mission_pending = cursor.bool("mission pending")?;
    let last_mission_success = cursor.bool("last mission success")?;
    Ok(Contract {
        generated: None,
        definition,
        campaign_year,
        header_scalar,
        award_a,
        award_b,
        objective_rates,
        expense_period_multiplier,
        campaign_type_selector,
        scenario,
        presentation_names,
        success_successors,
        failure_successors,
        news_text,
        body_text,
        offered: Offered::default(),
        offers,
        chosen_offer,
        board_open,
        mission_pending,
        last_mission_success,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::LanceSlot;

    fn config(name: &str) -> MekConfig {
        let mut pieces = Vec::new();
        for index in 0..8u16 {
            let mut critical_slots = [0u16; 12];
            critical_slots[0] = 3500 + index;
            pieces.push(MekPiece {
                armor: 20 + i32::from(index),
                rear_armor: if (1..=3).contains(&index) { 6 } else { -1 },
                internal: 10,
                critical_slots,
                critical_slot_count: if index == 0 || index >= 6 { 6 } else { 12 },
                location_metadata: index,
            });
        }
        MekConfig {
            tonnage: 75,
            movement: 5,
            jump: 0,
            base_cooling: 10,
            weapon_count: 2,
            ammunition_count: 1,
            pieces,
            weapons: vec![
                MekWeapon {
                    equipment_code: 3501,
                    weapon_class: 35,
                    instance: 1,
                    mount_metadata: 0x100,
                },
                MekWeapon {
                    equipment_code: 4801,
                    weapon_class: 48,
                    instance: 1,
                    mount_metadata: 0,
                },
            ],
            ammunition: vec![MekAmmunition {
                ammunition_code: 4901,
                weapon_code: 4801,
            }],
            display_name: name.to_owned(),
            trailer_unknown: [1, 2, 3, 4, 5],
            trailing_bytes: 8,
        }
    }

    fn mech(identity: Option<i32>, key: &str) -> Mech {
        Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity,
            chassis_key: key.to_owned(),
            designation: format!("{key} designation"),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: identity.map(|_| 0),
            pending_change: false,
            lab_committed: false,
            config: config(key),
        }
    }

    fn person(name: &str, identity: Option<i32>) -> Person {
        Person {
            resource: Some(format!("{name}_res")),
            name: name.to_owned(),
            identity,
            assigned_mech: None,
            attributes: [2, 300, 500, 500, 3, 0, 4, 4],
            salary: 1_000,
            text_a: "a".to_owned(),
            text_b: "b".to_owned(),
            biography: "A biography\nwith two lines.".to_owned(),
            is_player: false,
        }
    }

    fn support(identity: Option<i32>) -> Support {
        Support {
            resource: None,
            name: "tech".to_owned(),
            identity,
            salary: 400,
            selected: true,
            attributes: [-1; 8],
            text: "t".to_owned(),
            chassis_key: "tbr00".to_owned(),
            removal: false,
            biography: String::new(),
        }
    }

    fn item(class: ItemClass, index: i32, damaged: bool) -> Item {
        Item {
            class,
            catalog_index: index,
            value: 12_345 * (index + 1),
            installed: (index % 2 == 0).then_some(7),
            damaged,
        }
    }

    /// A career a few contracts in, with every collection populated in
    /// both halves and a contract with its texts and offers.
    pub(super) fn fixture() -> SaveFile {
        let mut career = Career::new(
            Mode::MercenaryCommander,
            "Slot 1",
            "Grey Wolves",
            "Natasha",
            1_000_000,
        );
        career.balance = -8_388_500;
        let identity = career.allocate_identity();
        career.hangar.push(mech(Some(identity), "tbr00std"));
        let identity = career.allocate_identity();
        career.hangar.push(mech(Some(identity), "crb00std"));
        let identity = career.allocate_identity();
        career.crew.push(person("Dead-Eye", Some(identity)));
        let identity = career.allocate_identity();
        career.support.push(support(Some(identity)));
        career.inventory.push(item(ItemClass::Weapon, 0, false));
        career.inventory.push(item(ItemClass::Ammunition, 1, false));
        career.inventory.push(item(ItemClass::Equipment, 2, true));
        career.named_scenario_completion[3] = true;
        career.roster_size_limit = 4;
        let contract = Contract {
            generated: None,
            definition: "camp01".to_owned(),
            campaign_year: 3050,
            header_scalar: 7,
            award_a: 250_000,
            award_b: 50_000,
            objective_rates: [10_000, 20_000, 40_000],
            expense_period_multiplier: 3,
            campaign_type_selector: 1,
            scenario: "bet1scn1".to_owned(),
            presentation_names: [
                "p0".to_owned(),
                "p1".to_owned(),
                "p2".to_owned(),
                String::new(),
                "p3".to_owned(),
                "p5".to_owned(),
            ],
            success_successors: vec!["camp02".to_owned(), "camp03".to_owned()],
            failure_successors: vec!["camp01".to_owned()],
            news_text: "News of the week.".to_owned(),
            body_text: "The contract's body text.".to_owned(),
            offered: Offered {
                mechs: vec![mech(None, "atl00std")],
                crew: vec![person("Rookie", None)],
                support: vec![support(None)],
                items: vec![item(ItemClass::Weapon, 5, false)],
            },
            offers: vec![
                Offer {
                    generated: None,
                    generation_error: None,
                    definition: "camp02".to_owned(),
                    faction: "FEDCOM".to_owned(),
                    random: false,
                    launchable: true,
                },
                Offer {
                    generated: None,
                    generation_error: None,
                    definition: "RAN1cam1".to_owned(),
                    faction: String::new(),
                    random: true,
                    launchable: false,
                },
            ],
            chosen_offer: Some(1),
            board_open: false,
            mission_pending: false,
            last_mission_success: true,
        };
        let mut ruleset = Ruleset::ENHANCED;
        ruleset.rules.durability_scale = 1.5;
        SaveFile::new(career, ruleset, Some(contract))
    }

    /// The fixture's bytes, pinned. A change here is a change to the
    /// encoding, and the test that fails is the one that should. Moved from
    /// `0xc9df_a0ee_6eee_a7d5` by `RULE` version 2 (ADR 0035) and from
    /// `0x45a7_3477_865b_c2d4` by version 3 (ADR 0036) and from
    /// `0xbc74_e13a_7a11_9e77` by version 5 (ADR 0038) and from
    /// `0xf46b_c230_8f94_6962` by version 6 (ADR 0039) and from
    /// `0xce7e_d058_3a46_bef1` by version 7 (ADR 0041) and from
    /// `0xe0f2_88fa_40c3_93e0` by version 8 (ADR 0042) and from
    /// `0x1d9b_f2a2_d937_05c7` by version 9 (ADR 0043) and from
    /// `0x376e_df68_1038_18db` by version 10 (ADR 0044) and from
    /// `0x88a1_03cf_2546_fdbe` by version 11 (the HUD) and from
    /// `0x7f69_2ab5_877f_c57d` by version 12 (ADR 0048, the relief) and from
    /// `0xbd62_0fcd_9cd7_f7d2` by version 13 (the world's fan, ADR 0045) and
    /// from `0x22e6_1f92_56a7_edb9` by version 14 (the missile lock, ADR 0051)
    /// and from `0xba89_2ed7_82af_b44c` by version 15 (the light law, ADR
    /// 0052) and from `0x6731_86cf_9702_780b` by version 16 (the hull's
    /// alignment, wave 5's A5) and from `0xe9db_1703_89be_50ae` by version 17
    /// (the mission music, wave 5's M5) and from `0x4976_03a6_50b0_3903` by
    /// version 18 (the lock's sight line, wave 5's F5) and from
    /// `0x63c6_f9f0_79dc_7124` by version 19 (the effect cards, wave 5's E5)
    /// and from `0xfde6_6a93_73c8_4685` by version 20 (the nuke markers,
    /// C6) and from `0xe62b_7e0f_d4f2_510a` by version 21 (the NARC beacon,
    /// wave 5's F6) and from `0x8fc6_a25d_7b14_e11f` by version 22
    /// (Classic's corrections, wave 5's K6, which appends no byte: only the
    /// version moved), and from `0x04fe_b0ab_5f3c_2c94` by version 23 (the
    /// wreck parts, wave 5's A6) and from `0xc7f7_89d3_2398_1e03` by version
    /// 24 (the sky, wave 5's S7) and from `0xfd68_790c_b53e_d629` by version
    /// 25 (the missiles' aim, wave 5's M6) and from `0xfeac_1106_ab96_c92c` by
    /// version 26 (the falls, wave 5's W7) and from `0x8dca_aef6_ae95_08c0` by
    /// the owner's option 3 (Enhanced's missiles at the sphere's centre) and
    /// from `0xfb0a_fce4_efc1_724f` by version 27 (the empty sections, wave
    /// 5's A7) and from `0xb056_b0f4_7828_49de` by version 28 (the disable
    /// objective on a lost leg, wave 5's A8) and from `0x5a66_42b2_e9f5_d3ed` by
    /// version 29 (Enhanced on the relief at 20 and its AI taught it, wave
    /// 5's R8) and from `0xaa6a_11f9_73e7_eae1` by version 30 (the pair
    /// frame, the flyer class and the head throw, wave 5's V9) and from
    /// `0xbc6d_54af_53d8_2254` by version 31 (sig2's power plant settled, wave
    /// 5's W10) and from `0xcd53_a6ae_3812_381f` by version 32 (the flyer
    /// wrecks and the walk-off, wave 5's V10) and from
    /// `0x753e_915e_e4c2_3f76` by version 33 (every structure of the table
    /// settled, wave 5's W11, which appends no byte: version 31's takes its
    /// third value) and from `0xcb64_2662_414f_ad3a` by version 34
    /// (`buz1scn1`'s mesa lowered, wave 5's W12) and from
    /// `0x1018_4baa_4c03_eab1` by version 35 (the wol trees and gra1's boat
    /// settled, wave 5's W13, which appends no byte: version 31's takes its
    /// fourth value) and from `0xe422_59e6_a8b9_17eb` by version 36 (the
    /// splash centre, the wreck burn and the rotor, wave 5's V11) and from
    /// `0x920a_0ad9_83b8_f53c` by version 37 (the AI's probe, wave 5's L10)
    /// and from `0x310b_e9c2_47bf_15ad` by version 38 (the path tasks, wave
    /// 5's G8) and from `0x072f_2f3c_7fbd_48d6` by version 39 (the original's
    /// difficulty, wave 5's D6) and from `0x7218_8fa8_5e75_f233` by version 40
    /// (the splash sphere, wave 5's D7) and from `0x359b_a19d_b4ef_58e0` by
    /// version 41 (the thermal view, wave 5's B12) and from
    /// `0x0cbe_94bd_bd2b_43b9` by version 43 (the AI actors' gravity and
    /// spa2's drop, wave 5's G9), and from `0x0d26_bd60_1276_b31f` by
    /// version 49 (the manoeuvre gate, wave 5's G11, a placeholder), and from
    /// `0x0154_00a3_3c07_45f6` by version 50 (the AI's steering round an
    /// obstacle, wave 5's R10, a placeholder), and from
    /// `0x32f8_151c_b041_2ba7` by version 51 (Enhanced's Mech models the
    /// remade, wave 5's B13, a placeholder: no byte, version 9's reads 1),
    /// and from `0x52a1_a116_3a7b_e439` by version 52 (the mission tables'
    /// repairs, wave 5's G12, a placeholder), and from
    /// `0x1042_eada_eea0_b750` by version 54 (the start beside a building and
    /// the obstacle's clear side, wave 5's R11, a placeholder), and from
    /// `0x2968_572a_285b_8eae` by version 55 (the world's collision, wave
    /// 5's W15, a placeholder), and from `0x8cf9_8653_39cb_a065` by version
    /// 56 (the recovered pass's held course, wave 5's R11 follow-up, a
    /// placeholder), and from `0x4eb0_78c1_dd7c_cf2c` by version 57 (the
    /// probe past a short actor's size, R11's second follow-up, a
    /// placeholder), and from `0x5266_2a72_16b9_317b` by version 59 (a
    /// splash's heat unread, wave 5's D9, a placeholder), and from
    /// `0xc234_fea0_f4db_4f9b` by version 60 (which starts the first step
    /// moves clear, wave 5's R12, a placeholder), and from
    /// `0xabba_f72d_e89d_da4c` by version 61 (a record that bound nothing
    /// answered, wave 5's G13, a placeholder), and from
    /// `0x2210_e48e_a845_eb1a` by version 62 (where an AI jump may carry the
    /// actor, R12's follow-up, a placeholder), and from
    /// `0x9f56_71dd_414f_d50f` by version 63 (the flying craft, wave 5's
    /// R13, a placeholder; `0x4f8f_c574_caf2_7df0` until its patrol byte
    /// stored 2, the aerodyne DropShips circling too), and from
    /// `0xcc7a_6735_60fb_0da1` by version 64 (which frame a formation slot
    /// is turned in, wave 5's R14, a placeholder), and from
    /// `0x7ac9_4b5f_df4f_098a` by version 65 (how high a flamer may bring a
    /// struck Mech's heat, wave 5's D10, a placeholder), and from
    /// `0x8cbf_333f_a5ce_ec78` by version 66 (the jump rule's cheap test and
    /// bet2's friendly tank, wave 5's R15, a placeholder;
    /// `0xf663_1745_ae6a_c9ae` until its armour byte stored 20, R15r's
    /// twenty times; `0x2e31_debf_822e_b637` until its drive stored 2 and
    /// its armour 132, R15s's fighting drive and rear as front four times),
    /// and from `0x2457_9e1d_cfbf_ddf2` by version 67 (lut4's held groups
    /// and wol1's helicopter, wave 5's R16, a placeholder), and from
    /// `0x27ab_4a98_d4d6_0aa3` by version 68 (whether the mission tables'
    /// dependency repairs apply, wave 5's G15r, a placeholder), and from
    /// `0x958f_274c_024f_2a8c` by version 69 (how fast spa3's actors move,
    /// wave 5's R17, a placeholder), and from `0x823f_2a42_a81f_187d` by
    /// version 70 (the fighters' clear ring, 63's patrol byte's 3, and their
    /// smoke from the engines, wave 5's R18, a placeholder), and from
    /// `0x8599_cc92_443d_9ce7` by version 71 (when the player counts as
    /// attacking an actor, wave 5's R19, a placeholder), and from
    /// `0xdb6c_b6cf_070e_d5e0` by version 72 (whether bet2's three LBTs may
    /// withdraw into flee, wave 5's R15t, a placeholder), and from
    /// `0xf405_549f_904b_8d71` by version 73 (the fighters' climb out along
    /// their ring, 63's patrol byte's 4, wave 5's R18b, a placeholder), and
    /// from `0x0ab8_6101_df7d_998d` by version 74 (debris thrown and falling
    /// at the map's gravity, wave 5's R17b, a placeholder), and from
    /// `0x4305_d3f0_6e9f_71f4` by version 75 (bet2's tank's armed drive, 66's
    /// drive byte's 3, and its armour in quarters, wave 5's R15u, a
    /// placeholder), and from
    /// `0x033c_d62b_865a_29c2` by version 76 (a fighter inside scenery
    /// starts on ground it takes off from cleanly, 60's spawn clear byte's
    /// 2, wave 5's R18d, a placeholder), and from `0x6b35_1265_1152_c2c0`
    /// by version 77 (whether the state entry makes both builds' two other
    /// writes of the order flags, wave 5's R19s, a placeholder), and from
    /// `0x4774_b63a_0888_6ae3` by version 78 (debris bouncing off a roof,
    /// wave 5's R17c, a placeholder), and from `0x3bd8_8a1d_ec67_d59e` by
    /// version 79 (the owner's tuning of bet2's tank: Enhanced's split at
    /// x5.25), and from `0x9a32_019e_6191_ef93` by version 80 (every pair at
    /// its origins), and from `0xde7c_2fda_d236_a1cb` by version 81 (the
    /// weapon pace), and from `0x9fb1_60e6_fa7b_971a` by version 82 (the
    /// city roofs' tiers), and from `0xc11a_2737_4bb0_1ba1` by version 83
    /// (how a Mech's legs are drawn), and from `0xdb0f_f580_72a5_2c78` by
    /// version 84 (whose stream the cosmetic draws take), and from
    /// `0x955f_d541_04b0_0efa` by version 89 (the jump lift), and from
    /// `0x2dcb_b159_d33f_5031` by version 93 (the walk-off push), and from
    /// `0x90f5_2116_f1b3_f4b7` by version 95 (the torso draw), and from
    /// `0x1c3a_7132_144a_e507` by version 94's byte (the missile let-go,
    /// before 95's), and from `0xd8df_4ed5_bfb3_2e49` by version 95's second
    /// byte (the thrown muzzles), and from `0xc461_ef40_8e18_1453` by version
    /// 96 (Enhanced's weapon pace, the balance pass), and from
    /// `0x855f_dabc_9317_a4e9` by version 97's byte (the missing muzzles),
    /// and from `0x86f3_32d8_37df_f22e` by version 99's byte (the slope
    /// pull), and from `0x604e_49b0_70d0_6f1c` by version 98's byte (the
    /// `MEK` join, before 99's), and from `0x45ea_aafc_9405_d66c` by
    /// version 100's (the missile lead), and from `0x1993_e63a_66ed_3e5d`
    /// by version 101's (the splash crowd), and from `0x7f23_116a_9264_fa6a`
    /// by version 102's (the turned boxes), and from `0xfa36_fcf2_a470_f75f`
    /// by version 103 (Enhanced's weapon pace, the range pass), and from
    /// `0x0d95_9fcc_836a_bfc5` by version 104's byte (the shot ground), and
    /// from `0x293b_b239_d04f_4d84` by version 105's byte (the actor
    /// ground), and from `0x72e3_81c3_99ef_73f7` by version 106's byte (the
    /// chassis roots), and from `0xcb63_80f8_e584_9486` by version 107's
    /// byte (the state entry), and from `0x3d46_f38d_96aa_a089` by version
    /// 108's byte (the sheet floats), and from `0x97f7_daea_f3a3_48e8` by version
    /// 109's byte (the path clearance), and from `0xd7d4_a61f_ad37_f51b` by version
    /// 110's byte (the actor rest), and from `0x5b97_6c25_fe35_8422` by version
    /// 111's byte (the missile agility), and from `0x936c_3568_f4e0_697d` by version
    /// 112's byte (the anti-missile system), and from `0xd479_3bf5_d458_1d0b` by version
    /// 113's byte (the slender boxes), and from `0x8ec6_3d65_1a87_c92a` by version
    /// 114's byte (the path ground), and from `0x68b0_4eae_c9d1_2101` by version
    /// 115's byte (the lead rise), and from `0xe508_b75d_6586_e408` by version
    /// 116's byte (the path keep-off), and from `0xa26f_b36d_e694_bdc7` by version
    /// 117's byte (the stripped wreck), and from `0x07f0_1114_57b4_30a6` by version
    /// 118's byte (the AI lead), and from `0x5c27_68cc_c7a6_4332` by version
    /// 119's byte (the AI group fire), and from `0xf2a9_e22b_dc03_25f5` by version
    /// 120's byte (the sealed boxes), and from `0x3840_dcfd_db71_94dc` by version
    /// 121's byte (the landing), and from `0x4d23_dcf3_9d7f_c987` by version
    /// 122's byte (the sealed floor), and from `0xfc0a_c297_0224_a65e` by version
    /// 123's byte (the open boxes), and from `0xb94e_8e5c_c15c_af99` by version
    /// 124's byte (the backoff), and from `0x7181_5b3b_7f0d_84c0` by version
    /// 125's byte (the standoff), and from `0xd6dc_540f_2f03_00eb` by version
    /// 126's byte (the craft routes), and from `0x1368_d612_4927_5f5a` by
    /// versions 127 and 128 (Classic's led tilt and its landing: the version
    /// alone, no byte), and from `0x20d3_ae80_68a3_23d8` by version 129's
    /// byte (the group keys), and from `0x46e3_9503_7602_5276` by version 130
    /// (124's byte's value 2, the walk cycle's backoff), and from `0xe572_daf8_60fd_e206`
    /// by version 131's byte (the open floor), and from `0x12d6_5c76_0b24_04c3` by
    /// version 132's byte (the open probe), and from `0xf7c1_4e7b_815f_df01` by
    /// version 133 (129's byte's value 2, Classic's one cursor), and from
    /// `0x8062_341a_e4d8_9e3a` by version 134 (129's byte's value 3, Classic's
    /// toggle), and from `0xf3cf_b0c3_1957_2a27` by version 135 (129's byte's
    /// value 4, Enhanced's mode a group: the fixture is Enhanced), and from
    /// `0x3f48_836a_e8ac_c48c` by version 136's byte (the bot's turn on a
    /// pilot), and from `0xac1e_a3f9_feb5_f7b7` by version 137 (129's byte's
    /// value 5, Enhanced's keys together: the fixture is Enhanced), and from
    /// `0x720f_4c7b_7b03_3451` by version 138's byte (a machine gun's rounds a
    /// unit).
    /// From `0xcefd_435e_eb81_5c46` by version 139. This Enhanced
    /// fixture changes only the version and keeps its existing value 1.
    /// From `0xa2eb_e922_365c_f1c5` by version 140, again only the version.
    /// From `0xafd5_1348_31d9_1a53` by version 143's byte, the strafe.
    /// From `0xff59_d1d3_ffa7_fefe` by version 145's byte, the craft spacing.
    /// From `0x7ea4_1e56_93b6_f4ab` by version 146's byte, the trap markers.
    /// From `0x7ed1_9979_f551_617c` by version 147's byte, the MASC.
    /// From `0xc35f_0744_6d3f_778d` by version 148, its value.
    /// From `0x2e0a_b13b_ce9f_dc8d` by version 149's byte, the hired fighter.
    /// From `0xdb0d_fce4_1e5b_fbbc` by version 150's byte, his conduct.
    /// From `0x8cc6_f016_8c82_ab53` by version 151's byte, the leader.
    /// From `0x67cb_a578_cd2d_313a` by the four bytes of versions 152 to 155.
    /// From `0xba8e_8c10_0c0a_ea5e` by version 156's byte, the formations.
    /// From `0x8a27_74eb_cfa9_f645` by version 157's byte, the way out.
    /// From `0x632b_3789_5c67_c154` by version 150's column, he evades in his own.
    /// From `0x2eeb_75b6_124e_e506` by version 158's byte, waking together.
    /// From `0x2c1a_0901_ec66_af8d` by version 159's byte, the quick start.
    /// From `0x9c00_962d_846a_08e4` by version 160's byte, the fall-off.
    /// From `0xef5e_1989_fcf4_6c33` by version 161's byte, the long fire.
    const FIXTURE_FINGERPRINT: u64 = 0x8db3_84c4_9827_051a;

    #[test]
    fn repair_targets_round_trip_and_version_one_mechs_still_load() {
        let mut file = fixture();
        let old = encode(&file);
        let mut legacy = Vec::new();
        let mut at = 0;
        while at < old.len() {
            let tag: [u8; 4] = old[at..at + 4].try_into().unwrap();
            let len = u32::from_le_bytes(old[at + 4..at + 8].try_into().unwrap()) as usize;
            let mut body = old[at + 8..at + 8 + len].to_vec();
            if tag == TAG_MECH {
                assert_eq!(body.pop(), Some(0), "no target in the legacy fixture");
                body[..2].copy_from_slice(&1u16.to_le_bytes());
            }
            if tag == TAG_HEAD {
                body[2..6].copy_from_slice(&1u32.to_le_bytes());
            }
            if tag == TAG_RULESET {
                assert_eq!(body.pop(), Some(1), "version 161's long fire");
                assert_eq!(body.pop(), Some(1), "version 160's fall-off");
                assert_eq!(body.pop(), Some(1), "version 159's quick start");
                assert_eq!(body.pop(), Some(1), "version 158's waking together");
                assert_eq!(body.pop(), Some(1), "version 157's way out, backs off");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 156's scene formations, standard"
                );
                assert_eq!(body.pop(), Some(1), "version 155's Clan Jenner, the IIC");
                assert_eq!(body.pop(), Some(1), "version 154's arena starts, the caves");
                assert_eq!(body.pop(), Some(1), "version 153's engine loss, the crash");
                assert_eq!(body.pop(), Some(1), "version 152's craft arrivals, granted");
                assert_eq!(body.pop(), Some(1), "version 151's leader, our group's");
                assert_eq!(
                    body.pop(),
                    Some(7),
                    "version 150's conduct, evades in his own"
                );
                assert_eq!(body.pop(), Some(1), "version 149's hired fighter, flown");
                assert_eq!(body.pop(), Some(2), "version 147's MASC, MWO's (148)");
                assert_eq!(body.pop(), Some(1), "version 146's trap markers, the bait");
                assert_eq!(body.pop(), Some(1), "version 145's craft spacing, kept");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 143's hover strafe, the strafe"
                );
                assert_eq!(body.pop(), Some(1), "version 141's target aim, the torso");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 138's machine gun rounds, three"
                );
                assert_eq!(body.pop(), Some(1), "version 136's bot react, the pilot");
                assert_eq!(body.pop(), Some(0), "version 132's open probe, drawn");
                assert_eq!(body.pop(), Some(1), "version 131's open floor, lowered");
                assert_eq!(
                    body.pop(),
                    Some(6),
                    "version 129's group keys, the shared groups (142)"
                );
                assert_eq!(body.pop(), Some(1), "version 126's craft routes, routed");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 125's standoff, the pilot's record"
                );
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 124's backoff, the walk cycle's (130)"
                );
                assert_eq!(body.pop(), Some(1), "version 123's open boxes, drawn");
                assert_eq!(body.pop(), Some(1), "version 122's sealed floor, lowered");
                assert_eq!(body.pop(), Some(1), "version 121's landing, on the ground");
                assert_eq!(body.pop(), Some(1), "version 120's sealed boxes, drawn");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 119's AI group fire, the group"
                );
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 118's AI lead, the bearing and the pitch"
                );
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 117's stripped wreck, no target"
                );
                assert_eq!(body.pop(), Some(1), "version 116's path keep-off, beside");
                assert_eq!(body.pop(), Some(1), "version 115's lead rise, the ground");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 114's path ground, on the relief"
                );
                assert_eq!(body.pop(), Some(1), "version 113's slender boxes, drawn");
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 112's anti-missile system, tuned"
                );
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 111's missile agility, sluggish"
                );
                assert_eq!(body.pop(), Some(1), "version 110's actor rest, settled");
                assert_eq!(body.pop(), Some(1), "version 109's path clearance, held");
                assert_eq!(body.pop(), Some(1), "version 108's sheet floats, set down");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 107's state entry, both builds'"
                );
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 106's chassis roots, on the origin"
                );
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 105's actor ground, the relief"
                );
                assert_eq!(body.pop(), Some(1), "version 104's shot ground, the relief");
                assert_eq!(body.pop(), Some(1), "version 102's turned boxes, own frame");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 101's splash crowd, per launcher"
                );
                assert_eq!(body.pop(), Some(1), "version 100's missile lead, the lead");
                assert_eq!(body.pop(), Some(1), "version 99's slope pull, pulled");
                assert_eq!(body.pop(), Some(1), "version 98's MEK join, the original's");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 97's missing muzzles, borrowed"
                );
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 95's second byte, the thrown muzzles' destruction"
                );
                assert_eq!(body.pop(), Some(1), "version 95's torso draw, the draw");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 94's missile let-go, the let-go"
                );
                assert_eq!(body.pop(), Some(1), "version 93's walk-off push, the push");
                assert_eq!(body.pop(), Some(1), "version 89's jump lift, the climb");
                assert_eq!(
                    body.pop(),
                    Some(0),
                    "version 84's cosmetic draws, the simulation's"
                );
                assert_eq!(body.pop(), Some(1), "version 83's mech gait, planted");
                assert_eq!(body.pop(), Some(1), "version 82's roof tiers, raised");
                assert_eq!(
                    body.pop(),
                    Some(3),
                    "version 81's weapon pace, ranged (103's value)"
                );
                assert_eq!(body.pop(), Some(1), "version 78's debris roof, bounces");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 77's entry flags, both builds'"
                );
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 74's debris gravity, the map's"
                );
                assert_eq!(body.pop(), Some(1), "version 72's lbt flee, never");
                assert_eq!(body.pop(), Some(1), "version 71's player attack, struck");
                assert_eq!(body.pop(), Some(1), "version 70's craft trail, the engines");
                assert_eq!(body.pop(), Some(1), "version 69's spa3 pace, the ground's");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 68's dependency repairs, corrected"
                );
                assert_eq!(body.pop(), Some(1), "version 67's craft defence, engaged");
                assert_eq!(body.pop(), Some(1), "version 67's held wake, sighted");
                assert_eq!(
                    body.pop(),
                    Some(159 + crate::ruleset::ENHANCED_TANK_ARMOUR_QUARTERS as u8),
                    "version 66's tank armour, its rear as its front, times the quarters (75)"
                );
                assert_eq!(body.pop(), Some(7), "version 66's tank drive, split (79)");
                assert_eq!(body.pop(), Some(90), "version 65's flamer heat cap, 90");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 64's formation frame, the scene's"
                );
                assert_eq!(body.pop(), Some(1), "version 63's craft course, prompt");
                assert_eq!(
                    body.pop(),
                    Some(4),
                    "version 63's craft patrol, the climb out (73's value)"
                );
                assert_eq!(body.pop(), Some(1), "version 63's craft climb, at its rate");
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 62's jump landing, the probe (66's value)"
                );
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 61's unbound targets, corrected"
                );
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 60's spawn clear, any geometry and the fighters (76's value)"
                );
                assert_eq!(body.pop(), Some(1), "version 59's splash heat, unread");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 57's AI reach, past a short actor's size"
                );
                assert_eq!(body.pop(), Some(1), "version 56's AI hold, held");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 55's world collision, both builds'"
                );
                assert_eq!(body.pop(), Some(1), "version 54's obstacle side, clear");
                assert_eq!(body.pop(), Some(1), "version 54's spawn placement, beside");
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 52's objective repairs, closed (144's value)"
                );
                assert_eq!(body.pop(), Some(1), "version 50's AI steering, round");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 49's manoeuvre gate, Mechs alone"
                );
                assert_eq!(body.pop(), Some(1), "version 46's spawns, on their support");
                assert_eq!(body.pop(), Some(1), "version 43's spa2 repairs, corrected");
                assert_eq!(body.pop(), Some(1), "version 43's actor gravity, the map's");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 41's thermal view, through the glass"
                );
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 40's splash sphere, the stored one"
                );
                assert_eq!(body.pop(), Some(1), "version 39's difficulty, medium");
                assert_eq!(body.pop(), Some(1), "version 38's path repairs, corrected");
                assert_eq!(body.pop(), Some(1), "version 37's AI probe, the ground");
                assert_eq!(body.pop(), Some(1), "version 36's rotor, spun");
                assert_eq!(body.pop(), Some(1), "version 36's wreck burn, follows");
                assert_eq!(body.pop(), Some(1), "version 36's splash centre, origin");
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 44's buz1 mesa, lowered and mended"
                );
                assert_eq!(body.pop(), Some(1), "version 32's walk-off, falls");
                assert_eq!(body.pop(), Some(1), "version 32's flyer wrecks, fall");
                assert_eq!(
                    body.pop(),
                    Some(3),
                    "version 35's structures, all settled with the trees and the boat"
                );
                assert_eq!(body.pop(), Some(1), "version 30's head throw, thrown");
                assert_eq!(body.pop(), Some(1), "version 30's flyer class, drawn");
                assert_eq!(
                    body.pop(),
                    Some(2),
                    "version 30's pair frame, every pair's origins (80)"
                );
                assert_eq!(body.pop(), Some(1), "version 29's relief AI, aware");
                assert_eq!(body.pop(), Some(1), "version 28's disable, on a lost leg");
                assert_eq!(body.pop(), Some(1), "version 27's empty sections, standing");
                assert_eq!(body.pop(), Some(2), "version 26's falls, the modern pass");
                assert_eq!(
                    body.pop(),
                    Some(0),
                    "version 25's missile aim, Enhanced's sphere centre"
                );
                assert_eq!(body.pop(), Some(2), "version 24's sky, the modern");
                assert_eq!(body.pop(), Some(1), "version 23's wreck parts, gathered");
                assert_eq!(body.pop(), Some(1), "version 21's NARC beacon, planted");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 20's nuke markers, passed through"
                );
                assert_eq!(body.pop(), Some(1), "version 19's effect cards, omitted");
                assert_eq!(body.pop(), Some(1), "version 18's sight line, required");
                assert_eq!(body.pop(), Some(1), "version 17's loop, seamless");
                assert_eq!(body.pop(), Some(1), "version 17's soundtrack, the remade");
                assert_eq!(body.pop(), Some(1), "version 16's hull, realigned");
                assert_eq!(body.pop(), Some(1), "version 15's light law, the falloff");
                assert_eq!(body.pop(), Some(1), "version 14's lock, any launcher's");
                assert_eq!(body.pop(), Some(1), "version 13's fan, the faces'");
                for byte in 20.0f32.to_le_bytes().into_iter().rev() {
                    assert_eq!(
                        body.pop(),
                        Some(byte),
                        "version 12's strength, Enhanced's 20"
                    );
                }
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 12's relief, on in Enhanced since 29"
                );
                assert_eq!(body.pop(), Some(1), "version 11's trailing byte");
                assert_eq!(body.pop(), Some(1), "version 10's trailing byte");
                assert_eq!(
                    body.pop(),
                    Some(1),
                    "version 9's Mech models, the remade in Enhanced since 51"
                );
                assert_eq!(body.pop(), Some(1), "version 8's trailing byte");
                assert_eq!(body.pop(), Some(1), "version 7's trailing byte");
                assert_eq!(body.pop(), Some(1), "version 6's trailing byte");
                assert_eq!(body.pop(), Some(1), "version 5's trailing byte");
                assert_eq!(body.pop(), Some(0), "version 4's reserved byte");
                assert_eq!(body.pop(), Some(1), "version 3's trailing byte");
                assert_eq!(body.pop(), Some(1), "version 2's trailing byte");
                body[..2].copy_from_slice(&1u16.to_le_bytes());
            }
            if tag != TAG_DEPLOYMENT && tag != TAG_HISTORY {
                push_chunk(&mut legacy, tag, &body);
            }
            at += 8 + len;
        }
        assert_eq!(
            fingerprint(&legacy),
            0xd75c_21de_9f98_fd18,
            "exact previous save encoding"
        );
        let mut migrated = file.clone();
        migrated.career.deployment =
            crate::deployment::Deployment::migrate(migrated.contract.as_ref(), false);
        let player = migrated.career.player().unwrap().name.clone();
        crate::records::push_dispatch(
            &mut migrated.career.records.dispatches,
            migrated.contract.as_ref().unwrap(),
            &player,
        );
        assert_eq!(decode(&legacy).unwrap(), migrated);
        file.career.hangar[0].repair_levels = Some([[17, -1, 8]; 8]);
        assert_eq!(decode(&encode(&file)).unwrap(), file);
    }

    #[test]
    fn deployment_migration_and_required_version_two_state() {
        fn legacy(file: &SaveFile) -> Vec<u8> {
            let bytes = encode(file);
            let mut out = vec![];
            let mut at = 0;
            while at < bytes.len() {
                let tag: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = bytes[at + 8..at + 8 + len].to_vec();
                if tag == TAG_HEAD {
                    body[2..6].copy_from_slice(&1u32.to_le_bytes());
                }
                if tag != TAG_DEPLOYMENT && tag != TAG_HISTORY {
                    push_chunk(&mut out, tag, &body);
                }
                at += len + 8;
            }
            out
        }
        let mut f = fixture();
        f.contract.as_mut().unwrap().board_open = true;
        assert!(!decode(&legacy(&f)).unwrap().career.deployment.is_deployed());
        f.contract.as_mut().unwrap().board_open = false;
        for mode in [Mode::MercenaryCommander, Mode::Mercenary] {
            f.career.mode = mode;
            let migrated = decode(&legacy(&f)).unwrap();
            assert!(migrated.career.deployment.is_deployed());
            assert_eq!(
                migrated.career.deployment.result, None,
                "success does not prove an unacknowledged result"
            );
            assert_eq!(decode(&encode(&migrated)).unwrap(), migrated);
        }
        f.career.pending_salvage.push(crate::salvage::Recovery {
            chassis: "TEST".into(),
            label: String::new(),
            sections: [[1; 3]; 8],
            rolls: [99; 96],
            gift: false,
            company: None,
            name: None,
        });
        let migrated = decode(&legacy(&f)).unwrap();
        assert_eq!(migrated.career.deployment.result, Some(true));
        let mut missing = legacy(&f);
        missing[10..14].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(decode(&missing), Err(SaveError::MissingChunk("DPLY")));
        f.career.deployment.depart("ROOT".into()).unwrap();
        f.career.deployment.result = Some(false);
        f.career.deployment.launched = vec![1, 42];
        assert_eq!(decode(&encode(&f)).unwrap(), f);
        let bytes = encode(&f);
        let at = find_chunk(&bytes, TAG_DEPLOYMENT);
        let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let mut duplicate = bytes.clone();
        duplicate.extend_from_slice(&bytes[at..at + 8 + len]);
        assert!(matches!(decode(&duplicate), Err(SaveError::Invalid { .. })));
    }

    #[test]
    fn combat_reference_round_trips_and_truncation_is_refused() {
        let mut file = fixture();
        let reference = file.career.hangar[0].config.clone();
        file.career.hangar[0].repair_config = Some(reference);
        file.career.hangar[0].config.weapons.clear();
        file.career.hangar[0].config.weapon_count = 0;
        let bytes = encode(&file);
        assert_eq!(decode(&bytes).unwrap(), file);
        assert_eq!(encode(&decode(&bytes).unwrap()), bytes);
        let mut at = 0;
        while at < bytes.len() {
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            if bytes[at..at + 4] == TAG_MECH {
                assert_eq!(&bytes[at + 8..at + 10], &3u16.to_le_bytes());
                let mut truncated = bytes.clone();
                truncated.remove(at + 8 + len - 1);
                truncated[at + 4..at + 8].copy_from_slice(&((len - 1) as u32).to_le_bytes());
                assert!(decode(&truncated).is_err());
                let mut future = bytes.clone();
                future[at + 8..at + 10].copy_from_slice(&6u16.to_le_bytes());
                assert!(matches!(
                    decode(&future),
                    Err(SaveError::NewerChunk { version: 6, .. })
                ));
                return;
            }
            at += 8 + len;
        }
        panic!("fixture contains a Mech");
    }

    /// The `+0x994` gate takes version 4 with or without a repair
    /// reference, and a Mech without it keeps its older, exact bytes.
    #[test]
    fn the_lab_gate_round_trips_and_leaves_ungated_mechs_unchanged() {
        let versions = |bytes: &[u8]| {
            let mut out = Vec::new();
            let mut at = 0;
            while at < bytes.len() {
                let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
                if bytes[at..at + 4] == TAG_MECH {
                    out.push(u16::from_le_bytes([bytes[at + 8], bytes[at + 9]]));
                }
                at += 8 + len;
            }
            out
        };
        let mut file = fixture();
        let before = versions(&encode(&file));
        assert!(before.iter().all(|v| *v < 4));
        file.career.hangar[0].lab_committed = true;
        let bytes = encode(&file);
        assert_eq!(versions(&bytes)[0], 4);
        assert_eq!(versions(&bytes)[1..], before[1..]);
        assert_eq!(decode(&bytes).unwrap(), file);
        assert_eq!(encode(&decode(&bytes).unwrap()), bytes);
        let reference = file.career.hangar[0].config.clone();
        file.career.hangar[0].repair_config = Some(reference);
        file.career.hangar[0].repair_levels = Some([[3, 2, 1]; 8]);
        let bytes = encode(&file);
        assert_eq!(versions(&bytes)[0], 4);
        assert_eq!(decode(&bytes).unwrap(), file);
        file.career.hangar[0].lab_committed = false;
        assert_eq!(versions(&encode(&file))[0], 3);
    }

    /// How many bytes the `RULE` chunk has gained since `version`: one a
    /// version, five for version 12's switch and strength, two for version
    /// 17's mission music, three for version 30's pair frame, flyer class
    /// and head throw and two for version 32's flyer wrecks and walk-off
    /// (13's fan, 14's lock, 15's light law, 16's hull, 18's
    /// sight line, 19's effect cards, 20's nuke markers, 21's NARC beacon,
    /// 23's wreck parts, 24's sky, 25's missile aim, 26's falls, 27's empty
    /// sections, 28's disable objective, 29's relief AI and 31's structure
    /// footing are one again; 32's flyer wrecks and walk-off two; 22, 33 and
    /// 35 none; 34's buz1 mesa one; 36's three; 40's splash sphere and 41's
    /// thermal view one; 42 and 43, other branches' placeholders, and 44
    /// none in this branch).
    fn appended_since(version: u16) -> usize {
        (version + 1..=RULESET_VERSION)
            .map(|v| match v {
                12 => 5,
                17 => 2,
                30 => 3,
                32 => 2,
                // Classic's corrections append nothing.
                22 => 0,
                // Every structure settled takes 31's byte's third value, and
                // the trees and the boat with them its fourth.
                33 | 35 => 0,
                // The splash centre, the wreck burn and the rotor.
                36 => 3,
                // V12's placeholder appends nothing.
                42 => 0,
                // The AI actors' gravity and spa2's drop (G9).
                43 => 2,
                // buz1's mesa mended takes 34's byte's third value.
                44 => 0,
                // P10's placeholder appends nothing.
                45 => 0,
                // What a spawn above its ground does (G10).
                46 => 1,
                // R10's and D8's placeholders append nothing here.
                47 | 48 => 0,
                // Which actors the jump gate asks about (G11).
                49 => 1,
                // How the AI steers round an obstacle (R10).
                50 => 1,
                // Enhanced's Mech models to the remade, in 9's byte (B13).
                51 => 0,
                // Whether the mission tables' repairs apply (G12).
                52 => 1,
                // W15's placeholder appends nothing here.
                53 => 0,
                // The start beside a building and the obstacle's side (R11).
                54 => 2,
                // What the world's collision takes (W15).
                55 => 1,
                // Whether the recovered pass holds its course (R11's
                // follow-up).
                56 => 1,
                // How far its probes reach (R11's second follow-up).
                57 => 1,
                // 58 appends nothing here (G13's placeholder, now 61).
                58 => 0,
                // What a splash does with its heat (D9).
                59 => 1,
                // Which starts the first step moves clear (R12).
                60 => 1,
                // How a record that bound nothing is answered (G13).
                61 => 1,
                // Where an AI jump may carry the actor (R12's follow-up).
                62 => 1,
                // The flying craft (R13).
                63 => 3,
                // Which frame a formation slot is turned in (R14).
                64 => 1,
                // How high a flamer may bring a struck Mech's heat (D10).
                65 => 1,
                // bet2's friendly tank's two rules (R15).
                66 => 2,
                // lut4's held group and wol1's helicopter (R16).
                67 => 2,
                // Whether the mission tables' dependency repairs apply
                // (G15r).
                68 => 1,
                // How fast spa3's actors move (R17).
                69 => 1,
                // Where a class 8 craft's smoke leaves it (R18).
                70 => 1,
                // When the player counts as attacking an actor (R19).
                71 => 1,
                // Whether bet2's LBTs may withdraw into flee (R15t).
                72 => 1,
                // R18b's climb out takes 63's byte's fifth value.
                73 => 0,
                // How a debris mover throws and falls (R17b).
                74 => 1,
                // bet2's tank's armed drive and its finer armour take
                // 66's bytes' new values (R15u).
                75 => 0,
                // R18d's fighters' start takes 60's byte's third value.
                76 => 0,
                // The state entry's two other writes of the order flags
                // (R19s).
                77 => 1,
                // Whether a rising debris mover bounces off a roof (R17c).
                78 => 1,
                // The owner's tuning of bet2's tank takes 66's drive byte's
                // value 7 and parts the columns.
                79 => 0,
                // Every pair at its origins takes 30's byte's value 2.
                80 => 0,
                // How a mounted weapon class is paced (81).
                81 => 1,
                // The city roofs' tiers (82).
                82 => 1,
                // How a Mech's legs are drawn (83).
                83 => 1,
                // Whose stream the cosmetic draws take (84).
                84 => 1,
                // 85 to 88 append nothing in this branch (other lanes'
                // numbers).
                85..=88 => 0,
                // Whether a lifting jet's climb survives the snap (89).
                89 => 1,
                // 90 to 92 append nothing in this branch (other lanes'
                // numbers).
                90..=92 => 0,
                // Whether a slow walk-off is pushed out from the face (93).
                93 => 1,
                // Whether a missile that has passed its target lets go (94).
                94 => 1,
                // How a body hit picks its torso, and whether a weapon
                // whose muzzle is thrown fires on (95's two).
                95 => 2,
                // Enhanced's weapon pace takes 81's byte's value 2, the
                // balance pass (96).
                96 => 0,
                // Where a weapon with no muzzle of its own fires from (97).
                97 => 1,
                // Which location a weapon is mounted in, by the MEK join (98).
                98 => 1,
                // Whether the drive feels the slope it walks on (99).
                99 => 1,
                // Whether a guided missile leads its target (100).
                100 => 1,
                // Whose bursts the spawner's crowd counts (101).
                101 => 1,
                // How a standing turned box is measured (102).
                102 => 1,
                // Enhanced's weapon pace takes 81's byte's value 3, the
                // range pass (103).
                103 => 0,
                // What a shot under the plane meets with nothing in band (104).
                104 => 1,
                // What an actor's ground is with nothing in band (105).
                105 => 1,
                // Where a chassis's root stands over its origin (106).
                106 => 1,
                // What a rule-taken AI state entry does (107).
                107 => 1,
                // Whether the floating sheets are set down (108).
                108 => 1,
                // Whether a flying path holds a margin over the terrain (109).
                109 => 1,
                // Where a pinned actor and an emplacement rest (110).
                110 => 1,
                // How sharply a guided missile turns (111).
                111 => 1,
                // The anti-missile system (112).
                112 => 1,
                // The slender boxes (113).
                113 => 1,
                // The path ground (114).
                114 => 1,
                // The lead rise (115).
                115 => 1,
                // The path keep-off (116).
                116 => 1,
                // The stripped wreck (117).
                117 => 1,
                // The AI lead (118).
                118 => 1,
                // The AI group fire (119).
                119 => 1,
                // The sealed boxes (120).
                120 => 1,
                // The landing (121).
                121 => 1,
                // The sealed floor (122).
                122 => 1,
                // The open boxes (123).
                123 => 1,
                // The backoff (124).
                124 => 1,
                // The standoff (125).
                125 => 1,
                // The craft routes (126).
                126 => 1,
                // Classic's led tilt and its landing move columns in 118's
                // and 121's bytes (127, 128).
                127 | 128 => 0,
                // The group keys (129).
                129 => 1,
                // The walk cycle's backoff, a value in 124's byte (130).
                130 => 0,
                // The open floor (131).
                131 => 1,
                // The open probe (132).
                132 => 1,
                // Classic's one cursor, a value in 129's byte (133).
                133 => 0,
                // Classic's toggle, a value in 129's byte (134).
                134 => 0,
                // Enhanced's mode a group, a value in 129's byte (135).
                135 => 0,
                // The bot's turn on a pilot who hits it (136).
                136 => 1,
                // Enhanced's keys together, a value in 129's byte (137).
                137 => 0,
                // A machine gun's rounds a unit (138).
                138 => 1,
                139 | 140 => 0, // Classic changes column within 138's byte.
                // Enhanced's shared groups, a value in 129's byte (142).
                142 => 0,
                // The protect closed, a value in 52's byte (144).
                144 => 0,
                // MechWarrior Online's MASC, a value in 147's byte (148).
                148 => 0,
                // What a hired fighter does with no order (150), whose rules have the
                // leader's selector expanded (151).
                150 | 151 => 1,
                // Whether a lost DropShip's arrival is granted (152).
                152 => 1,
                // What a fighter without its engines does (153).
                153 => 1,
                // Where sol1's champions start (154).
                154 => 1,
                // Which chassis a Clan Jenner stands on (155).
                155 => 1,
                // Whether a scene without formations has the standard (156).
                156 => 1,
                // What an actor that gets nowhere does (157).
                157 => 1,
                // Whether the held Mechs near one that is hit wake with it
                // (158).
                158 => 1,
                // How long a held Mech woken by an attack takes to start up
                // (159).
                159 => 1,
                // Whether a shot does less damage past its listed range
                // (160).
                160 => 1,
                // Whether an AI pilot fires past his weapons' listed range at
                // who attacked him (161).
                161 => 1,
                _ => 1,
            })
            .sum()
    }

    /// **A Classic career saved with the fixed death card, Classic's column
    /// until round nine, is still read as Classic's** (ADR 0039): at the
    /// current version it keeps the card it recorded, and at a version
    /// before the walk's byte (83) its legs take Classic's column, as they
    /// did before the column turned the card; one with the card turned, now
    /// Classic's column, reads the same.
    #[test]
    fn a_classic_career_with_the_fixed_death_card_is_still_classic_s() {
        for card in [DeathCard::Fixed, DeathCard::FacesCamera] {
            let mut file = fixture();
            file.ruleset = Ruleset {
                rules: Rules::CLASSIC,
                presentation: Presentation {
                    death_card: card,
                    ..Presentation::CLASSIC
                },
            };
            let current = encode(&file);
            assert_eq!(decode(&current).unwrap().ruleset, file.ruleset, "{card:?}");
            let loaded = decode(&ruleset_at(&current, 82)).unwrap().ruleset;
            assert_eq!(loaded.presentation.death_card, card);
            assert_eq!(
                loaded.presentation.mech_gait,
                Presentation::CLASSIC.mech_gait,
                "{card:?}"
            );
            assert_eq!(loaded.presentation.thermal, Presentation::CLASSIC.thermal);
        }
    }

    /// **A Classic career saved before version 22 takes Classic's
    /// corrections** (the owner, 2026-10-14): its presentation, Classic's
    /// column of then, loads as today's, at every older version, and keeps
    /// its music; a Custom look keeps the three as recorded; a save of the
    /// current version keeps them whatever they say; and a recording keeps
    /// what it was flown with.
    #[test]
    fn a_classic_career_saved_before_the_corrections_takes_them() {
        let before = Ruleset {
            rules: Rules::CLASSIC,
            presentation: Presentation::CLASSIC_UNCORRECTED,
        };
        let mut file = fixture();
        file.ruleset = before;
        let current = encode(&file);
        assert_eq!(
            decode(&current).expect("it loads").ruleset,
            before,
            "version 22 keeps the three as written: Custom"
        );
        for version in [21u16, 20, 19, 18, 15, 13, 11, 6, 2, 1] {
            let loaded = decode(&ruleset_at(&current, version))
                .expect("an older Classic career loads")
                .ruleset;
            assert_eq!(loaded, Ruleset::CLASSIC, "version {version}");
        }
        // Its music is its own; only the three move.
        let mut remade = file.clone();
        remade.ruleset.presentation.soundtrack = Soundtrack::Remade;
        remade.ruleset.presentation.music_loop = MusicLoop::Seamless;
        let loaded = decode(&ruleset_at(&encode(&remade), 21)).unwrap().ruleset;
        assert_eq!(
            loaded.presentation,
            Presentation {
                soundtrack: Soundtrack::Remade,
                music_loop: MusicLoop::Seamless,
                ..Presentation::CLASSIC
            }
        );
        // A Custom look keeps what it recorded; the sky, which version 21
        // predates, takes the default column's, as any setting a Custom
        // save predates does.
        let mut custom = file.clone();
        custom.ruleset.presentation.hud = HudStyle::Enhanced;
        let loaded = decode(&ruleset_at(&encode(&custom), 21)).unwrap().ruleset;
        let mut expected = custom.ruleset;
        expected.presentation.sky = Presentation::ENHANCED.sky;
        expected.presentation.falls = Presentation::ENHANCED.falls;
        expected.presentation.rotor = Presentation::ENHANCED.rotor;
        expected.presentation.thermal = Presentation::ENHANCED.thermal;
        expected.presentation.mech_gait = Presentation::ENHANCED.mech_gait;
        assert_eq!(loaded, expected);
        // A recording keeps what it was flown with: nothing fell before the
        // falls were recorded (version 26).
        let mut recorded = encode_ruleset(&before);
        recorded[..2].copy_from_slice(&21u16.to_le_bytes());
        assert_eq!(
            decode_ruleset(&recorded).unwrap().presentation,
            Presentation {
                falls: Falls::None,
                ..before.presentation
            }
        );
    }

    /// A version-12 ruleset round-trips its relief, on and at a strength,
    /// and refuses a strength that is not a finite number at or above zero.
    #[test]
    fn the_ground_relief_and_its_strength_round_trip() {
        let mut file = fixture();
        file.ruleset.rules.ground_relief = GroundRelief::Detailed;
        file.ruleset.rules.ground_relief_strength = 2.5;
        let bytes = encode(&file);
        let loaded = decode(&bytes).expect("it loads");
        assert_eq!(loaded.ruleset.rules.ground_relief, GroundRelief::Detailed);
        assert_eq!(loaded.ruleset.rules.ground_relief_strength, 2.5);
        for bad in [f32::NAN, -1.0, f32::INFINITY] {
            file.ruleset.rules.ground_relief_strength = bad;
            assert!(decode(&encode(&file)).is_err(), "{bad}");
        }
    }

    /// The relief (version 12) and the world's fan (version 13) each load
    /// from the version that records them and not before. A version-11
    /// ruleset takes the relief off at strength 1 and the fan from its
    /// presentation's column; a version-12 one reads the relief and takes the
    /// fan from the column; a version-13 one reads both. Each case sets the
    /// relief on and the fan against its column, so a field read where it
    /// should have been defaulted, or the reverse, shows.
    #[test]
    fn the_relief_and_the_fan_load_from_their_own_versions() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let against = match preset.presentation.world_fan {
                WorldFan::Original => WorldFan::Faces,
                WorldFan::Faces => WorldFan::Original,
            };
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.rules.ground_relief = GroundRelief::Detailed;
            file.ruleset.rules.ground_relief_strength = 2.5;
            file.ruleset.presentation.world_fan = against;
            let current = encode(&file);
            for version in [11u16, 12, 13] {
                let mut older = Vec::new();
                let mut at = 0;
                while at < current.len() {
                    let tag: [u8; 4] = current[at..at + 4].try_into().unwrap();
                    let len =
                        u32::from_le_bytes(current[at + 4..at + 8].try_into().unwrap()) as usize;
                    let mut body = current[at + 8..at + 8 + len].to_vec();
                    if tag == TAG_RULESET {
                        body.truncate(body.len() - appended_since(version));
                        body[..2].copy_from_slice(&version.to_le_bytes());
                    }
                    push_chunk(&mut older, tag, &body);
                    at += 8 + len;
                }
                let loaded = decode(&older).expect("the ruleset loads").ruleset;
                // Before 12 the relief is off at strength 1, as both columns
                // had it then; since version 29 an Enhanced career of then
                // takes its column's, on at 20 (`take_corrections`).
                let (relief, strength) = if version >= 12 {
                    (GroundRelief::Detailed, 2.5)
                } else {
                    (
                        preset.rules.ground_relief,
                        preset.rules.ground_relief_strength,
                    )
                };
                assert_eq!(loaded.rules.ground_relief, relief, "version {version}");
                assert_eq!(
                    loaded.rules.ground_relief_strength, strength,
                    "version {version}"
                );
                let fan = if version >= 13 {
                    against
                } else {
                    preset.presentation.world_fan
                };
                assert_eq!(loaded.presentation.world_fan, fan, "version {version}");
                // The light law (version 15) and the mission music (17) are
                // left out: a Classic preset with the faces' fan is Custom,
                // so a version-13 save of it takes the default column's;
                // their own tests are `the_light_law_loads_from_its_own_version`
                // and `the_mission_music_loads_from_its_own_version`.
                assert_eq!(
                    Presentation {
                        world_fan: preset.presentation.world_fan,
                        light_law: preset.presentation.light_law,
                        effect_cards: preset.presentation.effect_cards,
                        sky: preset.presentation.sky,
                        falls: preset.presentation.falls,
                        rotor: preset.presentation.rotor,
                        thermal: preset.presentation.thermal,
                        soundtrack: preset.presentation.soundtrack,
                        music_loop: preset.presentation.music_loop,
                        mech_gait: preset.presentation.mech_gait,
                        ..loaded.presentation
                    },
                    preset.presentation,
                    "version {version} keeps the rest of its presentation"
                );
            }
        }
    }

    /// The missile lock's rule (version 14, ADR 0051) round-trips when set
    /// against its preset's column, and a version-13 ruleset, which predates
    /// it, takes the column.
    #[test]
    fn the_missile_lock_loads_from_its_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let against = match preset.rules.missile_lock {
                MissileLock::SelectedWeapon => MissileLock::AnyLauncher,
                MissileLock::AnyLauncher => MissileLock::SelectedWeapon,
            };
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.rules.missile_lock = against;
            let current = encode(&file);
            let loaded = decode(&current).expect("it loads").ruleset;
            assert_eq!(loaded.rules.missile_lock, against, "version 14 reads it");
            let mut older = Vec::new();
            let mut at = 0;
            while at < current.len() {
                let tag: [u8; 4] = current[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(current[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = current[at + 8..at + 8 + len].to_vec();
                if tag == TAG_RULESET {
                    body.truncate(body.len() - appended_since(13));
                    body[..2].copy_from_slice(&13u16.to_le_bytes());
                }
                push_chunk(&mut older, tag, &body);
                at += 8 + len;
            }
            let loaded = decode(&older).expect("version 13 loads").ruleset;
            assert_eq!(loaded, preset, "version 13 takes the preset's column");
        }
    }

    /// The point lights' law (version 15, ADR 0052) round-trips when set
    /// against its preset's column, and a version-14 ruleset, which predates
    /// it, takes the column: the box under Classic, the falloff under
    /// Enhanced.
    #[test]
    fn the_light_law_loads_from_its_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let against = match preset.presentation.light_law {
                LightLaw::Box => LightLaw::Falloff,
                LightLaw::Falloff => LightLaw::Box,
            };
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.presentation.light_law = against;
            let current = encode(&file);
            let loaded = decode(&current).expect("it loads").ruleset;
            assert_eq!(
                loaded.presentation.light_law, against,
                "version 15 reads it"
            );
            let mut older = Vec::new();
            let mut at = 0;
            while at < current.len() {
                let tag: [u8; 4] = current[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(current[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = current[at + 8..at + 8 + len].to_vec();
                if tag == TAG_RULESET {
                    body.truncate(body.len() - appended_since(14));
                    body[..2].copy_from_slice(&14u16.to_le_bytes());
                }
                push_chunk(&mut older, tag, &body);
                at += 8 + len;
            }
            let loaded = decode(&older).expect("version 14 loads").ruleset;
            assert_eq!(loaded, preset, "version 14 takes the preset's column");
        }
        assert_eq!(Presentation::CLASSIC.light_law, LightLaw::Box);
        assert_eq!(Presentation::ENHANCED.light_law, LightLaw::Falloff);
    }

    /// The mission music's soundtrack and loop (version 17) round-trip when
    /// set against their preset's column, and a version-16 ruleset, which
    /// predates them, takes the column: the
    /// originals with the disc's gap under Classic, the remade set looped
    /// seamlessly under Enhanced.
    #[test]
    fn the_mission_music_loads_from_its_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let soundtrack = match preset.presentation.soundtrack {
                Soundtrack::Originals => Soundtrack::Remade,
                Soundtrack::Remade => Soundtrack::Originals,
            };
            let music_loop = match preset.presentation.music_loop {
                MusicLoop::Disc => MusicLoop::Seamless,
                MusicLoop::Seamless => MusicLoop::Disc,
            };
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.presentation.soundtrack = soundtrack;
            file.ruleset.presentation.music_loop = music_loop;
            let current = encode(&file);
            let loaded = decode(&current).expect("it loads").ruleset;
            assert_eq!(loaded.presentation.soundtrack, soundtrack, "version 17");
            assert_eq!(loaded.presentation.music_loop, music_loop, "version 17");
            let mut older = Vec::new();
            let mut at = 0;
            while at < current.len() {
                let tag: [u8; 4] = current[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(current[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = current[at + 8..at + 8 + len].to_vec();
                if tag == TAG_RULESET {
                    body.truncate(body.len() - appended_since(16));
                    body[..2].copy_from_slice(&16u16.to_le_bytes());
                }
                push_chunk(&mut older, tag, &body);
                at += 8 + len;
            }
            let loaded = decode(&older).expect("version 16 loads").ruleset;
            assert_eq!(loaded, preset, "version 16 takes the preset's column");
        }
    }

    /// The smoke and fire cards (version 19, E5) round-trip when set against
    /// their preset's column, and a version-18 ruleset, which predates them,
    /// takes the column: recovered under Classic, omitted under Enhanced.
    #[test]
    fn the_effect_cards_load_from_their_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let against = match preset.presentation.effect_cards {
                EffectCards::Recovered => EffectCards::Omitted,
                EffectCards::Omitted => EffectCards::Recovered,
            };
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.presentation.effect_cards = against;
            let current = encode(&file);
            let loaded = decode(&current).expect("it loads").ruleset;
            assert_eq!(loaded.presentation.effect_cards, against, "version 19");
            let mut older = Vec::new();
            let mut at = 0;
            while at < current.len() {
                let tag: [u8; 4] = current[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(current[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = current[at + 8..at + 8 + len].to_vec();
                if tag == TAG_RULESET {
                    body.truncate(body.len() - appended_since(18));
                    body[..2].copy_from_slice(&18u16.to_le_bytes());
                }
                push_chunk(&mut older, tag, &body);
                at += 8 + len;
            }
            let loaded = decode(&older).expect("version 18 loads").ruleset;
            assert_eq!(loaded, preset, "version 18 takes the preset's column");
        }
        assert_eq!(Presentation::CLASSIC.effect_cards, EffectCards::Recovered);
        assert_eq!(Presentation::ENHANCED.effect_cards, EffectCards::Omitted);
    }

    /// **The sky (version 24, S7)** round-trips each of its three values,
    /// and a version-23 ruleset, which predates it, takes its preset's
    /// column: the original's under Classic, the modern under Enhanced. A
    /// recording that predates it replays under the original's, as flown.
    #[test]
    fn the_sky_loads_from_its_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            for sky in [SkyStyle::Original, SkyStyle::Remade, SkyStyle::Modern] {
                let mut file = fixture();
                file.ruleset = preset;
                file.ruleset.presentation.sky = sky;
                let loaded = decode(&encode(&file)).expect("it loads").ruleset;
                assert_eq!(loaded.presentation.sky, sky, "version 24 reads it");
                let recorded = decode_ruleset(&encode_ruleset(&file.ruleset)).unwrap();
                assert_eq!(recorded.presentation.sky, sky, "a recording of 24 keeps it");
            }
            let mut file = fixture();
            file.ruleset = preset;
            let older = ruleset_at(&encode(&file), 23);
            let loaded = decode(&older).expect("version 23 loads").ruleset;
            assert_eq!(loaded, preset, "version 23 takes the preset's column");
            let mut recorded = encode_ruleset(&preset);
            recorded.truncate(recorded.len() - appended_since(23));
            recorded[..2].copy_from_slice(&23u16.to_le_bytes());
            assert_eq!(
                decode_ruleset(&recorded).unwrap().presentation.sky,
                SkyStyle::Original,
                "a recording of 23 replays under the original's sky"
            );
        }
        // A Classic career playing the remade set is Classic's look: it
        // keeps the original's sky.
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.presentation.soundtrack = Soundtrack::Remade;
        file.ruleset.presentation.music_loop = MusicLoop::Seamless;
        let loaded = decode(&ruleset_at(&encode(&file), 22)).unwrap().ruleset;
        assert_eq!(
            loaded, file.ruleset,
            "its music is its own, its sky Classic's"
        );
        assert_eq!(Presentation::CLASSIC.sky, SkyStyle::Original);
        assert_eq!(Presentation::ENHANCED.sky, SkyStyle::Modern);
    }

    /// **The falls (version 26, W7)** round-trip each of their three values,
    /// and a version-24 ruleset, which predates them, takes its preset's
    /// column: the recovered falls under Classic (a correction), the modern
    /// pass under Enhanced. A recording that predates them replays with
    /// nothing falling, as flown. A Classic career that chose another sky
    /// still takes Classic's falls.
    #[test]
    fn the_falls_load_from_their_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            for falls in [Falls::None, Falls::Recovered, Falls::Modern] {
                let mut file = fixture();
                file.ruleset = preset;
                file.ruleset.presentation.falls = falls;
                let loaded = decode(&encode(&file)).expect("it loads").ruleset;
                assert_eq!(loaded.presentation.falls, falls, "version 26 reads it");
                let recorded = decode_ruleset(&encode_ruleset(&file.ruleset)).unwrap();
                assert_eq!(
                    recorded.presentation.falls, falls,
                    "a recording of 26 keeps it"
                );
            }
            let mut file = fixture();
            file.ruleset = preset;
            for older in [24, 25] {
                let loaded = decode(&ruleset_at(&encode(&file), older))
                    .expect("an older version loads")
                    .ruleset;
                assert_eq!(loaded, preset, "version {older} takes the preset's column");
            }
            let mut recorded = encode_ruleset(&preset);
            recorded.truncate(recorded.len() - appended_since(24));
            recorded[..2].copy_from_slice(&24u16.to_le_bytes());
            assert_eq!(
                decode_ruleset(&recorded).unwrap().presentation.falls,
                Falls::None,
                "a recording of 24 replays with nothing falling"
            );
        }
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.presentation.sky = SkyStyle::Modern;
        let loaded = decode(&ruleset_at(&encode(&file), 24)).unwrap().ruleset;
        assert_eq!(
            loaded, file.ruleset,
            "its sky is its own, its falls Classic's"
        );
        assert_eq!(Presentation::CLASSIC.falls, Falls::Recovered);
        assert_eq!(Presentation::ENHANCED.falls, Falls::Modern);
    }

    /// A version-1 `RULE` chunk has neither trailing byte and a version-2
    /// one has no wreck clearance. A career played Classic keeps the Classic
    /// column, and every other one takes the default, so no old save changes
    /// preset on loading.
    #[test]
    fn an_older_ruleset_loads_in_its_own_column() {
        for (ruleset, version) in [
            (Ruleset::CLASSIC, 1u16),
            (Ruleset::ENHANCED, 1),
            (Ruleset::CLASSIC, 2),
            (Ruleset::ENHANCED, 2),
            (Ruleset::CLASSIC, 3),
            (Ruleset::ENHANCED, 3),
            (Ruleset::CLASSIC, 5),
            (Ruleset::ENHANCED, 5),
            (Ruleset::CLASSIC, 6),
            (Ruleset::ENHANCED, 6),
            (Ruleset::CLASSIC, 7),
            (Ruleset::ENHANCED, 7),
            (Ruleset::CLASSIC, 8),
            (Ruleset::ENHANCED, 8),
            (Ruleset::CLASSIC, 9),
            (Ruleset::ENHANCED, 9),
            (Ruleset::CLASSIC, 10),
            (Ruleset::ENHANCED, 10),
            (Ruleset::CLASSIC, 11),
            (Ruleset::ENHANCED, 11),
            (Ruleset::CLASSIC, 12),
            (Ruleset::ENHANCED, 12),
            (Ruleset::CLASSIC, 13),
            (Ruleset::ENHANCED, 13),
            (Ruleset::CLASSIC, 14),
            (Ruleset::ENHANCED, 14),
            (Ruleset::CLASSIC, 15),
            (Ruleset::ENHANCED, 15),
            (Ruleset::CLASSIC, 16),
            (Ruleset::ENHANCED, 16),
            (Ruleset::CLASSIC, 17),
            (Ruleset::ENHANCED, 17),
            (Ruleset::CLASSIC, 18),
            (Ruleset::ENHANCED, 18),
            (Ruleset::CLASSIC, 19),
            (Ruleset::ENHANCED, 19),
            (Ruleset::CLASSIC, 20),
            (Ruleset::ENHANCED, 20),
            (Ruleset::CLASSIC, 21),
            (Ruleset::ENHANCED, 21),
            (Ruleset::CLASSIC, 22),
            (Ruleset::ENHANCED, 22),
            (Ruleset::CLASSIC, 23),
            (Ruleset::ENHANCED, 23),
            (Ruleset::CLASSIC, 26),
            (Ruleset::ENHANCED, 26),
            (Ruleset::CLASSIC, 27),
            (Ruleset::ENHANCED, 27),
            (Ruleset::CLASSIC, 29),
            (Ruleset::ENHANCED, 29),
        ] {
            let mut file = fixture();
            file.ruleset = ruleset;
            let current = encode(&file);
            let mut legacy = Vec::new();
            let mut at = 0;
            while at < current.len() {
                let tag: [u8; 4] = current[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(current[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = current[at + 8..at + 8 + len].to_vec();
                if tag == TAG_RULESET {
                    for _ in 0..appended_since(version) {
                        body.pop();
                    }
                    body[..2].copy_from_slice(&version.to_le_bytes());
                }
                push_chunk(&mut legacy, tag, &body);
                at += 8 + len;
            }
            let loaded = decode(&legacy).expect("an older ruleset loads");
            assert_eq!(
                loaded.ruleset, ruleset,
                "version {version} reads as the same preset"
            );
        }
    }

    /// A `RULE` chunk from the review build that carried ADR 0037 is version
    /// 4. It loads as the same preset, its byte discarded and the reticle rule
    /// taken from the preset's column.
    #[test]
    fn a_version_four_ruleset_from_the_withdrawn_rule_still_loads() {
        for (ruleset, byte) in [(Ruleset::CLASSIC, 0u8), (Ruleset::ENHANCED, 1)] {
            let mut file = fixture();
            file.ruleset = ruleset;
            let current = encode(&file);
            let mut newer = Vec::new();
            let mut at = 0;
            while at < current.len() {
                let tag: [u8; 4] = current[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(current[at + 4..at + 8].try_into().unwrap()) as usize;
                let mut body = current[at + 8..at + 8 + len].to_vec();
                if tag == TAG_RULESET {
                    // Down to version 3, then the withdrawn byte as a
                    // version-4 build wrote it.
                    for _ in 0..appended_since(3) {
                        body.pop();
                    }
                    body.push(byte);
                    body[..2].copy_from_slice(&4u16.to_le_bytes());
                }
                push_chunk(&mut newer, tag, &body);
                at += 8 + len;
            }
            let loaded = decode(&newer).expect("a version-4 ruleset loads");
            assert_eq!(loaded.ruleset, ruleset);
            let again = encode(&loaded);
            let mut at = 0;
            while again[at..at + 4] != TAG_RULESET {
                at += 8 + u32::from_le_bytes(again[at + 4..at + 8].try_into().unwrap()) as usize;
            }
            let written = u16::from_le_bytes([again[at + 8], again[at + 9]]);
            assert_eq!(
                written, RULESET_VERSION,
                "it saves again at the current version"
            );
        }
    }

    #[test]
    fn a_career_round_trips_and_its_bytes_are_deterministic() {
        let file = fixture();
        let bytes = encode(&file);
        let again = encode(&file);
        assert_eq!(bytes, again, "one state is one byte sequence");
        let decoded = decode(&bytes).expect("the fixture decodes");
        assert_eq!(decoded, file);
        assert_eq!(encode(&decoded), bytes);
        assert_eq!(
            fingerprint(&bytes),
            FIXTURE_FINGERPRINT,
            "the encoding changed: {:#018x}",
            fingerprint(&bytes)
        );
    }

    #[test]
    fn a_new_career_with_no_contract_round_trips() {
        let file = SaveFile::new(
            Career::new(Mode::Mercenary, "s", "u", "p", 0),
            Ruleset::default(),
            None,
        );
        let decoded = decode(&encode(&file)).expect("decodes");
        assert_eq!(decoded, file);
        assert_eq!(
            decoded.ruleset.rules.preset(),
            crate::ruleset::Preset::Enhanced
        );
    }

    /// A chunk this reader does not know is kept and written again, in
    /// place, byte for byte.
    #[test]
    fn an_unknown_chunk_survives_a_round_trip() {
        let mut file = fixture();
        file.unknown.push(Chunk {
            tag: *b"MODX",
            body: vec![1, 2, 3, 4, 5],
        });
        file.unknown.push(Chunk {
            tag: *b"ZZZZ",
            body: Vec::new(),
        });
        let bytes = encode(&file);
        let decoded = decode(&bytes).expect("decodes with unknown chunks");
        assert_eq!(decoded.unknown, file.unknown);
        assert_eq!(decoded, file);
        // And an unknown chunk written by a later engine between the known
        // ones is kept too.
        let mut spliced = Vec::new();
        let head_len = 8 + u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        spliced.extend_from_slice(&bytes[..head_len]);
        push_chunk(&mut spliced, *b"NEWR", &[9, 9]);
        spliced.extend_from_slice(&bytes[head_len..]);
        let decoded = decode(&spliced).expect("decodes with a spliced chunk");
        assert_eq!(decoded.unknown[0].tag, *b"NEWR");
        assert_eq!(decoded.unknown.len(), 3);
    }

    /// A second `HEAD`, `RULE`, `CARE` or `CONT` is refused rather than
    /// allowed to win.
    #[test]
    fn a_duplicate_singleton_chunk_is_refused() {
        let bytes = encode(&fixture());
        for wanted in [TAG_HEAD, TAG_RULESET, TAG_CAREER] {
            let mut doubled = bytes.clone();
            let mut at = 0;
            while at < bytes.len() {
                let tag: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
                let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
                if tag == wanted {
                    doubled.extend_from_slice(&bytes[at..at + 8 + len]);
                }
                at += 8 + len;
            }
            assert!(
                matches!(
                    decode(&doubled),
                    Err(SaveError::Invalid {
                        field: "duplicate chunk",
                        ..
                    })
                ),
                "{}",
                tag_name(wanted)
            );
        }
    }

    /// The ruleset chunk is optional and defaults to Enhanced; the career
    /// chunk is not.
    #[test]
    fn missing_chunks_default_or_fail_by_their_kind() {
        let file = fixture();
        let bytes = encode(&file);
        let mut kept = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let tag: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            if tag != TAG_RULESET {
                kept.extend_from_slice(&bytes[at..at + 8 + len]);
            }
            at += 8 + len;
        }
        let decoded = decode(&kept).expect("a save with no RULE chunk decodes");
        assert_eq!(decoded.ruleset, Ruleset::default());

        let mut head_only = Vec::new();
        let head_len = 8 + u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        head_only.extend_from_slice(&bytes[..head_len]);
        assert_eq!(decode(&head_only), Err(SaveError::MissingChunk("CARE")));
    }

    /// A truncated file fails naming the chunk that ran out, and a chunk
    /// whose body is short fails naming the field.
    #[test]
    fn a_truncated_save_names_the_section_that_ran_out() {
        let bytes = encode(&fixture());
        // Cut inside the CARE chunk's body: the declared length runs past.
        let care_at = find_chunk(&bytes, TAG_CAREER);
        let cut = &bytes[..care_at + 12];
        match decode(cut) {
            Err(SaveError::BadLength { chunk, .. }) => assert_eq!(chunk, "CARE"),
            other => panic!("expected a bad length, got {other:?}"),
        }
        // Shorten the CARE body's declared length by its last byte, so its
        // last field runs out.
        let mut short = bytes.clone();
        let len = u32::from_le_bytes(short[care_at + 4..care_at + 8].try_into().unwrap());
        short[care_at + 4..care_at + 8].copy_from_slice(&(len - 1).to_le_bytes());
        match decode(&short[..care_at + 8 + (len - 1) as usize]) {
            Err(SaveError::Truncated { chunk, field }) => {
                assert_eq!(chunk, "CARE");
                assert_eq!(field, "terminated");
            }
            other => panic!("expected a truncation, got {other:?}"),
        }
        // Cut inside a chunk header.
        let cut = &bytes[..care_at + 3];
        match decode(cut) {
            Err(SaveError::Truncated { chunk, .. }) => assert_eq!(chunk, "(chunk header)"),
            other => panic!("expected a header truncation, got {other:?}"),
        }
    }

    #[test]
    fn a_file_that_does_not_open_with_head_is_not_a_save() {
        assert_eq!(decode(&[]), Err(SaveError::NotASave));
        assert_eq!(decode(b"MW2\0"), Err(SaveError::NotASave));
        let mut wrong = Vec::new();
        push_chunk(&mut wrong, TAG_CAREER, &[0; 64]);
        assert_eq!(decode(&wrong), Err(SaveError::NotASave));
    }

    /// A newer format or a newer known chunk is refused with its name,
    /// rather than parsed wrongly.
    #[test]
    fn a_newer_format_or_chunk_is_refused_by_name() {
        let mut file = fixture();
        file.header.format_version = FORMAT_VERSION + 1;
        assert_eq!(
            decode(&encode(&file)),
            Err(SaveError::NewerFormat {
                version: FORMAT_VERSION + 1
            })
        );
        let bytes = encode(&fixture());
        let mut newer = bytes.clone();
        let item_at = find_chunk(&bytes, TAG_ITEM);
        newer[item_at + 8..item_at + 10].copy_from_slice(&(ITEM_VERSION + 1).to_le_bytes());
        assert_eq!(
            decode(&newer),
            Err(SaveError::NewerChunk {
                chunk: "ITEM".to_owned(),
                version: ITEM_VERSION + 1
            })
        );
    }

    #[test]
    fn a_code_outside_its_enumeration_is_invalid_by_field() {
        let bytes = encode(&fixture());
        let mut bad = bytes.clone();
        let item_at = find_chunk(&bytes, TAG_ITEM);
        // version u16, half u8, then the class code.
        bad[item_at + 8 + 3] = 9;
        assert_eq!(
            decode(&bad),
            Err(SaveError::Invalid {
                chunk: "ITEM".to_owned(),
                field: "class"
            })
        );
    }

    #[test]
    fn offered_records_without_a_contract_are_refused() {
        let mut file = fixture();
        let contract = file.contract.take().unwrap();
        let bytes = encode(&file);
        // Splice one offered Mech chunk in from a full encoding.
        let full = encode(&SaveFile::new(
            file.career.clone(),
            file.ruleset,
            Some(contract),
        ));
        let mut at = 0;
        let mut offered_chunk = None;
        while at < full.len() {
            let tag: [u8; 4] = full[at..at + 4].try_into().unwrap();
            let len = u32::from_le_bytes(full[at + 4..at + 8].try_into().unwrap()) as usize;
            if tag == TAG_MECH && full[at + 10] == HALF_OFFERED {
                offered_chunk = Some(full[at..at + 8 + len].to_vec());
            }
            at += 8 + len;
        }
        let mut spliced = bytes.clone();
        spliced.extend_from_slice(&offered_chunk.expect("an offered Mech chunk"));
        assert!(matches!(
            decode(&spliced),
            Err(SaveError::Invalid { chunk, .. }) if chunk == "CONT"
        ));
    }

    /// The launch type is a value the shell rebuilds and never persists;
    /// this pins that it exists with what the plan names.
    #[test]
    fn a_launch_carries_the_lance_and_the_ruleset() {
        let launch = crate::career::Launch {
            generated: None,
            crest: None,
            scene: "bet1scn1".to_owned(),
            player: LanceSlot {
                mech: mech(Some(1), "tbr00std"),
                person: Some(0),
                person_name: "Kell".to_owned(),
                attributes: [1, 500, 300, 400, 1, 0, 0, 0],
                livery: None,
            },
            lance: Vec::new(),
            aerotech: None,
            star_index: 0,
            ruleset: Ruleset::CLASSIC,
        };
        assert_eq!(launch.player.attributes[1], 500);
        assert_eq!(
            launch.ruleset.rules.preset(),
            crate::ruleset::Preset::Classic
        );
    }

    /// **A launch survives its codec whole** (a recorded flight's): the
    /// player and a lancemate with a livery, a generated contract with its
    /// resources, the crest and the ruleset; and its truncation is refused.
    #[test]
    fn a_launch_round_trips_through_its_codec() {
        let slot = |identity, key: &str, livery| LanceSlot {
            mech: mech(Some(identity), key),
            person: Some(identity),
            person_name: format!("Pilot {identity}"),
            attributes: [1, 500, 300, 400, 1, 0, 0, 0],
            livery,
        };
        let mut resources = std::collections::BTreeMap::new();
        resources.insert("ENTRY".to_owned(), vec![1, 2, 3]);
        let launch = crate::career::Launch {
            generated: Some(crate::random_contract::Generated {
                seed: 77,
                year: 3050,
                faction: "Davion".to_owned(),
                briefing: "Raid".to_owned(),
                resources,
            }),
            crest: Some(crate::crest::CompanyCrest { rgba: vec![9; 16] }),
            scene: "sig2scn1".to_owned(),
            player: slot(1, "cpl00std", None),
            lance: vec![slot(
                2,
                "tbr00std",
                Some(("desert".to_owned(), 3, Some("gold".to_owned()))),
            )],
            aerotech: None,
            star_index: 2,
            ruleset: Ruleset::ENHANCED,
        };
        let bytes = encode_launch(&launch);
        assert_eq!(decode_launch(&bytes).expect("decodes"), launch);
        assert!(decode_launch(&bytes[..bytes.len() - 1]).is_err());
        for ruleset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            assert_eq!(decode_ruleset(&encode_ruleset(&ruleset)), Ok(ruleset));
        }
    }

    /// **A launch carries each slot's fire modes** (tester feedback item
    /// 23) at its version 2, and only then: a launch with none set is
    /// written at version 1, the bytes a recording made before them holds,
    /// and reads back with every group in chain fire. A mode byte naming a
    /// sixth group is refused.
    #[test]
    fn a_launch_carries_fire_modes_only_when_one_is_set() {
        let slot = |identity, key: &str| LanceSlot {
            mech: mech(Some(identity), key),
            person: Some(identity),
            person_name: format!("Pilot {identity}"),
            attributes: [1, 500, 300, 400, 1, 0, 0, 0],
            livery: Some(("desert".to_owned(), 3, None)),
        };
        let mut launch = crate::career::Launch {
            generated: None,
            crest: None,
            scene: "bet1scn1".to_owned(),
            player: slot(1, "atl01std"),
            lance: vec![slot(2, "tbr00std"), slot(3, "cmd00std")],
            aerotech: None,
            star_index: 0,
            ruleset: Ruleset::ENHANCED,
        };
        let plain = encode_launch(&launch);
        assert_eq!(&plain[..2], &1u16.to_le_bytes(), "no mode: version 1");
        assert_eq!(decode_launch(&plain).expect("version 1 reads"), launch);

        launch.player.mech.group_fire = [true, false, false, true, false];
        launch.lance[1].mech.group_fire = [false, false, false, false, true];
        let moded = encode_launch(&launch);
        assert_eq!(&moded[..2], &2u16.to_le_bytes(), "a mode set: version 2");
        assert_eq!(moded.len(), plain.len() + 3, "a byte a slot");
        let read = decode_launch(&moded).expect("version 2 reads");
        assert_eq!(read, launch);
        assert_eq!(read.lance[0].mech.group_fire, [false; 5]);
        assert!(decode_launch(&moded[..moded.len() - 1]).is_err());
        // Version 1's bytes under version 2's number run out; and a byte
        // that names a sixth group is no mode.
        let mut mislabelled = plain.clone();
        mislabelled[..2].copy_from_slice(&2u16.to_le_bytes());
        assert!(decode_launch(&mislabelled).is_err());
        let at = moded
            .iter()
            .rposition(|&b| b == 0b1_0000)
            .expect("the last slot's byte");
        let mut sixth = moded.clone();
        sixth[at] = 0b10_0000;
        assert!(decode_launch(&sixth).is_err());
        // A version past today's (3 since item 29's sets) is refused.
        let mut newer = moded.clone();
        newer[..2].copy_from_slice(&(LAUNCH_VERSION + 1).to_le_bytes());
        assert!(matches!(
            decode_launch(&newer),
            Err(SaveError::NewerChunk { .. })
        ));
    }

    /// **A launch with a hired aerotech is version 4** (`RULE` 149): his slot
    /// after the lance's, and the bytes of every launch without him what
    /// they were.
    #[test]
    fn a_launch_carries_the_hired_aerotech_after_the_lance() {
        let slot = |identity, key: &str| LanceSlot {
            mech: mech(Some(identity), key),
            person: Some(identity),
            person_name: format!("Pilot {identity}"),
            attributes: [3, 2000, 500, 500, 1, 0, 5, 0],
            livery: None,
        };
        let mut launch = crate::career::Launch {
            generated: None,
            crest: None,
            scene: "bet1scn1".to_owned(),
            player: slot(1, "atl01std"),
            lance: vec![slot(2, "tbr00std")],
            aerotech: None,
            star_index: 0,
            ruleset: Ruleset::ENHANCED,
        };
        let without = encode_launch(&launch);
        assert_eq!(&without[..2], &1u16.to_le_bytes());
        assert_eq!(decode_launch(&without).unwrap().aerotech, None);
        launch.aerotech = Some(slot(9, "aro00std"));
        let with = encode_launch(&launch);
        assert_eq!(&with[..2], &4u16.to_le_bytes());
        assert_eq!(decode_launch(&with).expect("version 4 reads"), launch);
        assert!(decode_launch(&with[..with.len() - 1]).is_err());
    }

    /// **A recording replays with the lock it was flown with** (ADR 0051): a
    /// version-13 recording, which predates the rule, decodes with the lock
    /// earned for the selected weapon alone, under either preset; a version-14
    /// one keeps what it recorded.
    #[test]
    fn a_recording_before_the_lock_rule_replays_with_the_original_lock() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let current = encode_ruleset(&preset);
            assert_eq!(
                decode_ruleset(&current)
                    .expect("decodes")
                    .rules
                    .missile_lock,
                preset.rules.missile_lock,
                "version 14 keeps it"
            );
            let mut older = current.clone();
            older.truncate(older.len() - appended_since(13));
            older[..2].copy_from_slice(&13u16.to_le_bytes());
            let loaded = decode_ruleset(&older).expect("version 13 decodes");
            assert_eq!(loaded.rules.missile_lock, MissileLock::SelectedWeapon);
            assert_eq!(
                Rules {
                    missile_lock: preset.rules.missile_lock,
                    missile_sight: preset.rules.missile_sight,
                    hull_alignment: preset.rules.hull_alignment,
                    nuke_markers: preset.rules.nuke_markers,
                    narc_beacon: preset.rules.narc_beacon,
                    wreck_parts: preset.rules.wreck_parts,
                    missile_aim: preset.rules.missile_aim,
                    empty_sections: preset.rules.empty_sections,
                    disable_on_leg: preset.rules.disable_on_leg,
                    relief_ai: preset.rules.relief_ai,
                    pair_frame: preset.rules.pair_frame,
                    flyer_class: preset.rules.flyer_class,
                    head_throw: preset.rules.head_throw,
                    structure_footing: preset.rules.structure_footing,
                    flyer_wrecks: preset.rules.flyer_wrecks,
                    walk_off: preset.rules.walk_off,
                    buz1_mesa: preset.rules.buz1_mesa,
                    splash_centre: preset.rules.splash_centre,
                    wreck_burn: preset.rules.wreck_burn,
                    ai_probe: preset.rules.ai_probe,
                    path_repairs: preset.rules.path_repairs,
                    actor_gravity: preset.rules.actor_gravity,
                    spa2_repairs: preset.rules.spa2_repairs,
                    spawn_drop: preset.rules.spawn_drop,
                    manoeuvre_gate: preset.rules.manoeuvre_gate,
                    ai_steering: preset.rules.ai_steering,
                    objective_repairs: preset.rules.objective_repairs,
                    spawn_placement: preset.rules.spawn_placement,
                    obstacle_side: preset.rules.obstacle_side,
                    world_collision: preset.rules.world_collision,
                    ai_hold: preset.rules.ai_hold,
                    ai_reach: preset.rules.ai_reach,
                    splash_heat: preset.rules.splash_heat,
                    spawn_clear: preset.rules.spawn_clear,
                    unbound_targets: preset.rules.unbound_targets,
                    jump_landing: preset.rules.jump_landing,
                    craft_climb: preset.rules.craft_climb,
                    craft_patrol: preset.rules.craft_patrol,
                    craft_course: preset.rules.craft_course,
                    formation_frame: preset.rules.formation_frame,
                    flamer_heat_cap: preset.rules.flamer_heat_cap,
                    tank_drive: preset.rules.tank_drive,
                    tank_armour: preset.rules.tank_armour,
                    held_wake: preset.rules.held_wake,
                    craft_defence: preset.rules.craft_defence,
                    dependency_repairs: preset.rules.dependency_repairs,
                    spa3_pace: preset.rules.spa3_pace,
                    craft_trail: preset.rules.craft_trail,
                    player_attack: preset.rules.player_attack,
                    lbt_flee: preset.rules.lbt_flee,
                    debris_gravity: preset.rules.debris_gravity,
                    entry_flags: preset.rules.entry_flags,
                    debris_roof: preset.rules.debris_roof,
                    weapon_pace: preset.rules.weapon_pace,
                    roof_tiers: preset.rules.roof_tiers,
                    cosmetic_draws: preset.rules.cosmetic_draws,
                    jump_lift: preset.rules.jump_lift,
                    walkoff_push: preset.rules.walkoff_push,
                    missile_let_go: preset.rules.missile_let_go,
                    torso_draw: preset.rules.torso_draw,
                    thrown_muzzles: preset.rules.thrown_muzzles,
                    missing_muzzles: preset.rules.missing_muzzles,
                    mek_join: preset.rules.mek_join,
                    slope_pull: preset.rules.slope_pull,
                    missile_lead: preset.rules.missile_lead,
                    splash_crowd: preset.rules.splash_crowd,
                    turned_boxes: preset.rules.turned_boxes,
                    shot_ground: preset.rules.shot_ground,
                    actor_ground: preset.rules.actor_ground,
                    chassis_roots: preset.rules.chassis_roots,
                    state_entry: preset.rules.state_entry,
                    sheet_floats: preset.rules.sheet_floats,
                    path_clearance: preset.rules.path_clearance,
                    actor_rest: preset.rules.actor_rest,
                    missile_agility: preset.rules.missile_agility,
                    anti_missile: preset.rules.anti_missile,
                    slender_boxes: preset.rules.slender_boxes,
                    path_ground: preset.rules.path_ground,
                    lead_rise: preset.rules.lead_rise,
                    path_keep_off: preset.rules.path_keep_off,
                    stripped_wreck: preset.rules.stripped_wreck,
                    ai_lead: preset.rules.ai_lead,
                    ai_group_fire: preset.rules.ai_group_fire,
                    sealed_boxes: preset.rules.sealed_boxes,
                    landing: preset.rules.landing,
                    sealed_floor: preset.rules.sealed_floor,
                    open_boxes: preset.rules.open_boxes,
                    ai_backoff: preset.rules.ai_backoff,
                    ai_standoff: preset.rules.ai_standoff,
                    craft_routes: preset.rules.craft_routes,
                    group_keys: preset.rules.group_keys,
                    open_floor: preset.rules.open_floor,
                    open_probe: preset.rules.open_probe,
                    bot_react: preset.rules.bot_react,
                    machine_gun_rounds: preset.rules.machine_gun_rounds,
                    target_aim: preset.rules.target_aim,
                    hover_strafe: preset.rules.hover_strafe,
                    craft_spacing: preset.rules.craft_spacing,
                    trap_markers: preset.rules.trap_markers,
                    masc: preset.rules.masc,
                    hired_fighter: preset.rules.hired_fighter,
                    hired_conduct: preset.rules.hired_conduct,
                    hired_model: preset.rules.hired_model,
                    leader_selector: preset.rules.leader_selector,
                    craft_arrivals: preset.rules.craft_arrivals,
                    engine_loss: preset.rules.engine_loss,
                    arena_starts: preset.rules.arena_starts,
                    clan_jenner: preset.rules.clan_jenner,
                    scene_formations: preset.rules.scene_formations,
                    way_out: preset.rules.way_out,
                    wake_together: preset.rules.wake_together,
                    quick_start: preset.rules.quick_start,
                    range_falloff: preset.rules.range_falloff,
                    long_fire: preset.rules.long_fire,
                    difficulty: preset.rules.difficulty,
                    splash_sphere: preset.rules.splash_sphere,
                    ..loaded.rules
                },
                preset.rules,
                "the rest as recorded"
            );
        }
    }

    /// **The relief in Enhanced's column and the AI over it** (version 29,
    /// R8): a career saved before it takes its column, the relief on at 20
    /// where it stored both columns' old off at 1 and the recovered or
    /// Enhanced AI as its column says; a Classic career keeps the flat
    /// floor; a career that set the relief itself keeps it; a recording made
    /// before it replays on the relief it stored, under the recovered AI;
    /// and one stored with the other AI keeps it.
    #[test]
    fn the_relief_column_and_its_ai_load_from_their_own_version() {
        assert_eq!(Rules::CLASSIC.relief_ai, ReliefAi::Recovered);
        assert_eq!(Rules::ENHANCED.relief_ai, ReliefAi::Aware);
        assert_eq!(Rules::ENHANCED.ground_relief, GroundRelief::Detailed);
        assert_eq!(Rules::ENHANCED.ground_relief_strength, 20.0);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let other = match preset.rules.relief_ai {
                ReliefAi::Recovered => ReliefAi::Aware,
                ReliefAi::Aware => ReliefAi::Recovered,
            };
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.rules.relief_ai = other;
            let loaded = decode(&encode(&file)).expect("it loads").ruleset;
            assert_eq!(loaded.rules.relief_ai, other, "version 29 reads it");
            // A career saved at 28, as both columns stored the relief then:
            // off at strength 1. It loads as its preset.
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.rules.ground_relief = GroundRelief::Flat;
            file.ruleset.rules.ground_relief_strength = 1.0;
            let older = ruleset_at(&encode(&file), 28);
            let loaded = decode(&older).expect("version 28 loads").ruleset;
            assert_eq!(loaded, preset, "version 28 takes the preset's column");
            // One that set the relief itself keeps what it set.
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.rules.ground_relief = GroundRelief::Detailed;
            file.ruleset.rules.ground_relief_strength = 3.5;
            let older = ruleset_at(&encode(&file), 28);
            let loaded = decode(&older).expect("version 28 loads").ruleset;
            assert_eq!(loaded.rules.ground_relief, GroundRelief::Detailed);
            assert_eq!(loaded.rules.ground_relief_strength, 3.5);
            // A recording at 28 replays on the relief it stored, under the
            // recovered AI, the rest as flown.
            let flat_flown = Ruleset {
                rules: Rules {
                    ground_relief: GroundRelief::Flat,
                    ground_relief_strength: 1.0,
                    ..preset.rules
                },
                ..preset
            };
            let mut flown = encode_ruleset(&flat_flown);
            flown.truncate(flown.len() - appended_since(28));
            flown[..2].copy_from_slice(&28u16.to_le_bytes());
            let replayed = decode_ruleset(&flown).expect("version 28 decodes");
            assert_eq!(replayed.rules.relief_ai, ReliefAi::Recovered);
            assert_eq!(replayed.rules.ground_relief, GroundRelief::Flat);
            assert_eq!(
                Ruleset {
                    rules: Rules {
                        relief_ai: flat_flown.rules.relief_ai,
                        pair_frame: flat_flown.rules.pair_frame,
                        flyer_class: flat_flown.rules.flyer_class,
                        head_throw: flat_flown.rules.head_throw,
                        structure_footing: flat_flown.rules.structure_footing,
                        flyer_wrecks: flat_flown.rules.flyer_wrecks,
                        walk_off: flat_flown.rules.walk_off,
                        buz1_mesa: flat_flown.rules.buz1_mesa,
                        splash_centre: flat_flown.rules.splash_centre,
                        wreck_burn: flat_flown.rules.wreck_burn,
                        ai_probe: flat_flown.rules.ai_probe,
                        path_repairs: flat_flown.rules.path_repairs,
                        actor_gravity: flat_flown.rules.actor_gravity,
                        spa2_repairs: flat_flown.rules.spa2_repairs,
                        spawn_drop: flat_flown.rules.spawn_drop,
                        manoeuvre_gate: flat_flown.rules.manoeuvre_gate,
                        ai_steering: flat_flown.rules.ai_steering,
                        objective_repairs: flat_flown.rules.objective_repairs,
                        spawn_placement: flat_flown.rules.spawn_placement,
                        obstacle_side: flat_flown.rules.obstacle_side,
                        world_collision: flat_flown.rules.world_collision,
                        ai_hold: flat_flown.rules.ai_hold,
                        ai_reach: flat_flown.rules.ai_reach,
                        splash_heat: flat_flown.rules.splash_heat,
                        spawn_clear: flat_flown.rules.spawn_clear,
                        unbound_targets: flat_flown.rules.unbound_targets,
                        jump_landing: flat_flown.rules.jump_landing,
                        craft_climb: flat_flown.rules.craft_climb,
                        craft_patrol: flat_flown.rules.craft_patrol,
                        craft_course: flat_flown.rules.craft_course,
                        formation_frame: flat_flown.rules.formation_frame,
                        flamer_heat_cap: flat_flown.rules.flamer_heat_cap,
                        tank_drive: flat_flown.rules.tank_drive,
                        tank_armour: flat_flown.rules.tank_armour,
                        held_wake: flat_flown.rules.held_wake,
                        craft_defence: flat_flown.rules.craft_defence,
                        dependency_repairs: flat_flown.rules.dependency_repairs,
                        spa3_pace: flat_flown.rules.spa3_pace,
                        craft_trail: flat_flown.rules.craft_trail,
                        player_attack: flat_flown.rules.player_attack,
                        lbt_flee: flat_flown.rules.lbt_flee,
                        debris_gravity: flat_flown.rules.debris_gravity,
                        entry_flags: flat_flown.rules.entry_flags,
                        debris_roof: flat_flown.rules.debris_roof,
                        weapon_pace: flat_flown.rules.weapon_pace,
                        roof_tiers: flat_flown.rules.roof_tiers,
                        cosmetic_draws: flat_flown.rules.cosmetic_draws,
                        jump_lift: flat_flown.rules.jump_lift,
                        walkoff_push: flat_flown.rules.walkoff_push,
                        missile_let_go: flat_flown.rules.missile_let_go,
                        torso_draw: flat_flown.rules.torso_draw,
                        thrown_muzzles: flat_flown.rules.thrown_muzzles,
                        missing_muzzles: flat_flown.rules.missing_muzzles,
                        mek_join: flat_flown.rules.mek_join,
                        slope_pull: flat_flown.rules.slope_pull,
                        missile_lead: flat_flown.rules.missile_lead,
                        splash_crowd: flat_flown.rules.splash_crowd,
                        turned_boxes: flat_flown.rules.turned_boxes,
                        shot_ground: flat_flown.rules.shot_ground,
                        actor_ground: flat_flown.rules.actor_ground,
                        chassis_roots: flat_flown.rules.chassis_roots,
                        state_entry: flat_flown.rules.state_entry,
                        sheet_floats: flat_flown.rules.sheet_floats,
                        path_clearance: flat_flown.rules.path_clearance,
                        actor_rest: flat_flown.rules.actor_rest,
                        missile_agility: flat_flown.rules.missile_agility,
                        anti_missile: flat_flown.rules.anti_missile,
                        slender_boxes: flat_flown.rules.slender_boxes,
                        path_ground: flat_flown.rules.path_ground,
                        lead_rise: flat_flown.rules.lead_rise,
                        path_keep_off: flat_flown.rules.path_keep_off,
                        stripped_wreck: flat_flown.rules.stripped_wreck,
                        ai_lead: flat_flown.rules.ai_lead,
                        ai_group_fire: flat_flown.rules.ai_group_fire,
                        sealed_boxes: flat_flown.rules.sealed_boxes,
                        landing: flat_flown.rules.landing,
                        sealed_floor: flat_flown.rules.sealed_floor,
                        open_boxes: flat_flown.rules.open_boxes,
                        ai_backoff: flat_flown.rules.ai_backoff,
                        ai_standoff: flat_flown.rules.ai_standoff,
                        craft_routes: flat_flown.rules.craft_routes,
                        group_keys: flat_flown.rules.group_keys,
                        open_floor: flat_flown.rules.open_floor,
                        open_probe: flat_flown.rules.open_probe,
                        bot_react: flat_flown.rules.bot_react,
                        machine_gun_rounds: flat_flown.rules.machine_gun_rounds,
                        target_aim: flat_flown.rules.target_aim,
                        hover_strafe: flat_flown.rules.hover_strafe,
                        craft_spacing: flat_flown.rules.craft_spacing,
                        trap_markers: flat_flown.rules.trap_markers,
                        masc: flat_flown.rules.masc,
                        hired_fighter: flat_flown.rules.hired_fighter,
                        hired_conduct: flat_flown.rules.hired_conduct,
                        hired_model: flat_flown.rules.hired_model,
                        leader_selector: flat_flown.rules.leader_selector,
                        craft_arrivals: flat_flown.rules.craft_arrivals,
                        engine_loss: flat_flown.rules.engine_loss,
                        arena_starts: flat_flown.rules.arena_starts,
                        clan_jenner: flat_flown.rules.clan_jenner,
                        scene_formations: flat_flown.rules.scene_formations,
                        way_out: flat_flown.rules.way_out,
                        wake_together: flat_flown.rules.wake_together,
                        quick_start: flat_flown.rules.quick_start,
                        range_falloff: flat_flown.rules.range_falloff,
                        long_fire: flat_flown.rules.long_fire,
                        difficulty: flat_flown.rules.difficulty,
                        splash_sphere: flat_flown.rules.splash_sphere,
                        ..replayed.rules
                    },
                    ..replayed
                },
                flat_flown,
                "the rest as recorded"
            );
        }
        // A Custom career built from Classic that kept the flat floor takes
        // Enhanced's relief, as every other setting it predates takes
        // Enhanced's column: its rules are not Classic's.
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.rules.durability_scale = 3.0;
        let older = ruleset_at(&encode(&file), 28);
        let loaded = decode(&older).expect("version 28 loads").ruleset;
        assert_eq!(loaded.rules.ground_relief, GroundRelief::Detailed);
        assert_eq!(loaded.rules.relief_ai, ReliefAi::Aware);
    }

    /// **The rotor** (version 36, V11, a placeholder): each value round
    /// trips; a career or a recording saved before it takes its look's
    /// column, the 8-bit build's flipbook under Classic and the spun blades
    /// under Enhanced.
    #[test]
    fn the_rotor_loads_from_its_own_version() {
        assert_eq!(Presentation::CLASSIC.rotor, Rotor::Flipbook);
        assert_eq!(Presentation::ENHANCED.rotor, Rotor::Spun);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            for rotor in [Rotor::Flipbook, Rotor::Spun, Rotor::Blur] {
                let mut file = fixture();
                file.ruleset = preset;
                file.ruleset.presentation.rotor = rotor;
                let loaded = decode(&encode(&file)).expect("it loads").ruleset;
                assert_eq!(loaded.presentation.rotor, rotor, "version 36 reads it");
                let recorded = decode_ruleset(&encode_ruleset(&file.ruleset)).unwrap();
                assert_eq!(recorded.presentation.rotor, rotor, "a recording keeps it");
            }
            let mut file = fixture();
            file.ruleset = preset;
            file.ruleset.rules.structure_footing = StructureFooting::SettledAll;
            let older = ruleset_at(&encode(&file), 34);
            let loaded = decode(&older).expect("version 34 loads").ruleset;
            assert_eq!(loaded, preset, "version 34 takes the look's column");
            let mut flown = encode_ruleset(&preset);
            flown.truncate(flown.len() - appended_since(34));
            flown[..2].copy_from_slice(&34u16.to_le_bytes());
            mesa_as_stored(&mut flown, 34);
            let at = footing_index(flown.len(), 34);
            flown[at] = 2;
            let replayed = decode_ruleset(&flown).expect("version 34 decodes");
            assert_eq!(replayed.presentation.rotor, preset.presentation.rotor);
        }
        // A Classic look with the modern sky still takes the flipbook.
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.presentation.sky = Presentation::ENHANCED.sky;
        file.ruleset.rules.structure_footing = StructureFooting::SettledAll;
        let older = ruleset_at(&encode(&file), 34);
        let loaded = decode(&older).expect("version 34 loads").ruleset;
        assert_eq!(loaded.presentation.rotor, Rotor::Flipbook);
        // No fourth value.
        let mut bad = encode_ruleset(&Ruleset::ENHANCED);
        let rotor = bad.len() - 1 - appended_since(36); // the bytes of 37 on follow it
        bad[rotor] = 3;
        assert!(decode_ruleset(&bad).is_err(), "3 is no value");
    }

    /// **The thermal view** (version 41, B12): each value round trips; a
    /// career or a recording saved before it takes its look's column, the
    /// whole picture under Classic and through the glass under Enhanced; no
    /// third value.
    #[test]
    fn the_thermal_view_loads_from_its_own_version() {
        assert_eq!(Presentation::CLASSIC.thermal, Thermal::Whole);
        assert_eq!(Presentation::ENHANCED.thermal, Thermal::Glass);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            for thermal in [Thermal::Whole, Thermal::Glass] {
                let mut file = fixture();
                file.ruleset = preset;
                file.ruleset.presentation.thermal = thermal;
                let loaded = decode(&encode(&file)).expect("it loads").ruleset;
                assert_eq!(loaded.presentation.thermal, thermal, "version 41 reads it");
                let recorded = decode_ruleset(&encode_ruleset(&file.ruleset)).unwrap();
                assert_eq!(
                    recorded.presentation.thermal, thermal,
                    "a recording keeps it"
                );
            }
            let mut file = fixture();
            file.ruleset = preset;
            let older = ruleset_at(&encode(&file), 40);
            let loaded = decode(&older).expect("version 40 loads").ruleset;
            assert_eq!(loaded, preset, "version 40 takes the look's column");
            let mut flown = encode_ruleset(&preset);
            flown.truncate(flown.len() - appended_since(40));
            flown[..2].copy_from_slice(&40u16.to_le_bytes());
            mesa_as_stored(&mut flown, 40);
            let replayed = decode_ruleset(&flown).expect("version 40 decodes");
            assert_eq!(replayed.presentation.thermal, preset.presentation.thermal);
        }
        // A Classic look with the modern sky and the spun rotor still takes
        // the whole picture.
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.presentation.sky = Presentation::ENHANCED.sky;
        file.ruleset.presentation.rotor = Presentation::ENHANCED.rotor;
        let older = ruleset_at(&encode(&file), 40);
        let loaded = decode(&older).expect("version 40 loads").ruleset;
        assert_eq!(loaded.presentation.thermal, Thermal::Whole);
        // No third value.
        let mut bad = encode_ruleset(&Ruleset::ENHANCED);
        let thermal = bad.len() - 1 - appended_since(41); // the bytes of 42 on follow it
        bad[thermal] = 2;
        assert!(decode_ruleset(&bad).is_err(), "2 is no value");
    }

    /// **Classic's soft pan** (version 36, V11; the owner's Q19 of stage 6,
    /// a correction): a Classic career saved before it, which stored the hard
    /// pan as its column, loads as Classic with the soft law; one whose other
    /// rules are Enhanced's keeps the hard pan it chose; at version 36 a
    /// stored hard pan is a choice and is kept.
    #[test]
    fn a_classic_career_saved_before_the_soft_pan_takes_it() {
        assert_eq!(Rules::CLASSIC.sound_pan, SoundPan::Soft);
        assert_eq!(Rules::ENHANCED.sound_pan, SoundPan::Soft);
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.rules.sound_pan = SoundPan::HardOver;
        for version in [18u16, 21, 29, 34] {
            // Version 34 stored the footing's column as 2 (3 is 35's).
            let mut then = file.clone();
            then.ruleset.rules.structure_footing = StructureFooting::SettledAll;
            let older = ruleset_at(&encode(&then), version);
            let loaded = decode(&older).expect("it loads").ruleset;
            assert_eq!(loaded.rules.sound_pan, SoundPan::Soft, "version {version}");
            assert_eq!(
                loaded.rules.preset(),
                crate::ruleset::Preset::Classic,
                "version {version}"
            );
        }
        let current = decode(&encode(&file)).expect("it loads").ruleset;
        assert_eq!(
            current.rules.sound_pan,
            SoundPan::HardOver,
            "a choice at 36"
        );
        file.ruleset = Ruleset::ENHANCED;
        file.ruleset.rules.sound_pan = SoundPan::HardOver;
        file.ruleset.rules.structure_footing = StructureFooting::SettledAll;
        let older = ruleset_at(&encode(&file), 34);
        let loaded = decode(&older).expect("it loads").ruleset;
        assert_eq!(
            loaded.rules.sound_pan,
            SoundPan::HardOver,
            "Enhanced's choice"
        );
    }

    /// **`buz1scn1`'s mesa mended** (version 44, a placeholder, W14, which
    /// appends no byte: 34's takes the value 2). A career saved at 34 to 43
    /// with 1 (lowered, the column of then) takes today's column, its preset
    /// unchanged; a recording made then replays on W12's lowered mesa, the
    /// rest as flown; at 44 each value keeps what it says; 2 is no value
    /// before 44.
    #[test]
    fn the_buz1_mesa_mends_from_its_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            assert_eq!(preset.rules.buz1_mesa, Buz1Mesa::Mended);
            let mut file = fixture();
            file.ruleset = preset;
            for value in [Buz1Mesa::Authored, Buz1Mesa::Lowered, Buz1Mesa::Mended] {
                file.ruleset.rules.buz1_mesa = value;
                let loaded = decode(&encode(&file)).expect("it loads").ruleset;
                assert_eq!(loaded.rules.buz1_mesa, value, "version 44 reads it");
                assert_eq!(
                    decode_ruleset(&encode_ruleset(&file.ruleset)).map(|r| r.rules.buz1_mesa),
                    Ok(value),
                    "a recording at 44 keeps it"
                );
            }
            // A career saved at 43 (as 34 to 43 wrote the column: 1) takes
            // the column, its preset unchanged.
            file.ruleset = preset;
            let older = ruleset_at(&encode(&file), 43);
            let loaded = decode(&older).expect("version 43 loads").ruleset;
            assert_eq!(loaded, preset, "version 43 takes the preset's column");
            // A recording at 43 that stored 1 replays on W12's lowered mesa,
            // the rest as flown; one that stored the tall mesa keeps it.
            let recorded = encode_ruleset(&preset);
            let at = recorded.len() - 1 - appended_since(34);
            assert_eq!(recorded[at], 2, "the mesa's byte");
            let mut flown = recorded.clone();
            flown.truncate(flown.len() - appended_since(43));
            flown[..2].copy_from_slice(&43u16.to_le_bytes());
            flown[at] = 1;
            let replayed = decode_ruleset(&flown).expect("version 43 decodes");
            assert_eq!(replayed.rules.buz1_mesa, Buz1Mesa::Lowered);
            assert_eq!(
                Rules {
                    buz1_mesa: preset.rules.buz1_mesa,
                    spawn_drop: preset.rules.spawn_drop,
                    manoeuvre_gate: preset.rules.manoeuvre_gate,
                    ai_steering: preset.rules.ai_steering,
                    objective_repairs: preset.rules.objective_repairs,
                    spawn_placement: preset.rules.spawn_placement,
                    obstacle_side: preset.rules.obstacle_side,
                    world_collision: preset.rules.world_collision,
                    ai_hold: preset.rules.ai_hold,
                    ai_reach: preset.rules.ai_reach,
                    splash_heat: preset.rules.splash_heat,
                    spawn_clear: preset.rules.spawn_clear,
                    unbound_targets: preset.rules.unbound_targets,
                    jump_landing: preset.rules.jump_landing,
                    craft_climb: preset.rules.craft_climb,
                    craft_patrol: preset.rules.craft_patrol,
                    craft_course: preset.rules.craft_course,
                    formation_frame: preset.rules.formation_frame,
                    flamer_heat_cap: preset.rules.flamer_heat_cap,
                    tank_drive: preset.rules.tank_drive,
                    tank_armour: preset.rules.tank_armour,
                    held_wake: preset.rules.held_wake,
                    craft_defence: preset.rules.craft_defence,
                    dependency_repairs: preset.rules.dependency_repairs,
                    spa3_pace: preset.rules.spa3_pace,
                    craft_trail: preset.rules.craft_trail,
                    player_attack: preset.rules.player_attack,
                    lbt_flee: preset.rules.lbt_flee,
                    debris_gravity: preset.rules.debris_gravity,
                    entry_flags: preset.rules.entry_flags,
                    debris_roof: preset.rules.debris_roof,
                    weapon_pace: preset.rules.weapon_pace,
                    roof_tiers: preset.rules.roof_tiers,
                    cosmetic_draws: preset.rules.cosmetic_draws,
                    jump_lift: preset.rules.jump_lift,
                    walkoff_push: preset.rules.walkoff_push,
                    missile_let_go: preset.rules.missile_let_go,
                    torso_draw: preset.rules.torso_draw,
                    thrown_muzzles: preset.rules.thrown_muzzles,
                    missing_muzzles: preset.rules.missing_muzzles,
                    mek_join: preset.rules.mek_join,
                    slope_pull: preset.rules.slope_pull,
                    missile_lead: preset.rules.missile_lead,
                    splash_crowd: preset.rules.splash_crowd,
                    turned_boxes: preset.rules.turned_boxes,
                    shot_ground: preset.rules.shot_ground,
                    actor_ground: preset.rules.actor_ground,
                    chassis_roots: preset.rules.chassis_roots,
                    state_entry: preset.rules.state_entry,
                    sheet_floats: preset.rules.sheet_floats,
                    path_clearance: preset.rules.path_clearance,
                    actor_rest: preset.rules.actor_rest,
                    missile_agility: preset.rules.missile_agility,
                    anti_missile: preset.rules.anti_missile,
                    slender_boxes: preset.rules.slender_boxes,
                    path_ground: preset.rules.path_ground,
                    lead_rise: preset.rules.lead_rise,
                    path_keep_off: preset.rules.path_keep_off,
                    stripped_wreck: preset.rules.stripped_wreck,
                    ai_lead: preset.rules.ai_lead,
                    ai_group_fire: preset.rules.ai_group_fire,
                    sealed_boxes: preset.rules.sealed_boxes,
                    landing: preset.rules.landing,
                    sealed_floor: preset.rules.sealed_floor,
                    open_boxes: preset.rules.open_boxes,
                    ai_backoff: preset.rules.ai_backoff,
                    ai_standoff: preset.rules.ai_standoff,
                    craft_routes: preset.rules.craft_routes,
                    group_keys: preset.rules.group_keys,
                    open_floor: preset.rules.open_floor,
                    open_probe: preset.rules.open_probe,
                    bot_react: preset.rules.bot_react,
                    machine_gun_rounds: preset.rules.machine_gun_rounds,
                    target_aim: preset.rules.target_aim,
                    hover_strafe: preset.rules.hover_strafe,
                    craft_spacing: preset.rules.craft_spacing,
                    trap_markers: preset.rules.trap_markers,
                    masc: preset.rules.masc,
                    hired_fighter: preset.rules.hired_fighter,
                    hired_conduct: preset.rules.hired_conduct,
                    hired_model: preset.rules.hired_model,
                    leader_selector: preset.rules.leader_selector,
                    craft_arrivals: preset.rules.craft_arrivals,
                    engine_loss: preset.rules.engine_loss,
                    arena_starts: preset.rules.arena_starts,
                    clan_jenner: preset.rules.clan_jenner,
                    scene_formations: preset.rules.scene_formations,
                    way_out: preset.rules.way_out,
                    wake_together: preset.rules.wake_together,
                    quick_start: preset.rules.quick_start,
                    range_falloff: preset.rules.range_falloff,
                    long_fire: preset.rules.long_fire,
                    ..replayed.rules
                },
                preset.rules,
                "the rest as recorded"
            );
            flown[at] = 0;
            assert_eq!(
                decode_ruleset(&flown).map(|r| r.rules.buz1_mesa),
                Ok(Buz1Mesa::Authored)
            );
            // 2 is no value before 44.
            flown[at] = 2;
            assert!(decode_ruleset(&flown).is_err(), "2 is no value at 43");
        }
    }

    /// **Every structure of the table settled** (version 33, W11, which
    /// appends no byte: 31's takes the value 2). A career saved at 31 or 32
    /// with 1 (settled, the column of then) takes today's column, its preset
    /// unchanged; a recording made then replays with sig2's plant alone
    /// settled, the rest as flown; 0 stays authored either way; 2 is no
    /// value before 33, and each of the three survives today's version.
    #[test]
    fn every_structure_settles_from_its_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let mut file = fixture();
            for footing in [
                StructureFooting::Authored,
                StructureFooting::Settled,
                StructureFooting::SettledAll,
                StructureFooting::SettledDoubtful,
            ] {
                file.ruleset = preset;
                file.ruleset.rules.structure_footing = footing;
                let loaded = decode(&encode(&file)).expect("it loads").ruleset;
                assert_eq!(loaded.rules.structure_footing, footing, "today's version");
                let recorded = encode_ruleset(&file.ruleset);
                assert_eq!(
                    decode_ruleset(&recorded).map(|r| r.rules.structure_footing),
                    Ok(footing),
                    "a recording at today's version"
                );
            }
            file.ruleset = preset;
            let current = encode(&file);
            let recorded = encode_ruleset(&preset);
            // The footing's byte stands before V10's two from version 32,
            // W12's one from version 34 and V11's three from version 36.
            let after = |version: u16| match version {
                161.. => 104,
                160 => 103,
                159 => 102,
                158 => 101,
                157 => 100,
                156 => 99,
                155 => 98,
                154 => 97,
                153 => 96,
                152 => 95,
                151 => 94,
                150 => 93,
                149 => 92,
                147..=148 => 91,
                146 => 90,
                145 => 89,
                143..=144 => 88,
                141..=142 => 87,
                138..=140 => 86,
                136..=137 => 85,
                132..=135 => 84,
                131 => 83,
                129..=130 => 82,
                126..=128 => 81,
                125 => 80,
                124 => 79,
                123 => 78,
                122 => 77,
                121 => 76,
                120 => 75,
                119 => 74,
                118 => 73,
                117 => 72,
                116 => 71,
                115 => 70,
                114 => 69,
                113 => 68,
                112 => 67,
                111 => 66,
                110 => 65,
                109 => 64,
                108 => 63,
                107 => 62,
                106 => 61,
                105 => 60,
                104 => 59,
                102 | 103 => 58,
                101 => 57,
                100 => 56,
                99 => 55,
                98 => 54,
                97 => 53,
                95..=96 => 52,
                94 => 50,
                93 => 49,
                89..=92 => 48,
                84..=88 => 47,
                83 => 46,
                82 => 45,
                81 => 44,
                78..=80 => 43,
                77 => 42,
                74..=76 => 41,
                72..=73 => 40,
                71 => 39,
                70 => 38,
                69 => 37,
                68 => 36,
                67 => 35,
                66 => 33,
                65 => 31,
                64 => 30,
                63 => 29,
                62 => 26,
                61 => 25,
                60 => 24,
                59 => 23,
                57 | 58 => 22,
                56 => 21,
                55 => 20,
                54 => 19,
                52 | 53 => 17,
                50 | 51 => 16,
                49 => 15,
                46..=48 => 14,
                43..=45 => 13,
                41 | 42 => 11,
                40 => 10,
                39 => 9,
                38 => 8,
                37 => 7,
                36 => 6,
                34 | 35 => 3,
                32 | 33 => 2,
                _ => 0,
            };
            assert_eq!(recorded[recorded.len() - 1 - after(RULESET_VERSION)], 3);
            for version in [31u16, 32] {
                // The byte as version 31 and 32 wrote the column: 1.
                let older = ruleset_at(&current, version);
                let mut career = Vec::new();
                let mut at = 0;
                while at < older.len() {
                    let tag: [u8; 4] = older[at..at + 4].try_into().unwrap();
                    let len =
                        u32::from_le_bytes(older[at + 4..at + 8].try_into().unwrap()) as usize;
                    let mut body = older[at + 8..at + 8 + len].to_vec();
                    if tag == TAG_RULESET {
                        let footing = body.len() - 1 - after(version);
                        assert_eq!(body[footing], 3, "today's column");
                        body[footing] = 1;
                    }
                    push_chunk(&mut career, tag, &body);
                    at += 8 + len;
                }
                let loaded = decode(&career).expect("an older career loads").ruleset;
                assert_eq!(
                    loaded, preset,
                    "version {version} takes the preset's column"
                );
                let mut flown = recorded.clone();
                flown.truncate(flown.len() - appended_since(version));
                flown[..2].copy_from_slice(&version.to_le_bytes());
                mesa_as_stored(&mut flown, version);
                let footing = flown.len() - 1 - after(version);
                flown[footing] = 1;
                let replayed = decode_ruleset(&flown).expect("an older recording decodes");
                assert_eq!(
                    replayed.rules.structure_footing,
                    StructureFooting::Settled,
                    "version {version}: sig2's plant alone"
                );
                assert_eq!(
                    Rules {
                        structure_footing: preset.rules.structure_footing,
                        flyer_wrecks: preset.rules.flyer_wrecks,
                        walk_off: preset.rules.walk_off,
                        buz1_mesa: preset.rules.buz1_mesa,
                        splash_centre: preset.rules.splash_centre,
                        wreck_burn: preset.rules.wreck_burn,
                        ai_probe: preset.rules.ai_probe,
                        path_repairs: preset.rules.path_repairs,
                        actor_gravity: preset.rules.actor_gravity,
                        spa2_repairs: preset.rules.spa2_repairs,
                        spawn_drop: preset.rules.spawn_drop,
                        manoeuvre_gate: preset.rules.manoeuvre_gate,
                        ai_steering: preset.rules.ai_steering,
                        objective_repairs: preset.rules.objective_repairs,
                        spawn_placement: preset.rules.spawn_placement,
                        obstacle_side: preset.rules.obstacle_side,
                        world_collision: preset.rules.world_collision,
                        ai_hold: preset.rules.ai_hold,
                        ai_reach: preset.rules.ai_reach,
                        splash_heat: preset.rules.splash_heat,
                        spawn_clear: preset.rules.spawn_clear,
                        unbound_targets: preset.rules.unbound_targets,
                        jump_landing: preset.rules.jump_landing,
                        craft_climb: preset.rules.craft_climb,
                        craft_patrol: preset.rules.craft_patrol,
                        craft_course: preset.rules.craft_course,
                        formation_frame: preset.rules.formation_frame,
                        flamer_heat_cap: preset.rules.flamer_heat_cap,
                        tank_drive: preset.rules.tank_drive,
                        tank_armour: preset.rules.tank_armour,
                        held_wake: preset.rules.held_wake,
                        craft_defence: preset.rules.craft_defence,
                        dependency_repairs: preset.rules.dependency_repairs,
                        spa3_pace: preset.rules.spa3_pace,
                        craft_trail: preset.rules.craft_trail,
                        player_attack: preset.rules.player_attack,
                        lbt_flee: preset.rules.lbt_flee,
                        debris_gravity: preset.rules.debris_gravity,
                        entry_flags: preset.rules.entry_flags,
                        debris_roof: preset.rules.debris_roof,
                        weapon_pace: preset.rules.weapon_pace,
                        roof_tiers: preset.rules.roof_tiers,
                        cosmetic_draws: preset.rules.cosmetic_draws,
                        jump_lift: preset.rules.jump_lift,
                        walkoff_push: preset.rules.walkoff_push,
                        missile_let_go: preset.rules.missile_let_go,
                        torso_draw: preset.rules.torso_draw,
                        thrown_muzzles: preset.rules.thrown_muzzles,
                        missing_muzzles: preset.rules.missing_muzzles,
                        mek_join: preset.rules.mek_join,
                        slope_pull: preset.rules.slope_pull,
                        missile_lead: preset.rules.missile_lead,
                        splash_crowd: preset.rules.splash_crowd,
                        turned_boxes: preset.rules.turned_boxes,
                        shot_ground: preset.rules.shot_ground,
                        actor_ground: preset.rules.actor_ground,
                        chassis_roots: preset.rules.chassis_roots,
                        state_entry: preset.rules.state_entry,
                        sheet_floats: preset.rules.sheet_floats,
                        path_clearance: preset.rules.path_clearance,
                        actor_rest: preset.rules.actor_rest,
                        missile_agility: preset.rules.missile_agility,
                        anti_missile: preset.rules.anti_missile,
                        slender_boxes: preset.rules.slender_boxes,
                        path_ground: preset.rules.path_ground,
                        lead_rise: preset.rules.lead_rise,
                        path_keep_off: preset.rules.path_keep_off,
                        stripped_wreck: preset.rules.stripped_wreck,
                        ai_lead: preset.rules.ai_lead,
                        ai_group_fire: preset.rules.ai_group_fire,
                        sealed_boxes: preset.rules.sealed_boxes,
                        landing: preset.rules.landing,
                        sealed_floor: preset.rules.sealed_floor,
                        open_boxes: preset.rules.open_boxes,
                        ai_backoff: preset.rules.ai_backoff,
                        ai_standoff: preset.rules.ai_standoff,
                        craft_routes: preset.rules.craft_routes,
                        group_keys: preset.rules.group_keys,
                        open_floor: preset.rules.open_floor,
                        open_probe: preset.rules.open_probe,
                        bot_react: preset.rules.bot_react,
                        machine_gun_rounds: preset.rules.machine_gun_rounds,
                        target_aim: preset.rules.target_aim,
                        hover_strafe: preset.rules.hover_strafe,
                        craft_spacing: preset.rules.craft_spacing,
                        trap_markers: preset.rules.trap_markers,
                        masc: preset.rules.masc,
                        hired_fighter: preset.rules.hired_fighter,
                        hired_conduct: preset.rules.hired_conduct,
                        hired_model: preset.rules.hired_model,
                        leader_selector: preset.rules.leader_selector,
                        craft_arrivals: preset.rules.craft_arrivals,
                        engine_loss: preset.rules.engine_loss,
                        arena_starts: preset.rules.arena_starts,
                        clan_jenner: preset.rules.clan_jenner,
                        scene_formations: preset.rules.scene_formations,
                        way_out: preset.rules.way_out,
                        wake_together: preset.rules.wake_together,
                        quick_start: preset.rules.quick_start,
                        range_falloff: preset.rules.range_falloff,
                        long_fire: preset.rules.long_fire,
                        difficulty: preset.rules.difficulty,
                        splash_sphere: preset.rules.splash_sphere,
                        ..replayed.rules
                    },
                    preset.rules,
                    "version {version}: the rest as recorded"
                );
                flown[footing] = 0;
                assert_eq!(
                    decode_ruleset(&flown).map(|r| r.rules.structure_footing),
                    Ok(StructureFooting::Authored),
                    "version {version}: authored stays"
                );
                flown[footing] = 2;
                assert!(
                    decode_ruleset(&flown).is_err(),
                    "version {version} has no third value"
                );
            }
        }
    }

    /// **The wol trees and gra1's boat settled with the table** (version 35,
    /// W13, which appends no byte: 31's takes the value 3). A career saved at
    /// 33 or 34 with 2 (the column of then) takes today's column, its preset
    /// unchanged; a recording made then replays with the census's table
    /// alone, the rest as flown; 3 is no value before 35.
    #[test]
    fn the_trees_and_the_boat_settle_from_their_own_version() {
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let mut file = fixture();
            file.ruleset = preset;
            let current = encode(&file);
            let recorded = encode_ruleset(&preset);
            for version in [33u16, 34] {
                // The footing's byte stands before V10's two (32) and, from
                // 34, W12's one.
                let after = if version >= 34 { 3 } else { 2 };
                let older = ruleset_at(&current, version);
                let mut career = Vec::new();
                let mut at = 0;
                while at < older.len() {
                    let tag: [u8; 4] = older[at..at + 4].try_into().unwrap();
                    let len =
                        u32::from_le_bytes(older[at + 4..at + 8].try_into().unwrap()) as usize;
                    let mut body = older[at + 8..at + 8 + len].to_vec();
                    if tag == TAG_RULESET {
                        let footing = body.len() - 1 - after;
                        assert_eq!(body[footing], 3, "today's column");
                        body[footing] = 2;
                    }
                    push_chunk(&mut career, tag, &body);
                    at += 8 + len;
                }
                let loaded = decode(&career).expect("an older career loads").ruleset;
                assert_eq!(
                    loaded, preset,
                    "version {version} takes the preset's column"
                );
                let mut flown = recorded.clone();
                flown.truncate(flown.len() - appended_since(version));
                flown[..2].copy_from_slice(&version.to_le_bytes());
                mesa_as_stored(&mut flown, version);
                let footing = flown.len() - 1 - after;
                flown[footing] = 2;
                let replayed = decode_ruleset(&flown).expect("an older recording decodes");
                assert_eq!(
                    replayed.rules.structure_footing,
                    StructureFooting::SettledAll,
                    "version {version}: the census's table alone"
                );
                assert_eq!(
                    Rules {
                        structure_footing: preset.rules.structure_footing,
                        buz1_mesa: preset.rules.buz1_mesa,
                        splash_centre: preset.rules.splash_centre,
                        wreck_burn: preset.rules.wreck_burn,
                        ai_probe: preset.rules.ai_probe,
                        path_repairs: preset.rules.path_repairs,
                        actor_gravity: preset.rules.actor_gravity,
                        spa2_repairs: preset.rules.spa2_repairs,
                        spawn_drop: preset.rules.spawn_drop,
                        manoeuvre_gate: preset.rules.manoeuvre_gate,
                        ai_steering: preset.rules.ai_steering,
                        objective_repairs: preset.rules.objective_repairs,
                        spawn_placement: preset.rules.spawn_placement,
                        obstacle_side: preset.rules.obstacle_side,
                        world_collision: preset.rules.world_collision,
                        ai_hold: preset.rules.ai_hold,
                        ai_reach: preset.rules.ai_reach,
                        splash_heat: preset.rules.splash_heat,
                        spawn_clear: preset.rules.spawn_clear,
                        unbound_targets: preset.rules.unbound_targets,
                        jump_landing: preset.rules.jump_landing,
                        craft_climb: preset.rules.craft_climb,
                        craft_patrol: preset.rules.craft_patrol,
                        craft_course: preset.rules.craft_course,
                        formation_frame: preset.rules.formation_frame,
                        flamer_heat_cap: preset.rules.flamer_heat_cap,
                        tank_drive: preset.rules.tank_drive,
                        tank_armour: preset.rules.tank_armour,
                        held_wake: preset.rules.held_wake,
                        craft_defence: preset.rules.craft_defence,
                        dependency_repairs: preset.rules.dependency_repairs,
                        spa3_pace: preset.rules.spa3_pace,
                        craft_trail: preset.rules.craft_trail,
                        player_attack: preset.rules.player_attack,
                        lbt_flee: preset.rules.lbt_flee,
                        debris_gravity: preset.rules.debris_gravity,
                        entry_flags: preset.rules.entry_flags,
                        debris_roof: preset.rules.debris_roof,
                        weapon_pace: preset.rules.weapon_pace,
                        roof_tiers: preset.rules.roof_tiers,
                        cosmetic_draws: preset.rules.cosmetic_draws,
                        jump_lift: preset.rules.jump_lift,
                        walkoff_push: preset.rules.walkoff_push,
                        missile_let_go: preset.rules.missile_let_go,
                        torso_draw: preset.rules.torso_draw,
                        thrown_muzzles: preset.rules.thrown_muzzles,
                        missing_muzzles: preset.rules.missing_muzzles,
                        mek_join: preset.rules.mek_join,
                        slope_pull: preset.rules.slope_pull,
                        missile_lead: preset.rules.missile_lead,
                        splash_crowd: preset.rules.splash_crowd,
                        turned_boxes: preset.rules.turned_boxes,
                        shot_ground: preset.rules.shot_ground,
                        actor_ground: preset.rules.actor_ground,
                        chassis_roots: preset.rules.chassis_roots,
                        state_entry: preset.rules.state_entry,
                        sheet_floats: preset.rules.sheet_floats,
                        path_clearance: preset.rules.path_clearance,
                        actor_rest: preset.rules.actor_rest,
                        missile_agility: preset.rules.missile_agility,
                        anti_missile: preset.rules.anti_missile,
                        slender_boxes: preset.rules.slender_boxes,
                        path_ground: preset.rules.path_ground,
                        lead_rise: preset.rules.lead_rise,
                        path_keep_off: preset.rules.path_keep_off,
                        stripped_wreck: preset.rules.stripped_wreck,
                        ai_lead: preset.rules.ai_lead,
                        ai_group_fire: preset.rules.ai_group_fire,
                        sealed_boxes: preset.rules.sealed_boxes,
                        landing: preset.rules.landing,
                        sealed_floor: preset.rules.sealed_floor,
                        open_boxes: preset.rules.open_boxes,
                        ai_backoff: preset.rules.ai_backoff,
                        ai_standoff: preset.rules.ai_standoff,
                        craft_routes: preset.rules.craft_routes,
                        group_keys: preset.rules.group_keys,
                        open_floor: preset.rules.open_floor,
                        open_probe: preset.rules.open_probe,
                        bot_react: preset.rules.bot_react,
                        machine_gun_rounds: preset.rules.machine_gun_rounds,
                        target_aim: preset.rules.target_aim,
                        hover_strafe: preset.rules.hover_strafe,
                        craft_spacing: preset.rules.craft_spacing,
                        trap_markers: preset.rules.trap_markers,
                        masc: preset.rules.masc,
                        hired_fighter: preset.rules.hired_fighter,
                        hired_conduct: preset.rules.hired_conduct,
                        hired_model: preset.rules.hired_model,
                        leader_selector: preset.rules.leader_selector,
                        craft_arrivals: preset.rules.craft_arrivals,
                        engine_loss: preset.rules.engine_loss,
                        arena_starts: preset.rules.arena_starts,
                        clan_jenner: preset.rules.clan_jenner,
                        scene_formations: preset.rules.scene_formations,
                        way_out: preset.rules.way_out,
                        wake_together: preset.rules.wake_together,
                        quick_start: preset.rules.quick_start,
                        range_falloff: preset.rules.range_falloff,
                        long_fire: preset.rules.long_fire,
                        difficulty: preset.rules.difficulty,
                        splash_sphere: preset.rules.splash_sphere,
                        ..replayed.rules
                    },
                    preset.rules,
                    "version {version}: the rest as recorded"
                );
                flown[footing] = 3;
                assert!(
                    decode_ruleset(&flown).is_err(),
                    "version {version} has no fourth value"
                );
            }
        }
    }

    /// **The footing's byte in a ruleset body cut back to `version`** (31 on):
    /// it stands before the bytes of 32 and after (V10's two, W12's one).
    fn footing_index(len: usize, version: u16) -> usize {
        len - 1 - (appended_since(31) - appended_since(version))
    }

    /// A `RULE` chunk cut back to `version` with `buz1scn1`'s mesa as that
    /// version stored it: its third value (mended, 2) is version 44's; from
    /// 34 to 43 the column was lowered (1).
    fn mesa_as_stored(flown: &mut [u8], version: u16) {
        if (34..44).contains(&version) {
            let at = flown.len() - 1 - (appended_since(34) - appended_since(version));
            if flown[at] == 2 {
                flown[at] = 1;
            }
        }
    }

    /// **The original's difficulty** (version 39, D6; a placeholder): every
    /// level round-trips, in a career and a recording; a career saved before
    /// it takes MEDIUM, its preset unchanged; **an Enhanced career that
    /// stored 2.0 takes 1.0 with it**, and since version 40 a Custom one too
    /// (D7; [`a_career_saved_before_40_that_stored_2_takes_1`]), and one
    /// saved at 40 keeps whatever it stored; a recording made before it
    /// replays with no multiplier and the durability it stored; no fifth
    /// value.
    #[test]
    fn the_difficulty_loads_from_its_own_version() {
        for level in [
            Difficulty::Easy,
            Difficulty::Medium,
            Difficulty::Hard,
            Difficulty::Unscaled,
        ] {
            let mut file = fixture();
            file.ruleset.rules.difficulty = level;
            let loaded = decode(&encode(&file)).expect("version 40 loads").ruleset;
            assert_eq!(loaded.rules.difficulty, level, "a career keeps it");
            assert_eq!(
                decode_ruleset(&encode_ruleset(&file.ruleset)).map(|r| r.rules.difficulty),
                Ok(level),
                "a recording at 40 keeps it"
            );
        }
        // A career saved at 37 in either column takes MEDIUM and its preset.
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            let mut file = fixture();
            file.ruleset = preset;
            let loaded = decode(&ruleset_at(&encode(&file), 37))
                .expect("37 loads")
                .ruleset;
            assert_eq!(loaded, preset, "version 37 takes the column");
            assert_eq!(loaded.rules.difficulty, Difficulty::Medium);
        }
        // **The old Enhanced career**: 2.0 stored at 37, 1.0 with MEDIUM now.
        let old_enhanced = Ruleset {
            rules: Rules {
                durability_scale: 2.0,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        };
        let mut file = fixture();
        file.ruleset = old_enhanced;
        let loaded = decode(&ruleset_at(&encode(&file), 37))
            .expect("37 loads")
            .ruleset;
        assert_eq!(
            loaded,
            Ruleset::ENHANCED,
            "2.0 becomes 1.0, the preset Enhanced"
        );
        assert_eq!(loaded.rules.durability_scale, 1.0);
        // The same bytes at 40 keep 2.0: a correction at the version only.
        let kept = decode(&encode(&file)).expect("40 loads").ruleset;
        assert_eq!(
            kept.rules.durability_scale, 2.0,
            "a 40 save keeps what it chose"
        );
        // A Custom career at 2.0 kept it before version 40; it takes 1.0
        // since (D7), with MEDIUM, the rest as stored.
        let custom = Ruleset {
            rules: Rules {
                durability_scale: 2.0,
                leg_loss: LegLoss::PerHitDraw,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        };
        file.ruleset = custom;
        let loaded = decode(&ruleset_at(&encode(&file), 37))
            .expect("37 loads")
            .ruleset;
        assert_eq!(
            loaded.rules,
            Rules {
                durability_scale: 1.0,
                ..custom.rules
            },
            "a Custom career's 2.0 takes 1.0"
        );
        // **A recording at 37** replays with no multiplier and its stored 2.0.
        let mut flown = encode_ruleset(&old_enhanced);
        flown.truncate(flown.len() - appended_since(37));
        flown[..2].copy_from_slice(&37u16.to_le_bytes());
        mesa_as_stored(&mut flown, 37);
        let replayed = decode_ruleset(&flown).expect("version 37 decodes");
        assert_eq!(replayed.rules.difficulty, Difficulty::Unscaled);
        assert_eq!(replayed.rules.durability_scale, 2.0, "as flown");
        assert_eq!(
            Rules {
                difficulty: Difficulty::Medium,
                splash_sphere: old_enhanced.rules.splash_sphere,
                path_repairs: old_enhanced.rules.path_repairs,
                actor_gravity: old_enhanced.rules.actor_gravity,
                spa2_repairs: old_enhanced.rules.spa2_repairs,
                buz1_mesa: old_enhanced.rules.buz1_mesa,
                spawn_drop: old_enhanced.rules.spawn_drop,
                manoeuvre_gate: old_enhanced.rules.manoeuvre_gate,
                ai_steering: old_enhanced.rules.ai_steering,
                objective_repairs: old_enhanced.rules.objective_repairs,
                spawn_placement: old_enhanced.rules.spawn_placement,
                obstacle_side: old_enhanced.rules.obstacle_side,
                world_collision: old_enhanced.rules.world_collision,
                ai_hold: old_enhanced.rules.ai_hold,
                ai_reach: old_enhanced.rules.ai_reach,
                splash_heat: old_enhanced.rules.splash_heat,
                spawn_clear: old_enhanced.rules.spawn_clear,
                unbound_targets: old_enhanced.rules.unbound_targets,
                jump_landing: old_enhanced.rules.jump_landing,
                craft_climb: old_enhanced.rules.craft_climb,
                craft_patrol: old_enhanced.rules.craft_patrol,
                craft_course: old_enhanced.rules.craft_course,
                formation_frame: old_enhanced.rules.formation_frame,
                flamer_heat_cap: old_enhanced.rules.flamer_heat_cap,
                tank_drive: old_enhanced.rules.tank_drive,
                tank_armour: old_enhanced.rules.tank_armour,
                held_wake: old_enhanced.rules.held_wake,
                craft_defence: old_enhanced.rules.craft_defence,
                dependency_repairs: old_enhanced.rules.dependency_repairs,
                spa3_pace: old_enhanced.rules.spa3_pace,
                craft_trail: old_enhanced.rules.craft_trail,
                player_attack: old_enhanced.rules.player_attack,
                lbt_flee: old_enhanced.rules.lbt_flee,
                debris_gravity: old_enhanced.rules.debris_gravity,
                entry_flags: old_enhanced.rules.entry_flags,
                debris_roof: old_enhanced.rules.debris_roof,
                weapon_pace: old_enhanced.rules.weapon_pace,
                roof_tiers: old_enhanced.rules.roof_tiers,
                cosmetic_draws: old_enhanced.rules.cosmetic_draws,
                jump_lift: old_enhanced.rules.jump_lift,
                walkoff_push: old_enhanced.rules.walkoff_push,
                missile_let_go: old_enhanced.rules.missile_let_go,
                torso_draw: old_enhanced.rules.torso_draw,
                thrown_muzzles: old_enhanced.rules.thrown_muzzles,
                missing_muzzles: old_enhanced.rules.missing_muzzles,
                mek_join: old_enhanced.rules.mek_join,
                slope_pull: old_enhanced.rules.slope_pull,
                missile_lead: old_enhanced.rules.missile_lead,
                splash_crowd: old_enhanced.rules.splash_crowd,
                turned_boxes: old_enhanced.rules.turned_boxes,
                shot_ground: old_enhanced.rules.shot_ground,
                actor_ground: old_enhanced.rules.actor_ground,
                chassis_roots: old_enhanced.rules.chassis_roots,
                state_entry: old_enhanced.rules.state_entry,
                sheet_floats: old_enhanced.rules.sheet_floats,
                path_clearance: old_enhanced.rules.path_clearance,
                actor_rest: old_enhanced.rules.actor_rest,
                missile_agility: old_enhanced.rules.missile_agility,
                anti_missile: old_enhanced.rules.anti_missile,
                slender_boxes: old_enhanced.rules.slender_boxes,
                path_ground: old_enhanced.rules.path_ground,
                lead_rise: old_enhanced.rules.lead_rise,
                path_keep_off: old_enhanced.rules.path_keep_off,
                stripped_wreck: old_enhanced.rules.stripped_wreck,
                ai_lead: old_enhanced.rules.ai_lead,
                ai_group_fire: old_enhanced.rules.ai_group_fire,
                sealed_boxes: old_enhanced.rules.sealed_boxes,
                landing: old_enhanced.rules.landing,
                sealed_floor: old_enhanced.rules.sealed_floor,
                open_boxes: old_enhanced.rules.open_boxes,
                ai_backoff: old_enhanced.rules.ai_backoff,
                ai_standoff: old_enhanced.rules.ai_standoff,
                craft_routes: old_enhanced.rules.craft_routes,
                group_keys: old_enhanced.rules.group_keys,
                open_floor: old_enhanced.rules.open_floor,
                open_probe: old_enhanced.rules.open_probe,
                bot_react: old_enhanced.rules.bot_react,
                machine_gun_rounds: old_enhanced.rules.machine_gun_rounds,
                target_aim: old_enhanced.rules.target_aim,
                hover_strafe: old_enhanced.rules.hover_strafe,
                craft_spacing: old_enhanced.rules.craft_spacing,
                trap_markers: old_enhanced.rules.trap_markers,
                masc: old_enhanced.rules.masc,
                hired_fighter: old_enhanced.rules.hired_fighter,
                hired_conduct: old_enhanced.rules.hired_conduct,
                hired_model: old_enhanced.rules.hired_model,
                leader_selector: old_enhanced.rules.leader_selector,
                craft_arrivals: old_enhanced.rules.craft_arrivals,
                engine_loss: old_enhanced.rules.engine_loss,
                arena_starts: old_enhanced.rules.arena_starts,
                clan_jenner: old_enhanced.rules.clan_jenner,
                scene_formations: old_enhanced.rules.scene_formations,
                way_out: old_enhanced.rules.way_out,
                wake_together: old_enhanced.rules.wake_together,
                quick_start: old_enhanced.rules.quick_start,
                range_falloff: old_enhanced.rules.range_falloff,
                long_fire: old_enhanced.rules.long_fire,
                ..replayed.rules
            },
            old_enhanced.rules,
            "the rest as recorded"
        );
        // No fifth value.
        let mut bad = encode_ruleset(&Ruleset::ENHANCED);
        let level = bad.len() - 1 - appended_since(39); // the bytes of 40 on follow it
        bad[level] = 4;
        assert!(decode_ruleset(&bad).is_err(), "4 is no value");
    }

    /// **A career saved before version 40 that stored 2.0 takes 1.0** (D7;
    /// the owner's Q2 of stage 7, "Yes, the same as enhanced."), whatever its
    /// other rules, so armour never stacks on the difficulty. At 39: an
    /// Enhanced career (1.0) and a Classic one (1.0) load unchanged; one with
    /// Enhanced's rules and 2.0 loads Enhanced; a Custom one (a rule moved)
    /// loads 1.0 and stays Custom; one with Classic's rules and 2.0 loads
    /// Classic, at 39 and at 30 alike (the columns a predated setting takes
    /// are Classic's too). Any other factor is kept; a career saved at 40
    /// keeps 2.0; a recording keeps what it was flown with.
    #[test]
    fn a_career_saved_before_40_that_stored_2_takes_1() {
        use crate::ruleset::Preset;
        let career_at = |rules: Rules, version: u16| {
            let mut file = fixture();
            let classic_like = Rules {
                durability_scale: 1.0,
                ..rules
            } == Rules::CLASSIC;
            let look = if classic_like {
                Ruleset::CLASSIC
            } else {
                Ruleset::ENHANCED
            };
            file.ruleset = Ruleset { rules, ..look };
            let bytes = encode(&file);
            let bytes = if version == RULESET_VERSION {
                bytes
            } else {
                ruleset_at(&bytes, version)
            };
            decode(&bytes).expect("it loads").ruleset.rules
        };
        let with = |factor: f32, rules: Rules| Rules {
            durability_scale: factor,
            ..rules
        };
        let custom = Rules {
            leg_loss: LegLoss::PerHitDraw,
            ..Rules::ENHANCED
        };
        assert_eq!(custom.preset(), Preset::Custom);
        // At 39, the columns as they are load unchanged.
        assert_eq!(career_at(Rules::ENHANCED, 39), Rules::ENHANCED, "Enhanced");
        assert_eq!(career_at(Rules::CLASSIC, 39), Rules::CLASSIC, "Classic");
        assert_eq!(career_at(custom, 39), custom, "Custom at 1.0");
        // 2.0 at 39: every one takes 1.0.
        assert_eq!(
            career_at(with(2.0, Rules::ENHANCED), 39),
            Rules::ENHANCED,
            "Enhanced's rules at 2.0 load Enhanced"
        );
        let moved = career_at(with(2.0, custom), 39);
        assert_eq!(moved, custom, "a Custom career at 2.0 takes 1.0");
        assert_eq!(moved.preset(), Preset::Custom, "and stays Custom");
        assert_eq!(
            career_at(with(2.0, Rules::CLASSIC), 39),
            Rules::CLASSIC,
            "Classic's rules at 2.0 load Classic"
        );
        // An older Classic career at 2.0 takes Classic's columns for the
        // settings it predates.
        let at_30 = career_at(with(2.0, Rules::CLASSIC), 30);
        assert_eq!(at_30.durability_scale, 1.0);
        assert_eq!(at_30.preset(), Preset::Classic, "{at_30:?}");
        // Any other factor is kept.
        assert_eq!(career_at(with(1.5, custom), 39), with(1.5, custom), "1.5");
        assert_eq!(career_at(with(3.0, custom), 39), with(3.0, custom), "3.0");
        // At 40 a career keeps what it stores.
        assert_eq!(
            career_at(with(2.0, custom), RULESET_VERSION),
            with(2.0, custom),
            "a 40 save keeps 2.0"
        );
        assert_eq!(
            career_at(with(2.0, Rules::ENHANCED), RULESET_VERSION).durability_scale,
            2.0
        );
        // A recording at 39 keeps the 2.0 it was flown with.
        let mut flown = encode_ruleset(&Ruleset {
            rules: with(2.0, custom),
            ..Ruleset::ENHANCED
        });
        flown.truncate(flown.len() - appended_since(39));
        flown[..2].copy_from_slice(&39u16.to_le_bytes());
        mesa_as_stored(&mut flown, 39);
        let replayed = decode_ruleset(&flown).expect("version 39 decodes");
        assert_eq!(replayed.rules.durability_scale, 2.0, "as flown");
    }

    /// **The owner's own saves, loaded** (D6's evidence, not a check): each
    /// file in the folder `MERCS_SAVES_CENSUS` names, with the preset, the
    /// durability and the difficulty it loads with. Copy the saves first;
    /// this only reads.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "reads the folder MERCS_SAVES_CENSUS names"]
    fn census_of_a_folder_of_saves() {
        let Some(dir) = std::env::var_os("MERCS_SAVES_CENSUS") else {
            return;
        };
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .expect("the folder reads")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        paths.sort();
        for path in paths {
            let bytes = std::fs::read(&path).expect("the file reads");
            match decode(&bytes) {
                Ok(file) => println!(
                    "{}: {:?}, durability {}, {:?}",
                    path.display(),
                    file.ruleset.rules.preset(),
                    file.ruleset.rules.durability_scale,
                    file.ruleset.rules.difficulty
                ),
                Err(error) => println!("{}: {error:?}", path.display()),
            }
        }
    }

    /// **Enhanced's Mech models moved to the remade** (version 51, B13, which
    /// appends nothing), **and the careers on Enhanced's column with them**
    /// (the owner's Q22 of stage 9, B14): a new Enhanced career stores the
    /// remade; **an Enhanced career saved before 51**, its version 9 byte the
    /// archive's as a build before 51 wrote it, **loads with the remade and
    /// reads as Enhanced**; one whose presentation was Custom when saved
    /// keeps the archive's it stored, as does anything saved at 51 or later;
    /// the presentation answers for itself, so Classic rules under
    /// Enhanced's picture move too. One saved before 9 stored nothing and
    /// takes its preset's column, its preset unchanged; a recording made
    /// before 9 replays with the archive's, and a later one keeps what it
    /// stored. Classic is the archive's throughout.
    #[test]
    fn the_mech_models_load_as_stored_and_enhanced_s_column_is_the_remade() {
        use crate::ruleset::Preset;
        let mut file = fixture();
        file.ruleset = Ruleset::ENHANCED;
        let today = encode(&file);
        assert_eq!(
            decode(&today)
                .expect("it loads")
                .ruleset
                .presentation
                .mech_models,
            MechModels::Remade,
            "this version's Enhanced career"
        );
        // A save cut back to `version` with version 9's byte 0, the
        // archive's, as a build before 51 wrote an Enhanced career's.
        let as_stored = |encoded: &[u8], version: u16| {
            let mut bytes = ruleset_at(encoded, version);
            let mut at = 0;
            while bytes[at..at + 4] != TAG_RULESET {
                at += 8 + u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            }
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            let byte = at + 8 + len - 1 - (appended_since(9) - appended_since(version));
            assert_eq!(bytes[byte], 1, "version 9's byte, the remade as encoded");
            bytes[byte] = 0;
            bytes
        };
        // The B14 case: an Enhanced career of 9 to 50 moves to the remade.
        for version in [50u16, 41, 29, 22, 10, 9] {
            let loaded = decode(&as_stored(&today, version))
                .expect("an older Enhanced career loads")
                .ruleset;
            assert_eq!(
                loaded.presentation.mech_models,
                MechModels::Remade,
                "version {version}: moved to the remade"
            );
            assert_eq!(loaded.presentation.preset(), Preset::Enhanced);
            assert_eq!(loaded, Ruleset::ENHANCED, "version {version}");
        }
        // Saved at 51 or later with the archive's: chosen, so kept (a Custom
        // presentation, as it was when saved).
        for version in [RULESET_VERSION, 52, 51] {
            let loaded = decode(&as_stored(&today, version))
                .expect("a newer career loads")
                .ruleset;
            assert_eq!(
                loaded.presentation.mech_models,
                MechModels::Archive,
                "version {version} keeps the archive's it chose"
            );
            assert_eq!(loaded.presentation.preset(), Preset::Custom);
        }
        // A presentation Custom when saved (the view's pitch moved too)
        // keeps the archive's: its player had left Enhanced's column.
        let mut custom = file.clone();
        custom.ruleset.presentation.view_pitch = ViewPitch::Level;
        let custom = encode(&custom);
        for version in [50u16, 22, 10] {
            let loaded = decode(&as_stored(&custom, version))
                .expect("an older Custom career loads")
                .ruleset;
            assert_eq!(
                loaded.presentation.mech_models,
                MechModels::Archive,
                "version {version}: Custom keeps the archive's it stored"
            );
            assert_eq!(loaded.presentation.view_pitch, ViewPitch::Level);
            assert_eq!(loaded.presentation.preset(), Preset::Custom);
        }
        // The original's rules under Enhanced's picture: the presentation
        // answers for itself, so it moves; the rules stay Classic.
        let mut mixed = file.clone();
        mixed.ruleset.rules = Rules::CLASSIC;
        let mixed = encode(&mixed);
        for version in [50u16, 22] {
            let loaded = decode(&as_stored(&mixed, version))
                .expect("an older mixed career loads")
                .ruleset;
            assert_eq!(loaded.presentation, Presentation::ENHANCED, "{version}");
            assert_eq!(loaded.rules.preset(), Preset::Classic, "{version}");
        }
        // Before version 9 there is no byte: the column, Enhanced's, kept.
        for version in [8u16, 3] {
            let loaded = decode(&ruleset_at(&today, version))
                .expect("a version-8 career loads")
                .ruleset;
            assert_eq!(loaded, Ruleset::ENHANCED, "version {version}");
        }
        // A recording: before 9 the archive's, as every column drew them;
        // at 50 what it stored.
        let recorded = encode_ruleset(&Ruleset::ENHANCED);
        let mut flown = recorded.clone();
        flown.truncate(flown.len() - appended_since(8));
        flown[..2].copy_from_slice(&8u16.to_le_bytes());
        let replayed = decode_ruleset(&flown).expect("version 8 decodes");
        assert_eq!(replayed.presentation.mech_models, MechModels::Archive);
        for (stored, models) in [(0u8, MechModels::Archive), (1, MechModels::Remade)] {
            let mut flown = recorded.clone();
            flown.truncate(flown.len() - appended_since(50));
            flown[..2].copy_from_slice(&50u16.to_le_bytes());
            let at = flown.len() + appended_since(50) - 1 - appended_since(9);
            assert_eq!(flown[at], 1);
            flown[at] = stored;
            let replayed = decode_ruleset(&flown).expect("version 50 decodes");
            assert_eq!(replayed.presentation.mech_models, models, "stored {stored}");
        }
        // Classic's is the archive's, at every version.
        file.ruleset = Ruleset::CLASSIC;
        let classic = encode(&file);
        for version in [51u16, 50, 9, 8] {
            let loaded = decode(&ruleset_at(&classic, version)).unwrap().ruleset;
            assert_eq!(loaded, Ruleset::CLASSIC, "version {version}");
        }
    }

    /// **Classic's led tilt and its landing (`RULE` 127 and 128; the owner
    /// on checklist 4) move a Classic career with its column, and leave a
    /// recording as flown.** A Classic career saved at 126, which stored the
    /// 16-bit build's tilt and both builds' end as its column, loads with the
    /// led tilt and the landing and reads as Classic; one saved at 127 moves
    /// its end only; one saved before 118 takes the column. A career whose
    /// other rules are not Classic's keeps what it stored, and so does a
    /// Classic one saved at 128 that chose the old values (Custom, as the
    /// levers `bearing` and `hover` make a flight). A Classic recording made
    /// at 126 replays with the tilt and the end it was flown with.
    #[test]
    fn classic_takes_the_led_tilt_at_127_and_the_landing_at_128() {
        use crate::ruleset::Preset;
        let before = Rules {
            ai_lead: AiLead::Bearing,
            landing: Landing::Hover,
            ..Rules::CLASSIC
        };
        assert_eq!(before.preset(), Preset::Custom, "the old column");
        let career_at = |rules: Rules, version: u16| {
            let mut file = fixture();
            file.ruleset = Ruleset {
                rules,
                ..Ruleset::CLASSIC
            };
            let bytes = encode(&file);
            let bytes = if version == RULESET_VERSION {
                bytes
            } else {
                ruleset_at(&bytes, version)
            };
            decode(&bytes).expect("it loads").ruleset.rules
        };
        let loaded = career_at(before, 126);
        assert_eq!(loaded, Rules::CLASSIC, "a Classic career of 126");
        assert_eq!(loaded.preset(), Preset::Classic);
        let at_127 = Rules {
            landing: Landing::Hover,
            ..Rules::CLASSIC
        };
        assert_eq!(career_at(at_127, 127), Rules::CLASSIC, "of 127");
        assert_eq!(career_at(Rules::CLASSIC, 117), Rules::CLASSIC, "of 117");
        // Not Classic but for the two: kept.
        let enhanced_before = Rules {
            ai_lead: AiLead::Bearing,
            landing: Landing::Hover,
            ..Rules::ENHANCED
        };
        // Its repairs alone, both columns' at 126, kept too (`RULE` 144).
        assert_eq!(
            career_at(enhanced_before, 126),
            Rules {
                objective_repairs: ObjectiveRepairs::Corrected,
                ..enhanced_before
            }
        );
        let unled = Rules {
            ai_lead: AiLead::Unled,
            ..before
        };
        // RULE 129's byte, absent at 126, takes the column of a career that
        // is not Classic: Enhanced's walk (and 138's its three rounds).
        assert_eq!(
            career_at(unled, 126),
            Rules {
                group_keys: Rules::ENHANCED.group_keys,
                open_probe: Rules::ENHANCED.open_probe,
                machine_gun_rounds: Rules::ENHANCED.machine_gun_rounds,
                hover_strafe: Rules::ENHANCED.hover_strafe,
                craft_spacing: Rules::ENHANCED.craft_spacing,
                masc: Rules::ENHANCED.masc,
                hired_fighter: Rules::ENHANCED.hired_fighter,
                hired_conduct: Rules::ENHANCED.hired_conduct,
                hired_model: Rules::ENHANCED.hired_model,
                leader_selector: Rules::ENHANCED.leader_selector,
                craft_arrivals: Rules::ENHANCED.craft_arrivals,
                engine_loss: Rules::ENHANCED.engine_loss,
                arena_starts: Rules::ENHANCED.arena_starts,
                clan_jenner: Rules::ENHANCED.clan_jenner,
                scene_formations: Rules::ENHANCED.scene_formations,
                way_out: Rules::ENHANCED.way_out,
                wake_together: Rules::ENHANCED.wake_together,
                quick_start: Rules::ENHANCED.quick_start,
                range_falloff: Rules::ENHANCED.range_falloff,
                long_fire: Rules::ENHANCED.long_fire,
                // Its repairs alone, both columns' at 126 (`RULE` 144).
                objective_repairs: ObjectiveRepairs::Corrected,
                ..unled
            },
            "a Custom tilt keeps its end"
        );
        // Chosen at 128: kept, Custom.
        assert_eq!(career_at(before, RULESET_VERSION), before);
        // A Classic recording at 126 replays as flown, and at 127 its end.
        for (version, flown) in [(126u16, before), (127, at_127)] {
            let mut bytes = encode_ruleset(&Ruleset {
                rules: flown,
                ..Ruleset::CLASSIC
            });
            bytes[..2].copy_from_slice(&version.to_le_bytes());
            // And before RULE 129: the group keys' walk, as flown.
            assert_eq!(
                decode_ruleset(&bytes).expect("decodes").rules,
                Rules {
                    group_keys: GroupKeys::Walk,
                    open_floor: OpenFloor::Wide,
                    open_probe: OpenProbe::Drawn,
                    bot_react: BotReact::Kept,
                    machine_gun_rounds: MachineGunRounds::One,
                    target_aim: TargetAim::Legs,
                    hover_strafe: HoverStrafe::Off,
                    craft_spacing: CraftSpacing::Off,
                    trap_markers: TrapMarkers::Windows,
                    masc: Masc::Absent,
                    hired_fighter: HiredFighter::Absent,
                    hired_conduct: HiredConduct::Escort,
                    hired_model: HiredModel::Stuka,
                    leader_selector: LeaderSelector::WorldSlot,
                    craft_arrivals: CraftArrivals::Awaited,
                    engine_loss: EngineLoss::Hovers,
                    arena_starts: ArenaStarts::Titanium,
                    clan_jenner: ClanJenner::InnerSphere,
                    scene_formations: SceneFormations::Authored,
                    way_out: WayOut::Presses,
                    wake_together: WakeTogether::Alone,
                    quick_start: QuickStart::Cold,
                    range_falloff: RangeFalloff::Whole,
                    long_fire: LongFire::Listed,
                    ..flown
                },
                "a recording at {version}"
            );
        }
    }

    /// **An AI Mech's reverse follows its walk cycle from `RULE` 130 in both
    /// columns, and a recording keeps the reverse at once it was flown
    /// with.** A Classic or an Enhanced career saved at 129, which stored the
    /// reverse at once as its column, loads with the cycle's and keeps its
    /// preset; one that stored the forward drive keeps it; a recording made
    /// at 129 replays reversing at once.
    #[test]
    fn the_backoff_follows_the_walk_cycle_from_130() {
        use crate::ruleset::Preset;
        let career_at = |rules: Rules, version: u16| {
            let mut file = fixture();
            file.ruleset = Ruleset {
                rules,
                ..Ruleset::CLASSIC
            };
            decode(&ruleset_at(&encode(&file), version))
                .expect("it loads")
                .ruleset
                .rules
        };
        for (column, preset) in [
            (Rules::CLASSIC, Preset::Classic),
            (Rules::ENHANCED, Preset::Enhanced),
        ] {
            let at_once = Rules {
                ai_backoff: AiBackoff::Reverse,
                ..column
            };
            let loaded = career_at(at_once, 129);
            assert_eq!(loaded, column, "a career of 129");
            assert_eq!(loaded.preset(), preset);
            let forward = Rules {
                ai_backoff: AiBackoff::Forward,
                ..column
            };
            // RULE 132's byte, absent at 129, takes the column of a career
            // that is not Classic: Enhanced's drawn probe (and 138's its
            // three rounds).
            assert_eq!(
                career_at(forward, 129),
                Rules {
                    open_probe: Rules::ENHANCED.open_probe,
                    machine_gun_rounds: Rules::ENHANCED.machine_gun_rounds,
                    hover_strafe: Rules::ENHANCED.hover_strafe,
                    craft_spacing: Rules::ENHANCED.craft_spacing,
                    masc: Rules::ENHANCED.masc,
                    hired_fighter: Rules::ENHANCED.hired_fighter,
                    hired_conduct: Rules::ENHANCED.hired_conduct,
                    hired_model: Rules::ENHANCED.hired_model,
                    leader_selector: Rules::ENHANCED.leader_selector,
                    craft_arrivals: Rules::ENHANCED.craft_arrivals,
                    engine_loss: Rules::ENHANCED.engine_loss,
                    arena_starts: Rules::ENHANCED.arena_starts,
                    clan_jenner: Rules::ENHANCED.clan_jenner,
                    scene_formations: Rules::ENHANCED.scene_formations,
                    way_out: Rules::ENHANCED.way_out,
                    wake_together: Rules::ENHANCED.wake_together,
                    quick_start: Rules::ENHANCED.quick_start,
                    range_falloff: Rules::ENHANCED.range_falloff,
                    long_fire: Rules::ENHANCED.long_fire,
                    // Its repairs alone, both columns' at 129 (`RULE` 144).
                    objective_repairs: ObjectiveRepairs::Corrected,
                    ..forward
                },
                "the forward drive kept"
            );
            let mut bytes = encode_ruleset(&Ruleset {
                rules: at_once,
                ..Ruleset::CLASSIC
            });
            bytes[..2].copy_from_slice(&129u16.to_le_bytes());
            assert_eq!(
                decode_ruleset(&bytes).expect("decodes").rules.ai_backoff,
                AiBackoff::Reverse,
                "a recording at 129 reverses at once"
            );
        }
    }

    /// One field of a rule in [`every_rule_loads_from_its_own_version`]'s
    /// table: where it sits in `Rules`; its value in Classic's and
    /// Enhanced's columns (where the rule's own test asserted them); the
    /// values a career or a recording stores against the column (each in
    /// turn, or `against`: of the two, the one the preset does not hold);
    /// and the value a recording made before the rule replays with.
    struct Field<T> {
        name: &'static str,
        at: fn(&mut Rules) -> &mut T,
        columns: Option<(T, T)>,
        stores: Vec<T>,
        against: Option<(T, T)>,
        replays: Option<T>,
    }

    /// A [`Field`] of any type, as the table holds it.
    trait RuleField {
        /// Asserts the field's value in `preset`'s column, if the row has one.
        fn column(&self, test: &str, preset: &Ruleset);
        /// How many values a career stores against the column.
        fn stored(&self) -> usize;
        /// Sets the field to its `n`th stored value (its last, past the end).
        fn store(&self, rules: &mut Rules, n: usize);
        /// Asserts the value a recording made at `cut` replays with.
        fn replays(&self, test: &str, cut: u16, rules: &Rules);
        /// Copies the field from `from` into `to`.
        fn carry(&self, to: &mut Rules, from: &Rules);
    }

    impl<T: Copy + PartialEq + fmt::Debug> Field<T> {
        fn get(&self, rules: &Rules) -> T {
            let mut rules = *rules;
            *(self.at)(&mut rules)
        }
    }

    impl<T: Copy + PartialEq + fmt::Debug> RuleField for Field<T> {
        fn column(&self, test: &str, preset: &Ruleset) {
            if let Some((classic, enhanced)) = self.columns {
                let column = if *preset == Ruleset::CLASSIC {
                    classic
                } else {
                    enhanced
                };
                assert_eq!(
                    self.get(&preset.rules),
                    column,
                    "{test}: the column's {}",
                    self.name
                );
            }
        }

        fn stored(&self) -> usize {
            if self.against.is_some() {
                1
            } else {
                self.stores.len()
            }
        }

        fn store(&self, rules: &mut Rules, n: usize) {
            let value = match self.against {
                Some((a, b)) => {
                    if self.get(rules) == a {
                        b
                    } else {
                        a
                    }
                }
                None => match self.stores.get(n).or_else(|| self.stores.last()) {
                    Some(&value) => value,
                    None => return,
                },
            };
            *(self.at)(rules) = value;
        }

        fn replays(&self, test: &str, cut: u16, rules: &Rules) {
            if let Some(before) = self.replays {
                assert_eq!(
                    self.get(rules),
                    before,
                    "{test}: a recording at {cut} replays its {}",
                    self.name
                );
            }
        }

        fn carry(&self, to: &mut Rules, from: &Rules) {
            *(self.at)(to) = self.get(from);
        }
    }

    macro_rules! opt {
        () => {
            None
        };
        ($($x:tt)+) => {
            Some($($x)+)
        };
    }

    /// A [`Field`]: `field!(name: Type; columns classic, enhanced; stores a,
    /// b; replays before)`, or `against a, b` for `stores`; a field the table
    /// only carries over (a rule whose own test is elsewhere) names its type
    /// alone.
    macro_rules! field {
        ($f:ident: $t:ty $(; columns $c:expr, $e:expr)? $(; stores $($s:expr),+)? $(; against $a:expr, $b:expr)? $(; replays $r:expr)?) => {{
            fn at(rules: &mut Rules) -> &mut $t {
                &mut rules.$f
            }
            Box::new(Field::<$t> {
                name: stringify!($f),
                at,
                columns: opt!($(($c, $e))?),
                stores: vec![$($($s),+)?],
                against: opt!($(($a, $b))?),
                replays: opt!($($r)?),
            }) as Box<dyn RuleField>
        }};
    }

    /// A row of [`every_rule_loads_from_its_own_version`]: a `RULE` version
    /// and the bytes it appended, its fields, and, where the rule has a row
    /// of its own, the test the row replaces (named by every assertion it
    /// fails), the versions a career is cut back to (the last a recording
    /// too), the bytes that are no value (counted back from the rule's last
    /// byte), whether the recording's presentation is compared too, and the
    /// test's own further lines.
    struct Rule {
        test: Option<&'static str>,
        came_in: u16,
        bytes: usize,
        fields: Vec<Box<dyn RuleField>>,
        careers_at: Vec<u16>,
        no_value: Vec<(usize, u8)>,
        whole: bool,
        more: Option<fn(&Ruleset, &[u8], usize)>,
    }

    impl Rule {
        /// A rule with a row of its own, cut back to the version before it.
        fn row(
            test: &'static str,
            came_in: u16,
            bytes: usize,
            fields: Vec<Box<dyn RuleField>>,
        ) -> Self {
            Rule {
                test: Some(test),
                came_in,
                bytes,
                fields,
                careers_at: vec![came_in - 1],
                no_value: vec![(1, 2)],
                whole: false,
                more: None,
            }
        }

        /// A rule whose fields the rows carry over, its own test elsewhere.
        fn since(came_in: u16, bytes: usize, fields: Vec<Box<dyn RuleField>>) -> Self {
            Rule {
                test: None,
                came_in,
                bytes,
                fields,
                careers_at: Vec::new(),
                no_value: Vec::new(),
                whole: false,
                more: None,
            }
        }

        fn whole(mut self) -> Self {
            self.whole = true;
            self
        }

        fn cut_to(mut self, versions: &[u16]) -> Self {
            self.careers_at = versions.to_vec();
            self
        }

        fn no_value(mut self, bytes: &[(usize, u8)]) -> Self {
            self.no_value = bytes.to_vec();
            self
        }

        fn more(mut self, more: fn(&Ruleset, &[u8], usize)) -> Self {
            self.more = Some(more);
            self
        }
    }

    /// The table: every `RULE` version from 16 on that appends a byte or
    /// moves what an older byte reads as, in order. **A new rule adds one
    /// row** at the end: `Rule::row(test, version, bytes, vec![field!(name:
    /// Type; columns classic, enhanced; stores value; replays before)])`.
    #[allow(clippy::too_many_lines)]
    fn rule_table() -> Vec<Rule> {
        vec![
            Rule::row(
                "the_hull_alignment_loads_from_its_own_version",
                16,
                1,
                vec![field!(hull_alignment: HullAlignment; columns HullAlignment::Realigned, HullAlignment::Realigned; stores HullAlignment::Authored; replays HullAlignment::Authored)],
            )
            .no_value(&[])
            .more(|_, recorded, _| {
                // A version past this build's is refused, not guessed at.
                let mut newer = recorded.to_vec();
                newer[..2].copy_from_slice(&(RULESET_VERSION + 1).to_le_bytes());
                assert!(
                    matches!(
                        decode_ruleset(&newer),
                        Err(SaveError::NewerChunk { version, .. }) if version == RULESET_VERSION + 1
                    ),
                    "the_hull_alignment_loads_from_its_own_version: a newer version is refused"
                );
            }),
            // The mission music's soundtrack and loop, presentation fields.
            Rule::since(17, 2, Vec::new()),
            Rule::row(
                "the_missile_sight_loads_from_its_own_version",
                18,
                1,
                vec![field!(missile_sight: MissileSight; columns MissileSight::Required, MissileSight::Required; stores MissileSight::Ignored; replays MissileSight::Ignored)],
            )
            .no_value(&[]),
            // The effect cards, a presentation field.
            Rule::since(19, 1, Vec::new()),
            Rule::row(
                "the_nuke_markers_load_from_their_own_version",
                20,
                1,
                vec![field!(nuke_markers: NukeMarkers; columns NukeMarkers::PassThrough, NukeMarkers::PassThrough; stores NukeMarkers::Solid; replays NukeMarkers::Solid)],
            )
            .no_value(&[]),
            Rule::since(21, 1, vec![field!(narc_beacon: NarcBeacon)]),
            Rule::row(
                "the_wreck_parts_load_from_their_own_version",
                23,
                1,
                vec![field!(wreck_parts: WreckParts; columns WreckParts::Gathered, WreckParts::Gathered; stores WreckParts::Authored; replays WreckParts::Authored)],
            )
            .cut_to(&[22])
            .no_value(&[]),
            // The sky, a presentation field.
            Rule::since(24, 1, Vec::new()),
            Rule::row(
                "the_missile_aim_loads_from_its_own_version",
                25,
                1,
                vec![field!(missile_aim: MissileAim; stores MissileAim::SphereCentre, MissileAim::Original, MissileAim::Strike; replays MissileAim::SphereCentre)],
            )
            .no_value(&[]),
            // The falls, a presentation field.
            Rule::since(26, 1, Vec::new()),
            Rule::row(
                "the_empty_sections_load_from_their_own_version",
                27,
                1,
                vec![field!(empty_sections: EmptySections; columns EmptySections::Standing, EmptySections::Standing; stores EmptySections::Lost; replays EmptySections::Lost)],
            )
            .no_value(&[])
            .whole(),
            Rule::row(
                "the_disable_objective_loads_from_its_own_version",
                28,
                1,
                vec![field!(disable_on_leg: DisableOnLeg; columns DisableOnLeg::Deadline, DisableOnLeg::LegLost; against DisableOnLeg::Deadline, DisableOnLeg::LegLost; replays DisableOnLeg::Deadline)],
            )
            .no_value(&[])
            .whole(),
            Rule::since(29, 1, vec![field!(relief_ai: ReliefAi)]),
            Rule::row(
                "the_pair_frame_flyers_and_head_throw_load_from_their_own_version",
                30,
                3,
                vec![
                    // The full form since 80, the narrow one from 30.
                    field!(pair_frame: PairFrame; columns PairFrame::Origins, PairFrame::Origins; stores PairFrame::Origins, PairFrame::Positions; replays PairFrame::Positions),
                    field!(flyer_class: FlyerClass; columns FlyerClass::Drawn, FlyerClass::Drawn; stores FlyerClass::RestHeight, FlyerClass::Drawn; replays FlyerClass::RestHeight),
                    field!(head_throw: HeadThrow; columns HeadThrow::Thrown, HeadThrow::Thrown; stores HeadThrow::Kept, HeadThrow::Thrown; replays HeadThrow::Kept),
                ],
            )
            .no_value(&[])
            .whole(),
            Rule::row(
                "the_structure_footing_loads_from_its_own_version",
                31,
                1,
                vec![field!(structure_footing: StructureFooting; columns StructureFooting::SettledDoubtful, StructureFooting::SettledDoubtful; stores StructureFooting::Authored; replays StructureFooting::Authored)],
            )
            .no_value(&[]),
            Rule::row(
                "the_flyer_wrecks_and_walk_off_load_from_their_own_version",
                32,
                2,
                vec![
                    field!(flyer_wrecks: FlyerWrecks; columns FlyerWrecks::Fall, FlyerWrecks::Fall; stores FlyerWrecks::Hover; replays FlyerWrecks::Hover),
                    field!(walk_off: WalkOff; columns WalkOff::Fall, WalkOff::Fall; stores WalkOff::Follow; replays WalkOff::Follow),
                ],
            )
            .no_value(&[]),
            Rule::row(
                "the_buz1_mesa_loads_from_its_own_version",
                34,
                1,
                vec![field!(buz1_mesa: Buz1Mesa; columns Buz1Mesa::Mended, Buz1Mesa::Mended; stores Buz1Mesa::Authored; replays Buz1Mesa::Authored)],
            )
            .cut_to(&[33])
            .no_value(&[(1, 3)]),
            // Every structure settled (33) and the trees and the boat (35)
            // take new values of 31's byte.
            Rule::since(35, 0, vec![field!(structure_footing: StructureFooting)]),
            Rule::row(
                "the_splash_centre_and_wreck_burn_load_from_their_own_version",
                36,
                3,
                vec![
                    field!(splash_centre: SplashCentre; columns SplashCentre::Origin, SplashCentre::Origin; stores SplashCentre::Position; replays SplashCentre::Position),
                    field!(wreck_burn: WreckBurn; columns WreckBurn::Follows, WreckBurn::Follows; stores WreckBurn::AtDeath; replays WreckBurn::AtDeath),
                ],
            )
            .cut_to(&[34])
            // No third value of either (the rotor's byte, last of 36's three).
            .no_value(&[(2, 2), (3, 2)]),
            Rule::row(
                "the_ai_probe_loads_from_its_own_version",
                37,
                1,
                vec![field!(ai_probe: AiProbe; columns AiProbe::Level, AiProbe::Ground; against AiProbe::Level, AiProbe::Ground; replays AiProbe::Level)],
            ),
            Rule::row(
                "the_path_repairs_load_from_their_own_version",
                38,
                1,
                vec![field!(path_repairs: PathRepairs; columns PathRepairs::Corrected, PathRepairs::Corrected; stores PathRepairs::Before; replays PathRepairs::Before)],
            ),
            Rule::since(39, 1, vec![field!(difficulty: Difficulty)]),
            Rule::row(
                "the_splash_sphere_loads_from_its_own_version",
                40,
                1,
                vec![field!(splash_sphere: SplashSphere; columns SplashSphere::BoxCentre, SplashSphere::BoxCentre; stores SplashSphere::Origin; replays SplashSphere::Origin)],
            ),
            // The thermal view, a presentation field.
            Rule::since(41, 1, Vec::new()),
            Rule::row(
                "the_actor_gravity_and_spa2_repairs_load_from_their_own_version",
                43,
                2,
                vec![
                    field!(actor_gravity: ActorGravity; columns ActorGravity::Map, ActorGravity::Map; stores ActorGravity::Standard; replays ActorGravity::Standard),
                    field!(spa2_repairs: Spa2Repairs; columns Spa2Repairs::Corrected, Spa2Repairs::Corrected; stores Spa2Repairs::Before; replays Spa2Repairs::Before),
                ],
            )
            .cut_to(&[42])
            .no_value(&[(1, 2), (2, 2)]),
            // buz1's mesa mended (44) takes a new value of 34's byte.
            Rule::since(44, 0, vec![field!(buz1_mesa: Buz1Mesa)]),
            Rule::row(
                "the_spawn_drop_loads_from_its_own_version",
                46,
                1,
                vec![field!(spawn_drop: SpawnDrop; columns SpawnDrop::OnSupport, SpawnDrop::OnSupport; stores SpawnDrop::Fall; replays SpawnDrop::Fall)],
            )
            .cut_to(&[45]),
            Rule::row(
                "the_manoeuvre_gate_loads_from_its_own_version",
                49,
                1,
                vec![field!(manoeuvre_gate: ManoeuvreGate; columns ManoeuvreGate::Mechs, ManoeuvreGate::Mechs; stores ManoeuvreGate::Every; replays ManoeuvreGate::Every)],
            )
            .cut_to(&[48]),
            Rule::row(
                "the_ai_steering_loads_from_its_own_version",
                50,
                1,
                vec![field!(ai_steering: AiSteering; columns AiSteering::Recovered, AiSteering::Round; against AiSteering::Recovered, AiSteering::Round; replays AiSteering::Recovered)],
            ),
            Rule::row(
                "the_objective_repairs_load_from_their_own_version",
                52,
                1,
                vec![field!(objective_repairs: ObjectiveRepairs; columns ObjectiveRepairs::Closed, ObjectiveRepairs::Closed; stores ObjectiveRepairs::Authored; replays ObjectiveRepairs::Authored)],
            )
            // 2 is 144's closed protect.
            .no_value(&[(1, 3)]),
            Rule::row(
                "the_spawn_placement_and_obstacle_side_load_from_their_own_version",
                54,
                2,
                vec![
                    field!(spawn_placement: SpawnPlacement; against SpawnPlacement::Authored, SpawnPlacement::Beside; replays SpawnPlacement::Authored),
                    field!(obstacle_side: ObstacleSide; columns ObstacleSide::Clear, ObstacleSide::Clear; stores ObstacleSide::Centre; replays ObstacleSide::Centre),
                ],
            )
            .cut_to(&[53])
            .no_value(&[(1, 2), (2, 2)]),
            Rule::row(
                "the_world_collision_loads_from_its_own_version",
                55,
                1,
                vec![field!(world_collision: WorldCollision; columns WorldCollision::Recovered, WorldCollision::Recovered; stores WorldCollision::Before; replays WorldCollision::Before)],
            ),
            Rule::row(
                "the_ai_hold_loads_from_its_own_version",
                56,
                1,
                vec![field!(ai_hold: AiHold; columns AiHold::Held, AiHold::Held; stores AiHold::HandedBack; replays AiHold::HandedBack)],
            ),
            Rule::row(
                "the_ai_reach_loads_from_its_own_version",
                57,
                1,
                vec![field!(ai_reach: AiReach; columns AiReach::WhereShort, AiReach::WhereShort; stores AiReach::FromCentre; replays AiReach::FromCentre)],
            ),
            Rule::row(
                "the_splash_heat_loads_from_its_own_version",
                59,
                1,
                vec![field!(splash_heat: SplashHeat; columns SplashHeat::Unread, SplashHeat::Unread; stores SplashHeat::Delivered; replays SplashHeat::Delivered)],
            )
            .cut_to(&[57]),
            Rule::row(
                "the_spawn_clear_loads_from_its_own_version",
                60,
                1,
                vec![field!(spawn_clear: SpawnClear; columns SpawnClear::Fighters, SpawnClear::Fighters; stores SpawnClear::Buildings; replays SpawnClear::Buildings)],
            )
            .no_value(&[(1, 3)])
            .more(|_, recorded, end| {
                assert_eq!(
                    recorded[end - 1],
                    2,
                    "the_spawn_clear_loads_from_its_own_version: the column writes 2 (76's value)"
                );
            }),
            Rule::row(
                "the_unbound_targets_load_from_their_own_version",
                61,
                1,
                vec![field!(unbound_targets: UnboundTargets; columns UnboundTargets::Corrected, UnboundTargets::Corrected; stores UnboundTargets::Pending; replays UnboundTargets::Pending)],
            )
            .no_value(&[(1, 3)])
            .more(|_, recorded, end| {
                // Both builds' answer is the third value.
                let mut recovered = recorded.to_vec();
                recovered[end - 1] = 1;
                assert_eq!(
                    decode_ruleset(&recovered).map(|r| r.rules.unbound_targets),
                    Ok(UnboundTargets::Recovered),
                    "the_unbound_targets_load_from_their_own_version: 1 is both builds' answer"
                );
            }),
            Rule::row(
                "the_jump_landing_loads_from_its_own_version",
                62,
                1,
                vec![field!(jump_landing: JumpLanding; columns JumpLanding::Probed, JumpLanding::Probed; stores JumpLanding::Anywhere; replays JumpLanding::Anywhere)],
            )
            .no_value(&[(1, 3)]),
            Rule::row(
                "the_flying_craft_load_from_their_own_version",
                63,
                3,
                vec![
                    field!(craft_climb: CraftClimb; columns CraftClimb::AtItsRate, CraftClimb::AtItsRate; stores CraftClimb::PerUpdate; replays CraftClimb::PerUpdate),
                    field!(craft_patrol: CraftPatrol; columns CraftPatrol::ClimbOut, CraftPatrol::ClimbOut; stores CraftPatrol::Held; replays CraftPatrol::Held),
                    field!(craft_course: CraftCourse; columns CraftCourse::Prompt, CraftCourse::Prompt; stores CraftCourse::Cached; replays CraftCourse::Cached),
                ],
            )
            // No third value in the climb or the course, no sixth in the
            // patrol (2, the aerodyne DropShips too, is its third, 3, R18's
            // clear ring, its fourth, and 4, R18b's climb out, its fifth).
            .no_value(&[(1, 2), (2, 5), (3, 2)])
            .more(|_, recorded, end| {
                // 1, the fighters alone, decodes.
                let mut fighters = recorded.to_vec();
                fighters[end - 2] = 1;
                assert_eq!(
                    decode_ruleset(&fighters).map(|r| r.rules.craft_patrol),
                    Ok(CraftPatrol::Circle),
                    "the_flying_craft_load_from_their_own_version: 1 is the fighters alone"
                );
            }),
            Rule::row(
                "the_formation_frame_loads_from_its_own_version",
                64,
                1,
                vec![field!(formation_frame: FormationFrame; columns FormationFrame::Scene, FormationFrame::Scene; stores FormationFrame::Unconverted; replays FormationFrame::Unconverted)],
            ),
            Rule::row(
                "the_flamer_heat_cap_loads_from_its_own_version",
                65,
                1,
                vec![field!(flamer_heat_cap: FlamerHeatCap; columns FlamerHeatCap::At(90), FlamerHeatCap::At(90); stores FlamerHeatCap::Uncapped, FlamerHeatCap::At(120); replays FlamerHeatCap::Uncapped)],
            )
            .no_value(&[]),
            Rule::row(
                "bet2_s_tank_rules_load_from_their_own_version",
                66,
                2,
                vec![
                    field!(tank_drive: TankDrive; stores TankDrive::Held; replays TankDrive::Held),
                    field!(tank_armour: TankArmour; stores TankArmour::AsAuthored; replays TankArmour::AsAuthored),
                ],
            )
            // No value: the drive's 8 (3 is the armed drive, 4 to 6 its
            // ration, R15u's 75, 7 the split, 79), the armour's 2 and 128 (1
            // is doubled, R15's first build's, 3 to 127 the factor, 129 to
            // 159 its rear as its front times 1 to 31, 160 to 255 times 1 to
            // 96 quarters).
            .no_value(&[(2, 8), (1, 2), (1, 128)])
            .more(|preset, recorded, end| {
                for (byte, armour) in [
                    (1, TankArmour::Times(2)),
                    (3, TankArmour::Times(3)),
                    (20, TankArmour::Times(20)),
                    (127, TankArmour::Times(127)),
                    (129, TankArmour::RearAsFront(4)),
                    (131, TankArmour::RearAsFront(12)),
                    (159, TankArmour::RearAsFront(124)),
                    (160, TankArmour::RearAsFront(1)),
                    (165, TankArmour::RearAsFront(6)),
                    (254, TankArmour::RearAsFront(95)),
                ] {
                    let mut stored = recorded.to_vec();
                    stored[end - 1] = byte;
                    assert_eq!(
                        decode_ruleset(&stored).map(|r| r.rules.tank_armour),
                        Ok(armour),
                        "bet2_s_tank_rules_load_from_their_own_version: armour byte {byte}"
                    );
                    let mut kept = *preset;
                    kept.rules.tank_armour = armour;
                    assert_eq!(
                        encode_ruleset(&kept),
                        stored,
                        "bet2_s_tank_rules_load_from_their_own_version: armour {armour:?} writes {byte}"
                    );
                }
            }),
            Rule::row(
                "the_held_wake_and_the_craft_defence_load_from_their_own_version",
                67,
                2,
                vec![
                    field!(held_wake: HeldWake; columns HeldWake::Sighted, HeldWake::Sighted; stores HeldWake::Authored; replays HeldWake::Authored),
                    field!(craft_defence: CraftDefence; columns CraftDefence::Engaged, CraftDefence::Engaged; stores CraftDefence::Authored; replays CraftDefence::Authored),
                ],
            )
            .no_value(&[(1, 2), (2, 2)]),
            Rule::row(
                "the_dependency_repairs_load_from_their_own_version",
                68,
                1,
                vec![field!(dependency_repairs: DependencyRepairs; columns DependencyRepairs::Corrected, DependencyRepairs::Corrected; stores DependencyRepairs::Authored, DependencyRepairs::Corrected; replays DependencyRepairs::Authored)],
            ),
            Rule::row(
                "spa3_s_pace_loads_from_its_own_version",
                69,
                1,
                vec![field!(spa3_pace: Spa3Pace; columns Spa3Pace::Ground, Spa3Pace::Ground; stores Spa3Pace::Original, Spa3Pace::Percent(50); replays Spa3Pace::Original)],
            )
            .no_value(&[(1, 100), (1, 255)])
            .more(|preset, recorded, end| {
                for (byte, pace) in [
                    (0, Spa3Pace::Original),
                    (1, Spa3Pace::Ground),
                    (2, Spa3Pace::Percent(2)),
                    (30, Spa3Pace::Percent(30)),
                    (99, Spa3Pace::Percent(99)),
                ] {
                    let mut stored = recorded.to_vec();
                    stored[end - 1] = byte;
                    assert_eq!(
                        decode_ruleset(&stored).map(|r| r.rules.spa3_pace),
                        Ok(pace),
                        "spa3_s_pace_loads_from_its_own_version: pace byte {byte}"
                    );
                    let mut kept = *preset;
                    kept.rules.spa3_pace = pace;
                    assert_eq!(
                        encode_ruleset(&kept),
                        stored,
                        "spa3_s_pace_loads_from_its_own_version: {pace:?} writes {byte}"
                    );
                }
            }),
            Rule::row(
                "the_craft_trail_loads_from_its_own_version",
                70,
                1,
                vec![field!(craft_trail: CraftTrail; columns CraftTrail::Engines, CraftTrail::Engines; stores CraftTrail::Nose; replays CraftTrail::Nose)],
            ),
            Rule::row(
                "the_player_attack_loads_from_its_own_version",
                71,
                1,
                vec![field!(player_attack: PlayerAttack; columns PlayerAttack::Struck, PlayerAttack::Struck; stores PlayerAttack::Aimed; replays PlayerAttack::Aimed)],
            ),
            Rule::row(
                "the_lbt_flee_loads_from_its_own_version",
                72,
                1,
                vec![field!(lbt_flee: LbtFlee; columns LbtFlee::Never, LbtFlee::Never; stores LbtFlee::Authored; replays LbtFlee::Authored)],
            ),
            Rule::row(
                "the_debris_gravity_loads_from_its_own_version",
                74,
                1,
                vec![field!(debris_gravity: DebrisGravity; columns DebrisGravity::Map, DebrisGravity::Map; stores DebrisGravity::OneG; replays DebrisGravity::OneG)],
            )
            .cut_to(&[73]),
            // bet2's tank's finer armour (R15u), a value of 66's byte: a
            // recording before it reads the byte whole.
            Rule::since(75, 0, vec![field!(tank_armour: TankArmour)]),
            Rule::row(
                "the_entry_flags_load_from_their_own_version",
                77,
                1,
                vec![field!(entry_flags: EntryFlags; columns EntryFlags::BothBuilds, EntryFlags::BothBuilds; stores EntryFlags::Before; replays EntryFlags::Before)],
            )
            .cut_to(&[74, 75, 76]),
            Rule::row(
                "the_debris_roof_loads_from_its_own_version",
                78,
                1,
                vec![field!(debris_roof: DebrisRoof; columns DebrisRoof::Bounces, DebrisRoof::Bounces; stores DebrisRoof::Through; replays DebrisRoof::Through)],
            ),
            Rule::since(81, 1, vec![field!(weapon_pace: WeaponPace)]),
            Rule::since(82, 1, vec![field!(roof_tiers: RoofTiers)]),
            // The Mech's gait, a presentation field: its byte alone.
            Rule::since(83, 1, Vec::new()),
            Rule::since(84, 1, vec![field!(cosmetic_draws: CosmeticDraws)]),
            Rule::since(89, 1, vec![field!(jump_lift: JumpLift)]),
            Rule::since(93, 1, vec![field!(walkoff_push: WalkOffPush)]),
            Rule::since(94, 1, vec![field!(missile_let_go: MissileLetGo)]),
            Rule::since(
                95,
                2,
                vec![
                    field!(torso_draw: TorsoDraw),
                    field!(thrown_muzzles: ThrownMuzzles),
                ],
            ),
            Rule::since(97, 1, vec![field!(missing_muzzles: MissingMuzzles)]),
            Rule::since(98, 1, vec![field!(mek_join: MekJoin)]),
            Rule::since(99, 1, vec![field!(slope_pull: SlopePull)]),
            Rule::since(100, 1, vec![field!(missile_lead: MissileLead)]),
            Rule::since(101, 1, vec![field!(splash_crowd: SplashCrowd)]),
            Rule::since(102, 1, vec![field!(turned_boxes: TurnedBoxes)]),
            Rule::since(104, 1, vec![field!(shot_ground: ShotGround)]),
            Rule::since(105, 1, vec![field!(actor_ground: ActorGround)]),
            Rule::since(106, 1, vec![field!(chassis_roots: ChassisRoots)]),
            Rule::since(107, 1, vec![field!(state_entry: StateEntry)]),
            Rule::since(108, 1, vec![field!(sheet_floats: SheetFloats)]),
            Rule::since(109, 1, vec![field!(path_clearance: PathClearance)]),
            Rule::since(110, 1, vec![field!(actor_rest: ActorRest)]),
            Rule::since(111, 1, vec![field!(missile_agility: MissileAgility)]),
            Rule::since(112, 1, vec![field!(anti_missile: AntiMissile)]),
            Rule::since(113, 1, vec![field!(slender_boxes: SlenderBoxes)]),
            Rule::since(114, 1, vec![field!(path_ground: PathGround)]),
            Rule::since(115, 1, vec![field!(lead_rise: LeadRise)]),
            Rule::since(116, 1, vec![field!(path_keep_off: PathKeepOff)]),
            Rule::since(117, 1, vec![field!(stripped_wreck: StrippedWreck)]),
            Rule::since(118, 1, vec![field!(ai_lead: AiLead)]),
            Rule::since(119, 1, vec![field!(ai_group_fire: AiGroupFire)]),
            Rule::since(120, 1, vec![field!(sealed_boxes: SealedBoxes)]),
            Rule::since(121, 1, vec![field!(landing: Landing)]),
            Rule::since(122, 1, vec![field!(sealed_floor: SealedFloor)]),
            Rule::since(123, 1, vec![field!(open_boxes: OpenBoxes)]),
            Rule::since(124, 1, vec![field!(ai_backoff: AiBackoff)]),
            Rule::since(125, 1, vec![field!(ai_standoff: AiStandoff)]),
            Rule::since(126, 1, vec![field!(craft_routes: CraftRoutes)]),
            Rule::since(129, 1, vec![field!(group_keys: GroupKeys)]),
            Rule::since(131, 1, vec![field!(open_floor: OpenFloor)]),
            Rule::since(132, 1, vec![field!(open_probe: OpenProbe)]),
            // Classic's one cursor, a value of 129's byte: its row is
            // `every_older_career_keeps_its_recordings`'s.
            Rule::since(133, 0, vec![field!(group_keys: GroupKeys)]),
            // Classic's toggle, a value of 129's byte: its row is
            // `every_older_career_keeps_its_recordings`'s.
            Rule::since(134, 0, vec![field!(group_keys: GroupKeys)]),
            // Enhanced's mode a group, a value of 129's byte: its row is
            // `every_older_career_keeps_its_recordings`'s.
            Rule::since(135, 0, vec![field!(group_keys: GroupKeys)]),
            Rule::since(
                136,
                1,
                vec![field!(bot_react: BotReact; columns BotReact::Pilot, BotReact::Pilot; stores BotReact::Kept; replays BotReact::Kept)],
            ),
            // Enhanced's keys together, a value of 129's byte: its row is
            // `every_older_career_keeps_its_recordings`'s.
            Rule::since(137, 0, vec![field!(group_keys: GroupKeys)]),
            Rule::since(
                138,
                1,
                vec![field!(machine_gun_rounds: MachineGunRounds; columns MachineGunRounds::One, MachineGunRounds::Three; stores MachineGunRounds::One, MachineGunRounds::Cycle, MachineGunRounds::Three; replays MachineGunRounds::One)],
            ),
            Rule::since(139, 0, vec![field!(machine_gun_rounds: MachineGunRounds)]),
            Rule::since(140, 0, vec![field!(machine_gun_rounds: MachineGunRounds)]),
            Rule::since(
                141,
                1,
                vec![field!(target_aim: TargetAim; columns TargetAim::Torso, TargetAim::Torso; stores TargetAim::Legs; replays TargetAim::Legs)],
            ),
            // Enhanced's shared groups, a value of 129's byte: its row is
            // `every_older_career_keeps_its_recordings`'s.
            Rule::since(142, 0, vec![field!(group_keys: GroupKeys)]),
            Rule::since(
                143,
                1,
                vec![field!(hover_strafe: HoverStrafe; columns HoverStrafe::Off, HoverStrafe::Strafe; stores HoverStrafe::Off, HoverStrafe::Strafe; replays HoverStrafe::Off)],
            ),
            // Both columns' protect closed, a value of 52's byte: its row
            // is `every_older_career_keeps_its_recordings`'s.
            Rule::since(144, 0, vec![field!(objective_repairs: ObjectiveRepairs)]),
            Rule::since(
                145,
                1,
                vec![field!(craft_spacing: CraftSpacing; columns CraftSpacing::Off, CraftSpacing::Kept; stores CraftSpacing::Off, CraftSpacing::Kept; replays CraftSpacing::Off)],
            ),
            Rule::since(
                146,
                1,
                vec![field!(trap_markers: TrapMarkers; columns TrapMarkers::Dos, TrapMarkers::Dos; stores TrapMarkers::Windows, TrapMarkers::DosFull; replays TrapMarkers::Windows)],
            ),
            Rule::since(
                147,
                1,
                vec![field!(masc: Masc; columns Masc::Original, Masc::Online; stores Masc::Absent; replays Masc::Absent)],
            ),
            // MechWarrior Online's, a value of 147's byte: its row is
            // `every_older_career_keeps_its_recordings`'s.
            Rule::since(148, 0, vec![field!(masc: Masc)]),
            Rule::since(
                149,
                1,
                vec![field!(hired_fighter: HiredFighter; columns HiredFighter::Flown, HiredFighter::Flown; stores HiredFighter::Absent; replays HiredFighter::Absent)],
            ),
            Rule::since(
                150,
                1,
                vec![field!(hired_conduct: HiredConduct; columns HiredConduct::Escort, HiredConduct::Evades; stores HiredConduct::Defends, HiredConduct::Direct; replays HiredConduct::Escort),
                     field!(hired_model: HiredModel; columns HiredModel::Own, HiredModel::Own; stores HiredModel::Stuka; replays HiredModel::Stuka)],
            ),
            Rule::since(
                151,
                1,
                vec![field!(leader_selector: LeaderSelector; columns LeaderSelector::PlayersGroup, LeaderSelector::PlayersGroup; stores LeaderSelector::WorldSlot, LeaderSelector::EveryGroup; replays LeaderSelector::WorldSlot)],
            ),
            Rule::since(
                152,
                1,
                vec![field!(craft_arrivals: CraftArrivals; columns CraftArrivals::Awaited, CraftArrivals::Granted; stores CraftArrivals::Awaited, CraftArrivals::Granted; replays CraftArrivals::Awaited)],
            ),
            Rule::since(
                153,
                1,
                vec![field!(engine_loss: EngineLoss; columns EngineLoss::Hovers, EngineLoss::Crashes; stores EngineLoss::Hovers, EngineLoss::Crashes; replays EngineLoss::Hovers)],
            ),
            Rule::since(
                154,
                1,
                vec![field!(arena_starts: ArenaStarts; columns ArenaStarts::Dos, ArenaStarts::Dos; stores ArenaStarts::Titanium, ArenaStarts::Dos; replays ArenaStarts::Titanium)],
            ),
            Rule::since(
                155,
                1,
                vec![field!(clan_jenner: ClanJenner; columns ClanJenner::Iic, ClanJenner::Iic; stores ClanJenner::InnerSphere, ClanJenner::Iic; replays ClanJenner::InnerSphere)],
            ),
            Rule::since(
                156,
                1,
                vec![field!(scene_formations: SceneFormations; columns SceneFormations::Standard, SceneFormations::Standard; stores SceneFormations::Authored, SceneFormations::Standard; replays SceneFormations::Authored)],
            ),
            Rule::since(
                157,
                1,
                vec![field!(way_out: WayOut; columns WayOut::Presses, WayOut::BacksOff; stores WayOut::Presses, WayOut::BacksOff; replays WayOut::Presses)],
            ),
            Rule::since(
                158,
                1,
                vec![field!(wake_together: WakeTogether; columns WakeTogether::Alone, WakeTogether::Together; stores WakeTogether::Alone, WakeTogether::Together; replays WakeTogether::Alone)],
            ),
            Rule::since(
                159,
                1,
                vec![field!(quick_start: QuickStart; columns QuickStart::Cold, QuickStart::Quick; stores QuickStart::Cold, QuickStart::Quick; replays QuickStart::Cold)],
            ),
            Rule::since(
                160,
                1,
                vec![field!(range_falloff: RangeFalloff; columns RangeFalloff::Whole, RangeFalloff::Falls; stores RangeFalloff::Whole, RangeFalloff::Falls; replays RangeFalloff::Whole)],
            ),
            Rule::since(
                161,
                1,
                vec![field!(long_fire: LongFire; columns LongFire::Listed, LongFire::Long; stores LongFire::Listed, LongFire::Long; replays LongFire::Listed)],
            ),
        ]
    }

    /// One row of the table, in both columns: a career stores each value
    /// and reads it back, a recording too; a career cut back to before the
    /// rule takes its preset's column; a recording cut back replays the
    /// value before the rule, and every field older than the cut as
    /// recorded (each later rule's fields carried over from the preset);
    /// the bytes that are no value are refused; then the test's own lines.
    fn check_rule(rule: &Rule, table: &[Rule], appended: &dyn Fn(u16) -> usize) {
        let test = rule.test.unwrap_or_default();
        let came_in = rule.came_in;
        let cut = *rule.careers_at.last().expect("a row is cut back");
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            for field in &rule.fields {
                field.column(test, &preset);
            }
            let stored = rule.fields.iter().map(|f| f.stored()).max().unwrap_or(0);
            for n in 0..stored {
                let mut file = fixture();
                file.ruleset = preset;
                for field in &rule.fields {
                    field.store(&mut file.ruleset.rules, n);
                }
                let loaded = decode(&encode(&file)).expect("it loads").ruleset;
                assert_eq!(
                    loaded, file.ruleset,
                    "{test}: version {came_in} reads it ({n})"
                );
                assert_eq!(
                    decode_ruleset(&encode_ruleset(&file.ruleset)),
                    Ok(file.ruleset),
                    "{test}: a recording at {came_in} keeps it ({n})"
                );
            }
            for &version in &rule.careers_at {
                let mut file = fixture();
                file.ruleset = preset;
                // The footing's column as 31 to 34 stored it: 1, then 2
                // from 33 (today's 3 is 35's).
                if (31..33).contains(&version) {
                    file.ruleset.rules.structure_footing = StructureFooting::Settled;
                } else if (33..35).contains(&version) {
                    file.ruleset.rules.structure_footing = StructureFooting::SettledAll;
                }
                let older = ruleset_at(&encode(&file), version);
                let loaded = decode(&older).expect("an older career loads").ruleset;
                assert_eq!(
                    loaded, preset,
                    "{test}: version {version} takes the preset's column"
                );
            }
            let recorded = encode_ruleset(&preset);
            assert_eq!(
                decode_ruleset(&recorded),
                Ok(preset),
                "{test}: today's keeps it"
            );
            let mut flown = recorded.clone();
            flown.truncate(flown.len() - appended(cut));
            flown[..2].copy_from_slice(&cut.to_le_bytes());
            // The mesa and the footing as the cut version wrote their
            // columns.
            mesa_as_stored(&mut flown, cut);
            if (31..35).contains(&cut) {
                let at = footing_index(flown.len(), cut);
                flown[at] = if cut < 33 { 1 } else { 2 };
            }
            let replayed = decode_ruleset(&flown).expect("an older recording decodes");
            for field in &rule.fields {
                field.replays(test, cut, &replayed.rules);
            }
            let mut rest = replayed.rules;
            for later in table.iter().filter(|later| later.came_in > cut) {
                for field in &later.fields {
                    field.carry(&mut rest, &preset.rules);
                }
            }
            assert_eq!(
                rest, preset.rules,
                "{test}: a recording at {cut}, the rest as recorded"
            );
            if rule.whole {
                assert_eq!(
                    replayed.presentation, preset.presentation,
                    "{test}: a recording at {cut}, its look as recorded"
                );
            }
            let end = recorded.len() - appended(came_in);
            for &(back, byte) in &rule.no_value {
                let mut bad = recorded.clone();
                bad[end - back] = byte;
                assert!(
                    decode_ruleset(&bad).is_err(),
                    "{test}: {byte} is no value ({back})"
                );
            }
            if let Some(more) = rule.more {
                more(&preset, &recorded, end);
            }
        }
    }

    /// **Every rule loads from its own version** (the tests' audit, step
    /// C14, 2026-12-08: a test a rule, each of one shape, folded into a row
    /// each of [`rule_table`]; a new rule is a new row there). Each row runs
    /// [`check_rule`]; a failing row is named by its assertion and by the
    /// list at the end. The table's bytes are the codec's
    /// ([`appended_since`]), version by version.
    #[test]
    fn every_rule_loads_from_its_own_version() {
        let table = rule_table();
        let appended = |version: u16| -> usize {
            table
                .iter()
                .filter(|rule| rule.came_in > version)
                .map(|rule| rule.bytes)
                .sum()
        };
        let first = table
            .iter()
            .flat_map(|rule| rule.careers_at.iter().copied())
            .min()
            .expect("a row");
        for version in first..=RULESET_VERSION {
            assert_eq!(
                appended(version),
                appended_since(version),
                "the table's bytes since {version}"
            );
        }
        assert_eq!(
            appended_since(74) - appended_since(77),
            1,
            "the_entry_flags_load_from_their_own_version: 77's byte alone after 74"
        );
        assert_eq!(
            appended_since(77) - appended_since(78),
            1,
            "the_debris_roof_loads_from_its_own_version: 78's byte alone after 77"
        );
        let mut failed = Vec::new();
        for rule in table.iter().filter(|rule| rule.test.is_some()) {
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_rule(rule, &table, &appended);
            }));
            if run.is_err() {
                failed.push(rule.test.unwrap_or_default());
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    /// One row of [`every_older_career_keeps_its_recordings`]: a version
    /// that gave an older byte a new value. In each of its columns, the
    /// column's value (where the test asserted it); a career that stores
    /// what the older versions stored (`then`) keeps it today; one cut back
    /// to each of `careers` takes its column and its preset; one cut back
    /// to `kept`'s version that stored another value keeps it; a recording
    /// that stored `then`, cut back to each of `recordings`, replays it; and
    /// today's career and recording keep the column. A failing assertion
    /// names the row's test.
    macro_rules! moved {
        ($test:literal, $v:literal; [$($preset:expr),+]; $f:ident $(: $column:expr)?;
         then {$($tf:ident: $tv:expr),*};
         careers [$($c:literal),+];
         kept $kv:expr, [$($k:expr),*];
         recordings [$($r:literal),*]) => {{
            for preset in [$($preset),+] {
                $(assert_eq!(preset.rules.$f, $column, "{}: the column's {}", $test, stringify!($f));)?
                let mut file = fixture();
                file.ruleset = preset;
                assert_eq!(
                    decode(&encode(&file)).expect("today's loads").ruleset,
                    preset,
                    "{}: today's career keeps its preset",
                    $test
                );
                $(file.ruleset.rules.$tf = $tv;)*
                let at = encode(&file);
                let chosen = decode(&at).expect("it loads").ruleset.rules;
                assert_eq!(
                    ($(chosen.$tf,)*),
                    ($(file.ruleset.rules.$tf,)*),
                    "{}: chosen at {}, kept",
                    $test,
                    $v
                );
                for version in [$($c),+] {
                    let loaded = decode(&ruleset_at(&at, version))
                        .expect("an older career loads")
                        .ruleset;
                    assert_eq!(
                        loaded.rules.$f, preset.rules.$f,
                        "{}: a career at {version} takes its column's {}",
                        $test,
                        stringify!($f)
                    );
                    assert_eq!(loaded, preset, "{}: and its preset, {version}", $test);
                }
                for kept in [$($k),*] {
                    let mut file = file.clone();
                    file.ruleset.rules.$f = kept;
                    let loaded = decode(&ruleset_at(&encode(&file), $kv))
                        .expect("an older career loads")
                        .ruleset;
                    assert_eq!(loaded.rules.$f, kept, "{}: {kept:?} kept at {}", $test, $kv);
                }
                let mut then = preset;
                $(then.rules.$tf = $tv;)*
                let stored = encode_ruleset(&then);
                for version in [$($r),*] {
                    let mut flown: Vec<u8> = stored.clone();
                    flown.truncate(flown.len() - appended_since(version));
                    flown[..2].copy_from_slice(&version.to_le_bytes());
                    assert_eq!(
                        decode_ruleset(&flown).map(|r| ($(r.rules.$tf,)*)),
                        Ok(($(then.rules.$tf,)*)),
                        "{}: a recording at {version} replays what it stored",
                        $test
                    );
                }
                assert_eq!(
                    decode_ruleset(&encode_ruleset(&preset)).map(|r| r.rules.$f),
                    Ok(preset.rules.$f),
                    "{}: today's recording replays its column's {}",
                    $test,
                    stringify!($f)
                );
            }
        }};
    }

    /// **`RULE` 150's one byte holds what a hired fighter does and which he
    /// flies**: each pair is kept by a career and a recording, a byte under 4
    /// is the Stuka's, one over 7 is refused, and a recording made before it
    /// replays the Stuka where a career takes his own.
    #[test]
    fn the_hired_conducts_byte_holds_his_fighter_too() {
        use HiredConduct::{Defends, Direct, Escort, Evades};
        let at = |bytes: &[u8]| bytes.len() - appended_since(150) - 1;
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            assert_eq!(preset.rules.hired_model, HiredModel::Own);
            let mut byte = 0u8;
            for model in [HiredModel::Stuka, HiredModel::Own] {
                for conduct in [Escort, Defends, Direct, Evades] {
                    let mut file = fixture();
                    file.ruleset = preset;
                    file.ruleset.rules.hired_conduct = conduct;
                    file.ruleset.rules.hired_model = model;
                    let recorded = encode_ruleset(&file.ruleset);
                    assert_eq!(recorded[at(&recorded)], byte);
                    assert_eq!(decode_ruleset(&recorded), Ok(file.ruleset));
                    assert_eq!(decode(&encode(&file)).unwrap().ruleset, file.ruleset);
                    byte += 1;
                }
            }
            let mut bad = encode_ruleset(&preset);
            let place = at(&bad);
            bad[place] = 8;
            assert!(decode_ruleset(&bad).is_err());
            let mut file = fixture();
            file.ruleset = preset;
            let career = decode(&ruleset_at(&encode(&file), 149)).unwrap().ruleset;
            assert_eq!(career, preset);
            let mut flown = encode_ruleset(&preset);
            flown.truncate(flown.len() - appended_since(149));
            flown[..2].copy_from_slice(&149u16.to_le_bytes());
            let replayed = decode_ruleset(&flown).unwrap().rules;
            assert_eq!(replayed.hired_model, HiredModel::Stuka);
            assert_eq!(replayed.hired_conduct, Escort);
        }
    }

    // Frozen with the 0239cac14 encoder, before changing either column.
    #[test]
    fn classic_139_migrates_only_the_career_rules_preset() {
        let old = decode_ruleset(include_bytes!("../tests/fixtures/classic139.rule")).unwrap();
        let mut expected = Ruleset::CLASSIC;
        expected.rules.machine_gun_rounds = MachineGunRounds::Cycle;
        // A recording made before 141 replays a plain pilot's legs.
        expected.rules.target_aim = TargetAim::Legs;
        // And one made before 144 the repairs alone: gra5 runs on.
        expected.rules.objective_repairs = ObjectiveRepairs::Corrected;
        // And one made before 146 lut1's trap at its own markers.
        expected.rules.trap_markers = TrapMarkers::Windows;
        // And one made before 147 no MASC.
        expected.rules.masc = Masc::Absent;
        expected.rules.hired_fighter = HiredFighter::Absent;
        expected.rules.hired_conduct = HiredConduct::Escort;
        expected.rules.hired_model = HiredModel::Stuka;
        expected.rules.leader_selector = LeaderSelector::WorldSlot;
        expected.rules.craft_arrivals = CraftArrivals::Awaited;
        expected.rules.engine_loss = EngineLoss::Hovers;
        expected.rules.arena_starts = ArenaStarts::Titanium;
        expected.rules.clan_jenner = ClanJenner::InnerSphere;
        expected.rules.scene_formations = SceneFormations::Authored;
        expected.rules.way_out = WayOut::Presses;
        expected.rules.wake_together = WakeTogether::Alone;
        expected.rules.quick_start = QuickStart::Cold;
        expected.rules.range_falloff = RangeFalloff::Whole;
        expected.rules.long_fire = LongFire::Listed;
        assert_eq!(old, expected);
        let loaded = decode(include_bytes!("../tests/fixtures/classic139.save")).unwrap();
        assert_eq!(loaded.ruleset, Ruleset::CLASSIC);
        assert_eq!(decode(&encode(&loaded)).unwrap(), loaded);

        // A separate presentation choice does not change the rules preset.
        let mut file = fixture();
        file.ruleset = old;
        // A career saved at 139 stores no target aim: its column's (141).
        file.ruleset.rules.target_aim = Rules::CLASSIC.target_aim;
        file.ruleset.presentation = Ruleset::ENHANCED.presentation;
        let load = |file: &SaveFile| decode(&ruleset_at(&encode(file), 139)).unwrap().ruleset;
        let migrated = load(&file);
        assert_eq!(migrated.rules, Rules::CLASSIC);
        assert_eq!(migrated.presentation, file.ruleset.presentation);
        file.ruleset.rules.weapon_pace = Rules::ENHANCED.weapon_pace;
        // A Custom career saved at 139 stores no hover strafe, craft spacing
        // nor trap markers nor MASC: the default column's, Enhanced's (143,
        // 145, 146, 147).
        file.ruleset.rules.hover_strafe = Rules::ENHANCED.hover_strafe;
        file.ruleset.rules.craft_spacing = Rules::ENHANCED.craft_spacing;
        file.ruleset.rules.trap_markers = Rules::ENHANCED.trap_markers;
        file.ruleset.rules.masc = Rules::ENHANCED.masc;
        file.ruleset.rules.hired_fighter = Rules::ENHANCED.hired_fighter;
        file.ruleset.rules.hired_conduct = Rules::ENHANCED.hired_conduct;
        file.ruleset.rules.hired_model = Rules::ENHANCED.hired_model;
        file.ruleset.rules.leader_selector = Rules::ENHANCED.leader_selector;
        file.ruleset.rules.craft_arrivals = Rules::ENHANCED.craft_arrivals;
        file.ruleset.rules.engine_loss = Rules::ENHANCED.engine_loss;
        file.ruleset.rules.arena_starts = Rules::ENHANCED.arena_starts;
        file.ruleset.rules.clan_jenner = Rules::ENHANCED.clan_jenner;
        file.ruleset.rules.scene_formations = Rules::ENHANCED.scene_formations;
        file.ruleset.rules.way_out = Rules::ENHANCED.way_out;
        file.ruleset.rules.wake_together = Rules::ENHANCED.wake_together;
        file.ruleset.rules.quick_start = Rules::ENHANCED.quick_start;
        file.ruleset.rules.range_falloff = Rules::ENHANCED.range_falloff;
        file.ruleset.rules.long_fire = Rules::ENHANCED.long_fire;
        assert_eq!(load(&file), file.ruleset);
        file.ruleset = Ruleset::ENHANCED;
        assert_eq!(load(&file), file.ruleset);
    }

    /// **Every older career takes a moved value and keeps its recordings**
    /// (the tests' audit, step C14, 2026-12-08: the nine tests of a version
    /// that gave an older byte a new value, a row each of [`moved`], their
    /// own lines after it). A new value of an older byte is a new row.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_older_career_keeps_its_recordings() {
        moved!("classic_returns_to_one_round_and_keeps_its_recordings", 140;
            [Ruleset::CLASSIC]; machine_gun_rounds: MachineGunRounds::One;
            then {machine_gun_rounds: MachineGunRounds::Cycle};
            careers [139];
            kept 139, [MachineGunRounds::One, MachineGunRounds::Three];
            recordings [139]);
        let mut invalid = include_bytes!("../tests/fixtures/classic139.rule").to_vec();
        invalid[..2].copy_from_slice(&138u16.to_le_bytes());
        assert!(decode_ruleset(&invalid).is_err(), "138 has no cycle value");
        // R15's jump probe (66; a value of 62's byte): R12's forecast moves.
        moved!("the_jump_probe_takes_the_forecast_s_careers_and_keeps_its_recordings", 66;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; jump_landing: JumpLanding::Probed;
            then {jump_landing: JumpLanding::Open};
            careers [62, 65];
            kept 65, [JumpLanding::Anywhere];
            recordings [65]);

        // R18's clear ring (70; a value of 63's patrol byte, 3): the
        // aerodynes move (and from 73 on to the climb out).
        moved!("the_clear_ring_takes_the_aerodynes_careers_and_keeps_their_recordings", 70;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; craft_patrol: CraftPatrol::ClimbOut;
            then {craft_patrol: CraftPatrol::Aerodynes};
            careers [63, 66, 69];
            kept 66, [CraftPatrol::Circle, CraftPatrol::Held];
            recordings [69]);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            // The column writes 4 (73's value, R18b).
            let recorded = encode_ruleset(&preset);
            let at = recorded.len() - 2 - appended_since(63);
            assert_eq!(
                recorded[at], 4,
                "the_clear_ring_takes_the_aerodynes_careers_and_keeps_their_recordings: the column writes 4"
            );
        }

        // R18b's climb out (73, no byte appended; a value of 63's patrol
        // byte, 4): the clear ring moves.
        assert_eq!(
            appended_since(72),
            appended_since(73),
            "the_climb_out_takes_the_clear_ring_careers_and_keeps_their_recordings: 73 appends nothing after R15t's 72"
        );
        moved!("the_climb_out_takes_the_clear_ring_careers_and_keeps_their_recordings", 73;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; craft_patrol: CraftPatrol::ClimbOut;
            then {craft_patrol: CraftPatrol::Clear};
            careers [70, 71, 72];
            kept 71, [CraftPatrol::Aerodynes, CraftPatrol::Circle, CraftPatrol::Held];
            recordings [71, 72]);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            // 5 is no value.
            let mut bad = encode_ruleset(&preset);
            let at = bad.len() - 2 - appended_since(63);
            bad[at] = 5;
            assert!(
                decode_ruleset(&bad).is_err(),
                "the_climb_out_takes_the_clear_ring_careers_and_keeps_their_recordings: 5 is no value"
            );
        }

        // R15u's armed tank (75; a value of 66's drive byte): the fighting
        // drive moves (and from 79 on to its column's).
        moved!("the_armed_tank_takes_the_fighting_careers_and_keeps_its_recordings", 75;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; tank_drive;
            then {tank_drive: TankDrive::Fighting,
                  tank_armour: TankArmour::RearAsFront(crate::ruleset::TANK_ARMOUR_QUARTERS)};
            careers [66, 72, 74];
            kept 72, [TankDrive::Ordered];
            recordings []);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            // A recording at 72 that stored the fighting drive and R15s's
            // armour byte 132 (four times, whole) replays both: the drive as
            // stored, the armour as 16 quarters.
            let mut flown = encode_ruleset(&Ruleset {
                rules: Rules {
                    tank_drive: TankDrive::Fighting,
                    ..preset.rules
                },
                ..preset
            });
            let armour_at = flown.len() - 1 - appended_since(66);
            flown[armour_at] = 132;
            flown.truncate(flown.len() - appended_since(72));
            flown[..2].copy_from_slice(&72u16.to_le_bytes());
            assert_eq!(
                decode_ruleset(&flown).map(|r| (r.rules.tank_drive, r.rules.tank_armour)),
                Ok((TankDrive::Fighting, TankArmour::RearAsFront(16))),
                "the_armed_tank_takes_the_fighting_careers_and_keeps_its_recordings: a recording at 72 replays the fighting drive, four times"
            );
            // Whole factors from 32 to 127 stay whole before 75.
            let armour_at = flown.len() - 1 - (appended_since(66) - appended_since(72));
            flown[armour_at] = 255;
            assert_eq!(
                decode_ruleset(&flown).map(|r| r.rules.tank_armour),
                Ok(TankArmour::RearAsFront(508)),
                "the_armed_tank_takes_the_fighting_careers_and_keeps_its_recordings: 255 at 72"
            );
        }

        // R18d's fighters' start (76, no byte appended; a value of 60's
        // spawn clear byte, 2): R12's rule moves.
        assert_eq!(
            appended_since(75),
            appended_since(76),
            "the_fighters_start_takes_the_geometry_careers_and_keeps_their_recordings: 76 appends nothing after R15u's 75"
        );
        moved!("the_fighters_start_takes_the_geometry_careers_and_keeps_their_recordings", 76;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; spawn_clear: SpawnClear::Fighters;
            then {spawn_clear: SpawnClear::Geometry};
            careers [60, 66, 73, 74, 75];
            kept 74, [SpawnClear::Buildings];
            recordings [60, 73, 74, 75]);

        // The owner's tuning of bet2's tank (79; values of 66's bytes): both
        // columns' armed drive at four times moves to each column's.
        let then = (
            TankDrive::Armed,
            TankArmour::RearAsFront(crate::ruleset::TANK_ARMOUR_QUARTERS),
        );
        assert_ne!(
            Ruleset::CLASSIC.rules.tank_drive,
            Ruleset::ENHANCED.rules.tank_drive,
            "the_tuned_tank_takes_both_columns_careers_and_keeps_their_recordings: the columns part"
        );
        moved!("the_tuned_tank_takes_both_columns_careers_and_keeps_their_recordings", 79;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; tank_drive;
            then {tank_drive: TankDrive::Armed,
                  tank_armour: TankArmour::RearAsFront(crate::ruleset::TANK_ARMOUR_QUARTERS)};
            careers [75, 78];
            kept 78, [TankDrive::Held];
            recordings [78]);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            // One held in its fight keeps it, and the armour of then.
            let mut file = fixture();
            file.ruleset = preset;
            (
                file.ruleset.rules.tank_drive,
                file.ruleset.rules.tank_armour,
            ) = then;
            file.ruleset.rules.tank_drive = TankDrive::Held;
            let loaded = decode(&ruleset_at(&encode(&file), 78))
                .expect("78 loads")
                .ruleset
                .rules;
            assert_eq!(
                (loaded.tank_drive, loaded.tank_armour),
                (TankDrive::Held, then.1),
                "the_tuned_tank_takes_both_columns_careers_and_keeps_their_recordings: the held drive kept"
            );
        }
        // A Custom career of then (an Enhanced one with LBTs that flee)
        // takes Enhanced's tank and keeps the rest.
        let mut file = fixture();
        file.ruleset = Ruleset::ENHANCED;
        (
            file.ruleset.rules.tank_drive,
            file.ruleset.rules.tank_armour,
        ) = then;
        file.ruleset.rules.lbt_flee = LbtFlee::Authored;
        let loaded = decode(&ruleset_at(&encode(&file), 78))
            .expect("78 loads")
            .ruleset
            .rules;
        assert_eq!(
            (loaded.tank_drive, loaded.tank_armour, loaded.lbt_flee),
            (
                Rules::ENHANCED.tank_drive,
                Rules::ENHANCED.tank_armour,
                LbtFlee::Authored
            ),
            "the_tuned_tank_takes_both_columns_careers_and_keeps_their_recordings: a Custom career of then"
        );
        // So does a Classic one with them: Custom is not Classic's column,
        // as a setting the version predates reads it.
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        (
            file.ruleset.rules.tank_drive,
            file.ruleset.rules.tank_armour,
        ) = then;
        file.ruleset.rules.lbt_flee = LbtFlee::Authored;
        let loaded = decode(&ruleset_at(&encode(&file), 78))
            .expect("78 loads")
            .ruleset
            .rules;
        assert_eq!(
            loaded.tank_drive,
            Rules::ENHANCED.tank_drive,
            "the_tuned_tank_takes_both_columns_careers_and_keeps_their_recordings: a Classic one with them"
        );

        // Every pair at its origins (80; a value of 30's byte): the narrow
        // form moves.
        moved!("the_full_pair_frame_takes_the_narrow_careers_and_keeps_their_recordings", 80;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; pair_frame: PairFrame::Origins;
            then {pair_frame: PairFrame::Vehicles};
            careers [30, 66, 79];
            kept 72, [PairFrame::Positions];
            recordings [79]);

        // Enhanced's weapon pace, the balance pass (96; a value of 81's
        // byte): the retiming moves (and from 103 on to the range pass).
        moved!("the_balance_pass_takes_the_retimed_careers_and_keeps_their_recordings", 96;
            [Ruleset::ENHANCED]; weapon_pace;
            then {weapon_pace: WeaponPace::Retimed};
            careers [81, 89, 95];
            kept RULESET_VERSION, [];
            recordings [95]);
        // A Classic career keeps the records as recorded at every version.
        for version in [81u16, 95] {
            let mut file = fixture();
            file.ruleset = Ruleset::CLASSIC;
            assert_eq!(
                decode(&ruleset_at(&encode(&file), version))
                    .expect("Classic loads")
                    .ruleset,
                Ruleset::CLASSIC,
                "the_balance_pass_takes_the_retimed_careers_and_keeps_their_recordings: Classic at {version}"
            );
        }
        // A recording at 96 replays the balance pass.
        let mut flown = encode_ruleset(&Ruleset {
            rules: Rules {
                weapon_pace: WeaponPace::Rebalanced,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        });
        flown.truncate(flown.len() - appended_since(96));
        flown[..2].copy_from_slice(&96u16.to_le_bytes());
        assert_eq!(
            decode_ruleset(&flown).map(|r| r.rules.weapon_pace),
            Ok(WeaponPace::Rebalanced),
            "the_balance_pass_takes_the_retimed_careers_and_keeps_their_recordings: a recording at 96 replays the balance pass"
        );

        // Enhanced's weapon pace, the range pass (103; a value of 81's byte):
        // the balance pass moves.
        moved!("the_range_pass_takes_the_balanced_careers_and_keeps_their_recordings", 103;
            [Ruleset::ENHANCED]; weapon_pace: WeaponPace::Ranged;
            then {weapon_pace: WeaponPace::Rebalanced};
            careers [96, 101, 102];
            kept RULESET_VERSION, [];
            recordings [102]);
        // A Classic career keeps the records as recovered at every version.
        for version in [96u16, 102, 103] {
            let mut file = fixture();
            file.ruleset = Ruleset::CLASSIC;
            assert_eq!(
                decode(&ruleset_at(&encode(&file), version))
                    .expect("Classic loads")
                    .ruleset,
                Ruleset::CLASSIC,
                "the_range_pass_takes_the_balanced_careers_and_keeps_their_recordings: Classic at {version}"
            );
        }
        // No fifth value.
        let mut bad = encode_ruleset(&Ruleset::ENHANCED);
        let pace = bad.len() - 1 - appended_since(81);
        assert_eq!(
            bad[pace], 3,
            "the_range_pass_takes_the_balanced_careers_and_keeps_their_recordings: the byte is 81's"
        );
        bad[pace] = 4;
        assert!(
            decode_ruleset(&bad).is_err(),
            "the_range_pass_takes_the_balanced_careers_and_keeps_their_recordings: 4 is no value"
        );

        // Classic's one cursor (133, no byte appended; a value of 129's
        // byte, 2): Classic's sweep moves; a recording keeps it.
        assert_eq!(
            appended_since(132),
            appended_since(133),
            "the_one_cursor_takes_classic_s_sweep_careers_and_keeps_their_recordings: 133 appends nothing"
        );
        // The column is 134's toggle since `RULE` 134 moved Classic's
        // column again: a sweep career still takes whatever the column is.
        moved!("the_one_cursor_takes_classic_s_sweep_careers_and_keeps_their_recordings", 133;
            [Ruleset::CLASSIC]; group_keys: GroupKeys::Toggle;
            then {group_keys: GroupKeys::Sweep};
            careers [126, 129, 132];
            kept 132, [GroupKeys::Walk];
            recordings [129, 132]);
        // An Enhanced career that chose the sweep at 132 keeps it.
        let mut file = fixture();
        file.ruleset = Ruleset::ENHANCED;
        file.ruleset.rules.group_keys = GroupKeys::Sweep;
        assert_eq!(
            decode(&ruleset_at(&encode(&file), 132))
                .expect("132 loads")
                .ruleset
                .rules
                .group_keys,
            GroupKeys::Sweep,
            "the_one_cursor_takes_classic_s_sweep_careers_and_keeps_their_recordings: Enhanced's sweep kept"
        );

        // Classic's toggle (134, no byte appended; a value of 129's byte,
        // 3): Classic's sweep (129 to 132) and cursor (133) move; a
        // recording keeps what it stored; a Custom career keeps its value.
        assert_eq!(
            appended_since(133),
            appended_since(134),
            "the_group_toggle_takes_classic_s_cursor_careers_and_keeps_their_recordings: 134 appends nothing"
        );
        moved!("the_group_toggle_takes_classic_s_cursor_careers_and_keeps_their_recordings", 134;
            [Ruleset::CLASSIC]; group_keys: GroupKeys::Toggle;
            then {group_keys: GroupKeys::Cursor};
            careers [126, 133];
            kept 133, [GroupKeys::Walk, GroupKeys::Sweep];
            recordings [133]);
        // An Enhanced career that chose the cursor at 133 keeps it; 4 is no
        // value.
        let mut file = fixture();
        file.ruleset = Ruleset::ENHANCED;
        file.ruleset.rules.group_keys = GroupKeys::Cursor;
        assert_eq!(
            decode(&ruleset_at(&encode(&file), 133))
                .expect("133 loads")
                .ruleset
                .rules
                .group_keys,
            GroupKeys::Cursor,
            "the_group_toggle_takes_classic_s_cursor_careers_and_keeps_their_recordings: Enhanced's cursor kept"
        );

        // Enhanced's mode a group (135, no byte appended; a value of 129's
        // byte, 4): Enhanced's walk (129 to 134, and a career of before 129,
        // which takes its column) moves; a recording keeps what it stored; a
        // Custom career keeps its value; Classic's walk is Custom and kept.
        assert_eq!(
            appended_since(134),
            appended_since(135),
            "the_group_modes_take_enhanced_s_walk_careers_and_keep_their_recordings: 135 appends nothing"
        );
        // The column is 142's shared groups since `RULE` 137 and 142 moved
        // Enhanced's column again: a walk career still takes whatever the
        // column is.
        moved!("the_group_modes_take_enhanced_s_walk_careers_and_keep_their_recordings", 135;
            [Ruleset::ENHANCED]; group_keys: GroupKeys::Shared;
            then {group_keys: GroupKeys::Walk};
            careers [126, 129, 134];
            kept 134, [GroupKeys::Sweep, GroupKeys::Cursor, GroupKeys::Toggle];
            recordings [129, 134]);
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.rules.group_keys = GroupKeys::Walk;
        assert_eq!(
            decode(&ruleset_at(&encode(&file), 134))
                .expect("134 loads")
                .ruleset
                .rules
                .group_keys,
            GroupKeys::Walk,
            "the_group_modes_take_enhanced_s_walk_careers_and_keep_their_recordings: Classic's walk kept"
        );
        let mut bad = encode_ruleset(&Ruleset::CLASSIC);
        let keys = bad.len() - 1 - appended_since(129);
        assert_eq!(
            bad[keys], 3,
            "the_group_modes_take_enhanced_s_walk_careers_and_keep_their_recordings: the byte is 129's"
        );
        let mut groups = Ruleset::ENHANCED;
        groups.rules.group_keys = GroupKeys::Groups;
        assert_eq!(
            encode_ruleset(&groups)[keys],
            4,
            "the_group_modes_take_enhanced_s_walk_careers_and_keep_their_recordings: the modes are 4"
        );

        // Enhanced's keys together (137, no byte appended; a value of 129's
        // byte, 5): Enhanced's modes (135 and 136; a walk career of before,
        // which 135 moved) move; a recording keeps what it stored; a Custom
        // career keeps its value; Classic's modes are Custom and kept.
        assert_eq!(
            appended_since(136),
            appended_since(137),
            "the_keys_together_take_enhanced_s_mode_careers_and_keep_their_recordings: 137 appends nothing"
        );
        // The column is 142's shared groups since `RULE` 142 moved it again.
        moved!("the_keys_together_take_enhanced_s_mode_careers_and_keep_their_recordings", 137;
            [Ruleset::ENHANCED]; group_keys: GroupKeys::Shared;
            then {group_keys: GroupKeys::Groups};
            careers [126, 134, 135, 136];
            kept 136, [GroupKeys::Walk, GroupKeys::Sweep, GroupKeys::Cursor, GroupKeys::Toggle];
            recordings [135, 136]);
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.rules.group_keys = GroupKeys::Groups;
        assert_eq!(
            decode(&ruleset_at(&encode(&file), 136))
                .expect("136 loads")
                .ruleset
                .rules
                .group_keys,
            GroupKeys::Groups,
            "the_keys_together_take_enhanced_s_mode_careers_and_keep_their_recordings: Classic's modes kept"
        );
        let mut together = Ruleset::ENHANCED;
        together.rules.group_keys = GroupKeys::Together;
        assert_eq!(
            encode_ruleset(&together)[keys],
            5,
            "the_keys_together_take_enhanced_s_mode_careers_and_keep_their_recordings: the keys together are 5"
        );

        // Enhanced's shared groups (142, no byte appended; a value of 129's
        // byte, 6): Enhanced's keys together (137 to 141; a mode or walk
        // career of before, which 135 and 137 moved) move; a recording
        // keeps what it stored; a Custom career keeps its value; Classic's
        // keys together are Custom and kept.
        assert_eq!(
            appended_since(141),
            appended_since(142),
            "the_shared_groups_take_enhanced_s_keys_careers_and_keep_their_recordings: 142 appends nothing"
        );
        moved!("the_shared_groups_take_enhanced_s_keys_careers_and_keep_their_recordings", 142;
            [Ruleset::ENHANCED]; group_keys: GroupKeys::Shared;
            then {group_keys: GroupKeys::Together};
            careers [126, 134, 136, 137, 141];
            kept 141, [GroupKeys::Walk, GroupKeys::Sweep, GroupKeys::Cursor, GroupKeys::Toggle, GroupKeys::Groups];
            recordings [137, 141]);
        let mut file = fixture();
        file.ruleset = Ruleset::CLASSIC;
        file.ruleset.rules.group_keys = GroupKeys::Together;
        assert_eq!(
            decode(&ruleset_at(&encode(&file), 141))
                .expect("141 loads")
                .ruleset
                .rules
                .group_keys,
            GroupKeys::Together,
            "the_shared_groups_take_enhanced_s_keys_careers_and_keep_their_recordings: Classic's keys kept"
        );
        assert_eq!(
            encode_ruleset(&Ruleset::ENHANCED)[keys],
            6,
            "the_shared_groups_take_enhanced_s_keys_careers_and_keep_their_recordings: Enhanced's is 6"
        );
        bad[keys] = 7;
        assert!(
            decode_ruleset(&bad).is_err(),
            "the_shared_groups_take_enhanced_s_keys_careers_and_keep_their_recordings: 7 is no value"
        );

        // The MASC's columns (148, no byte appended; a value of 147's byte,
        // 2): Classic's none at 147 takes the original's, Enhanced's
        // original's takes MechWarrior Online's; a recording keeps what it
        // stored, one made at 147 its own column's of then; a Custom career
        // keeps its value.
        assert_eq!(
            appended_since(147),
            appended_since(148),
            "the_masc_columns_move_and_keep_their_recordings: 148 appends nothing"
        );
        moved!("the_masc_columns_move_and_keep_their_recordings", 148;
            [Ruleset::CLASSIC]; masc: Masc::Original;
            then {masc: Masc::Absent};
            careers [139, 142, 146, 147];
            kept 147, [Masc::Original];
            recordings [147]);
        moved!("the_masc_columns_move_and_keep_their_recordings", 148;
            [Ruleset::ENHANCED]; masc: Masc::Online;
            then {masc: Masc::Original};
            careers [139, 142, 146, 147];
            kept 147, [Masc::Absent];
            recordings [147]);
        let masc = encode_ruleset(&Ruleset::ENHANCED).len() - 1 - appended_since(148);
        for (value, read) in [(0, Masc::Absent), (1, Masc::Original), (2, Masc::Online)] {
            let mut bytes = encode_ruleset(&Ruleset::ENHANCED);
            bytes[masc] = value;
            assert_eq!(decode_ruleset(&bytes).map(|r| r.rules.masc), Ok(read));
        }
        let mut bytes = encode_ruleset(&Ruleset::ENHANCED);
        bytes[masc] = 3;
        assert!(decode_ruleset(&bytes).is_err(), "3 is no value");

        // The hired fighter in Classic's column (150; a value of 149's byte):
        // Classic's none at 149 takes him; a recording made at 149 replays
        // what it stored.
        moved!("the_hired_fighter_comes_to_classic_and_a_recording_keeps_its_own", 150;
            [Ruleset::CLASSIC]; hired_fighter: HiredFighter::Flown;
            then {hired_fighter: HiredFighter::Absent};
            careers [139, 146, 148, 149];
            kept 149, [];
            recordings [149]);
        // An Enhanced career that was set to fly without him keeps that.
        let mut file = fixture();
        file.ruleset = Ruleset::ENHANCED;
        file.ruleset.rules.hired_fighter = HiredFighter::Absent;
        let loaded = decode(&ruleset_at(&encode(&file), 149)).expect("it loads");
        assert_eq!(loaded.ruleset, file.ruleset, "a Custom career of 149");

        // gra5's protect closed (144, no byte appended; a value of 52's
        // byte, 2), both columns' (the owner: "Yes, Classic too for
        // GRA5"): either column's repairs (52 to 143, and a career of
        // before 52, which takes its column) move; a recording keeps what
        // it stored; a Custom career keeps its value.
        assert_eq!(
            appended_since(143),
            appended_since(144),
            "both_columns_close_gra5_s_protect_and_keep_their_recordings: 144 appends nothing"
        );
        moved!("both_columns_close_gra5_s_protect_and_keep_their_recordings", 144;
            [Ruleset::CLASSIC, Ruleset::ENHANCED]; objective_repairs: ObjectiveRepairs::Closed;
            then {objective_repairs: ObjectiveRepairs::Corrected};
            careers [51, 52, 100, 126, 127, 128, 129, 130, 133, 134, 135, 136, 137, 139, 141, 142, 143];
            kept 143, [ObjectiveRepairs::Authored];
            recordings [52, 100, 143]);
        // A Custom career that stored the repairs alone keeps them: one
        // other rule off its column, at each older version.
        for (column, off) in [
            (
                Rules::CLASSIC,
                Rules {
                    ai_steering: Rules::ENHANCED.ai_steering,
                    ..Rules::CLASSIC
                },
            ),
            (
                Rules::ENHANCED,
                Rules {
                    ai_steering: Rules::CLASSIC.ai_steering,
                    ..Rules::ENHANCED
                },
            ),
        ] {
            let mut file = fixture();
            file.ruleset.rules = Rules {
                objective_repairs: ObjectiveRepairs::Corrected,
                ..off
            };
            for version in [52, 100, 143] {
                let loaded = decode(&ruleset_at(&encode(&file), version))
                    .expect("an older career loads")
                    .ruleset
                    .rules;
                assert_eq!(
                    loaded.objective_repairs,
                    ObjectiveRepairs::Corrected,
                    "both_columns_close_gra5_s_protect_and_keep_their_recordings: a Custom career off {:?} kept at {version}",
                    column.preset()
                );
                assert_eq!(loaded.preset(), crate::ruleset::Preset::Custom);
            }
        }
        let mut bad = encode_ruleset(&Ruleset::CLASSIC);
        let repairs = bad.len() - 1 - appended_since(52);
        for preset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            assert_eq!(
                encode_ruleset(&preset)[repairs],
                2,
                "both_columns_close_gra5_s_protect_and_keep_their_recordings: each column's is 2, 52's byte"
            );
        }
        bad[repairs] = 3;
        assert!(
            decode_ruleset(&bad).is_err(),
            "both_columns_close_gra5_s_protect_and_keep_their_recordings: 3 is no value"
        );
    }

    /// A save with its `RULE` chunk cut back to `version`.
    fn ruleset_at(bytes: &[u8], version: u16) -> Vec<u8> {
        let mut out = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let tag: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            let mut body = bytes[at + 8..at + 8 + len].to_vec();
            if tag == TAG_RULESET {
                // `buz1scn1`'s mesa as the cut-back version stored it: its
                // third value (mended, 2) is version 44's; from 34 to 43 the
                // column was lowered (1).
                if (34..44).contains(&version) {
                    let mesa = body.len() - 1 - appended_since(34);
                    if body[mesa] == 2 {
                        body[mesa] = 1;
                    }
                }
                // bet2's tank as the cut-back version stored either column:
                // from 66 to 78 both columns' drive (the fighting drive, 2,
                // before 75, the armed, 3, from it) at four times (132);
                // Classic's half ration (5) at x1.75 (166) and Enhanced's
                // split (7) at x5.25 (180) are 79's.
                if (66..79).contains(&version) {
                    let drive = body.len() - 2 - appended_since(66);
                    if matches!((body[drive], body[drive + 1]), (5, 166) | (7, 180)) {
                        body[drive] = if version < 75 { 2 } else { 3 };
                        body[drive + 1] = 132;
                    }
                }
                // The pair frame as the cut-back version stored both
                // columns: from 30 to 79 the narrow form (1), where 80's
                // full form (2) is today's.
                if (30..80).contains(&version) {
                    let frame = body.len() - 3 - appended_since(30);
                    if body[frame] == 2 {
                        body[frame] = 1;
                    }
                }
                // Enhanced's weapon pace as the cut-back version stored it:
                // from 96 to 102 the balance pass (2), where 103's range
                // pass (3) is today's; from 81 to 95 the retiming (1).
                if (81..103).contains(&version) {
                    let pace = body.len() - 1 - appended_since(81);
                    if body[pace] == 3 {
                        body[pace] = 2;
                    }
                }
                if (81..96).contains(&version) {
                    let pace = body.len() - 1 - appended_since(81);
                    if body[pace] == 2 {
                        body[pace] = 1;
                    }
                }
                // The objective repairs as the cut-back version stored
                // either column: from 52 to 143 the repairs alone (1),
                // where 144's closed protect (2) is today's.
                if (52..144).contains(&version) {
                    let repairs = body.len() - 1 - appended_since(52);
                    if body[repairs] == 2 {
                        body[repairs] = 1;
                    }
                }
                body.truncate(body.len() - appended_since(version));
                body[..2].copy_from_slice(&version.to_le_bytes());
            }
            push_chunk(&mut out, tag, &body);
            at += 8 + len;
        }
        out
    }

    /// **Version 21: the NARC beacon, and the sight line in Classic's
    /// column** (wave 5's F6; the owner's Q14 and Q15). The beacon
    /// round-trips. A career saved before it plants beacons; a Classic one
    /// saved at 19 or 20, which stored the original's lock as its column, loads
    /// Classic with the line; one that turned the line on keeps it, and a
    /// Custom career with the line off keeps it off. A recording made
    /// before 21 replays as flown: no beacon planted, and Classic's lock
    /// through anything at 19 and 20; at 21 it keeps what it says.
    #[test]
    fn version_21_plants_beacons_and_moves_the_sight_line_into_classic() {
        let mut file = fixture();
        file.ruleset.rules.narc_beacon = NarcBeacon::Unplanted;
        let loaded = decode(&encode(&file)).expect("it loads").ruleset;
        assert_eq!(loaded.rules.narc_beacon, NarcBeacon::Unplanted, "it reads");

        let career_at_20 = |rules: Rules| {
            let mut file = fixture();
            file.ruleset.rules = rules;
            let bytes = ruleset_at(&encode(&file), 20);
            decode(&bytes).expect("version 20 loads").ruleset.rules
        };
        let first_classic = Rules {
            missile_sight: MissileSight::Ignored,
            ..Rules::CLASSIC
        };
        let loaded = career_at_20(first_classic);
        assert_eq!(loaded, Rules::CLASSIC, "a Classic career takes the line");
        assert_eq!(
            loaded.preset(),
            crate::ruleset::Preset::Classic,
            "and keeps its preset"
        );
        assert_eq!(
            career_at_20(Rules::CLASSIC),
            Rules::CLASSIC,
            "one that set the line keeps it"
        );
        let enhanced_off = Rules {
            missile_sight: MissileSight::Ignored,
            ..Rules::ENHANCED
        };
        assert_eq!(
            career_at_20(enhanced_off),
            enhanced_off,
            "a Custom career keeps the line off"
        );
        assert_eq!(
            career_at_20(Rules::ENHANCED),
            Rules::ENHANCED,
            "an Enhanced career plants beacons"
        );

        let recorded_at = |rules: Rules, version: u16| {
            let mut bytes = encode_ruleset(&Ruleset {
                rules,
                ..Ruleset::ENHANCED
            });
            bytes.truncate(bytes.len() - appended_since(version));
            bytes[..2].copy_from_slice(&version.to_le_bytes());
            decode_ruleset(&bytes).expect("decodes").rules
        };
        // Every recording here predates 23, so its wreck part is authored,
        // 24, so its missiles steer at the sphere's centre, 27, so its
        // empty sections are lost, and 28, so a lost leg grants nothing.
        let unplanted = |rules: Rules| Rules {
            narc_beacon: NarcBeacon::Unplanted,
            wreck_parts: WreckParts::Authored,
            missile_aim: MissileAim::SphereCentre,
            empty_sections: EmptySections::Lost,
            disable_on_leg: DisableOnLeg::Deadline,
            relief_ai: ReliefAi::Recovered,
            pair_frame: PairFrame::Positions,
            flyer_class: FlyerClass::RestHeight,
            head_throw: HeadThrow::Kept,
            structure_footing: StructureFooting::Authored,
            flyer_wrecks: FlyerWrecks::Hover,
            walk_off: WalkOff::Follow,
            buz1_mesa: Buz1Mesa::Authored,
            splash_centre: SplashCentre::Position,
            wreck_burn: WreckBurn::AtDeath,
            ai_probe: AiProbe::Level,
            path_repairs: PathRepairs::Before,
            actor_gravity: ActorGravity::Standard,
            spa2_repairs: Spa2Repairs::Before,
            spawn_drop: SpawnDrop::Fall,
            manoeuvre_gate: ManoeuvreGate::Every,
            ai_steering: AiSteering::Recovered,
            objective_repairs: ObjectiveRepairs::Authored,
            spawn_placement: SpawnPlacement::Authored,
            obstacle_side: ObstacleSide::Centre,
            world_collision: WorldCollision::Before,
            ai_hold: AiHold::HandedBack,
            ai_reach: AiReach::FromCentre,
            splash_heat: SplashHeat::Delivered,
            spawn_clear: SpawnClear::Buildings,
            unbound_targets: UnboundTargets::Pending,
            jump_landing: JumpLanding::Anywhere,
            craft_climb: CraftClimb::PerUpdate,
            craft_patrol: CraftPatrol::Held,
            craft_course: CraftCourse::Cached,
            formation_frame: FormationFrame::Unconverted,
            flamer_heat_cap: FlamerHeatCap::Uncapped,
            tank_drive: TankDrive::Held,
            tank_armour: TankArmour::AsAuthored,
            held_wake: HeldWake::Authored,
            craft_defence: CraftDefence::Authored,
            dependency_repairs: DependencyRepairs::Authored,
            spa3_pace: Spa3Pace::Original,
            craft_trail: CraftTrail::Nose,
            player_attack: PlayerAttack::Aimed,
            lbt_flee: LbtFlee::Authored,
            debris_gravity: DebrisGravity::OneG,
            entry_flags: EntryFlags::Before,
            debris_roof: DebrisRoof::Through,
            weapon_pace: WeaponPace::Recovered,
            roof_tiers: RoofTiers::Bare,
            jump_lift: JumpLift::Recovered,
            walkoff_push: WalkOffPush::Recovered,
            missile_let_go: MissileLetGo::Crawl,
            torso_draw: TorsoDraw::Salted,
            thrown_muzzles: ThrownMuzzles::FireOn,
            missing_muzzles: MissingMuzzles::StandIn,
            mek_join: MekJoin::FirstMatch,
            slope_pull: SlopePull::Level,
            missile_lead: MissileLead::Pursuit,
            splash_crowd: SplashCrowd::Shared,
            turned_boxes: TurnedBoxes::World,
            shot_ground: ShotGround::Plane,
            actor_ground: ActorGround::Plane,
            chassis_roots: ChassisRoots::Authored,
            state_entry: StateEntry::Held,
            sheet_floats: SheetFloats::Authored,
            path_clearance: PathClearance::Authored,
            actor_rest: ActorRest::Before,
            missile_agility: MissileAgility::Recovered,
            anti_missile: AntiMissile::Absent,
            slender_boxes: SlenderBoxes::Boxed,
            path_ground: PathGround::Authored,
            lead_rise: LeadRise::Level,
            path_keep_off: PathKeepOff::Charges,
            stripped_wreck: StrippedWreck::WholeBox,
            ai_lead: AiLead::Unled,
            ai_group_fire: AiGroupFire::Cursor,
            sealed_boxes: SealedBoxes::Boxed,
            landing: Landing::Hover,
            sealed_floor: SealedFloor::Wide,
            open_boxes: OpenBoxes::Boxed,
            ai_backoff: AiBackoff::Forward,
            ai_standoff: AiStandoff::Flat,
            craft_routes: CraftRoutes::Straight,
            group_keys: GroupKeys::Walk,
            open_floor: OpenFloor::Wide,
            open_probe: OpenProbe::Drawn,
            bot_react: BotReact::Kept,
            machine_gun_rounds: MachineGunRounds::One,
            target_aim: TargetAim::Legs,
            hover_strafe: HoverStrafe::Off,
            craft_spacing: CraftSpacing::Off,
            trap_markers: TrapMarkers::Windows,
            masc: Masc::Absent,
            hired_fighter: HiredFighter::Absent,
            hired_conduct: HiredConduct::Escort,
            hired_model: HiredModel::Stuka,
            leader_selector: LeaderSelector::WorldSlot,
            craft_arrivals: CraftArrivals::Awaited,
            engine_loss: EngineLoss::Hovers,
            arena_starts: ArenaStarts::Titanium,
            clan_jenner: ClanJenner::InnerSphere,
            scene_formations: SceneFormations::Authored,
            way_out: WayOut::Presses,
            wake_together: WakeTogether::Alone,
            quick_start: QuickStart::Cold,
            range_falloff: RangeFalloff::Whole,
            long_fire: LongFire::Listed,
            difficulty: Difficulty::Unscaled,
            splash_sphere: SplashSphere::Origin,
            ..rules
        };
        let as_flown_at_21 = |rules: Rules| Rules {
            wreck_parts: WreckParts::Authored,
            missile_aim: MissileAim::SphereCentre,
            empty_sections: EmptySections::Lost,
            disable_on_leg: DisableOnLeg::Deadline,
            relief_ai: ReliefAi::Recovered,
            pair_frame: PairFrame::Positions,
            flyer_class: FlyerClass::RestHeight,
            head_throw: HeadThrow::Kept,
            structure_footing: StructureFooting::Authored,
            flyer_wrecks: FlyerWrecks::Hover,
            walk_off: WalkOff::Follow,
            buz1_mesa: Buz1Mesa::Authored,
            splash_centre: SplashCentre::Position,
            wreck_burn: WreckBurn::AtDeath,
            ai_probe: AiProbe::Level,
            path_repairs: PathRepairs::Before,
            actor_gravity: ActorGravity::Standard,
            spa2_repairs: Spa2Repairs::Before,
            spawn_drop: SpawnDrop::Fall,
            manoeuvre_gate: ManoeuvreGate::Every,
            ai_steering: AiSteering::Recovered,
            objective_repairs: ObjectiveRepairs::Authored,
            spawn_placement: SpawnPlacement::Authored,
            obstacle_side: ObstacleSide::Centre,
            world_collision: WorldCollision::Before,
            ai_hold: AiHold::HandedBack,
            ai_reach: AiReach::FromCentre,
            splash_heat: SplashHeat::Delivered,
            spawn_clear: SpawnClear::Buildings,
            unbound_targets: UnboundTargets::Pending,
            jump_landing: JumpLanding::Anywhere,
            craft_climb: CraftClimb::PerUpdate,
            craft_patrol: CraftPatrol::Held,
            craft_course: CraftCourse::Cached,
            formation_frame: FormationFrame::Unconverted,
            flamer_heat_cap: FlamerHeatCap::Uncapped,
            tank_drive: TankDrive::Held,
            tank_armour: TankArmour::AsAuthored,
            held_wake: HeldWake::Authored,
            craft_defence: CraftDefence::Authored,
            dependency_repairs: DependencyRepairs::Authored,
            spa3_pace: Spa3Pace::Original,
            craft_trail: CraftTrail::Nose,
            player_attack: PlayerAttack::Aimed,
            lbt_flee: LbtFlee::Authored,
            debris_gravity: DebrisGravity::OneG,
            entry_flags: EntryFlags::Before,
            debris_roof: DebrisRoof::Through,
            weapon_pace: WeaponPace::Recovered,
            roof_tiers: RoofTiers::Bare,
            jump_lift: JumpLift::Recovered,
            walkoff_push: WalkOffPush::Recovered,
            missile_let_go: MissileLetGo::Crawl,
            torso_draw: TorsoDraw::Salted,
            thrown_muzzles: ThrownMuzzles::FireOn,
            missing_muzzles: MissingMuzzles::StandIn,
            mek_join: MekJoin::FirstMatch,
            slope_pull: SlopePull::Level,
            missile_lead: MissileLead::Pursuit,
            splash_crowd: SplashCrowd::Shared,
            turned_boxes: TurnedBoxes::World,
            shot_ground: ShotGround::Plane,
            actor_ground: ActorGround::Plane,
            chassis_roots: ChassisRoots::Authored,
            state_entry: StateEntry::Held,
            sheet_floats: SheetFloats::Authored,
            path_clearance: PathClearance::Authored,
            actor_rest: ActorRest::Before,
            missile_agility: MissileAgility::Recovered,
            anti_missile: AntiMissile::Absent,
            slender_boxes: SlenderBoxes::Boxed,
            path_ground: PathGround::Authored,
            lead_rise: LeadRise::Level,
            path_keep_off: PathKeepOff::Charges,
            stripped_wreck: StrippedWreck::WholeBox,
            ai_lead: AiLead::Unled,
            ai_group_fire: AiGroupFire::Cursor,
            sealed_boxes: SealedBoxes::Boxed,
            landing: Landing::Hover,
            sealed_floor: SealedFloor::Wide,
            open_boxes: OpenBoxes::Boxed,
            ai_backoff: AiBackoff::Forward,
            ai_standoff: AiStandoff::Flat,
            craft_routes: CraftRoutes::Straight,
            group_keys: GroupKeys::Walk,
            open_floor: OpenFloor::Wide,
            open_probe: OpenProbe::Drawn,
            bot_react: BotReact::Kept,
            machine_gun_rounds: MachineGunRounds::One,
            target_aim: TargetAim::Legs,
            hover_strafe: HoverStrafe::Off,
            craft_spacing: CraftSpacing::Off,
            trap_markers: TrapMarkers::Windows,
            masc: Masc::Absent,
            hired_fighter: HiredFighter::Absent,
            hired_conduct: HiredConduct::Escort,
            hired_model: HiredModel::Stuka,
            leader_selector: LeaderSelector::WorldSlot,
            craft_arrivals: CraftArrivals::Awaited,
            engine_loss: EngineLoss::Hovers,
            arena_starts: ArenaStarts::Titanium,
            clan_jenner: ClanJenner::InnerSphere,
            scene_formations: SceneFormations::Authored,
            way_out: WayOut::Presses,
            wake_together: WakeTogether::Alone,
            quick_start: QuickStart::Cold,
            range_falloff: RangeFalloff::Whole,
            long_fire: LongFire::Listed,
            difficulty: Difficulty::Unscaled,
            splash_sphere: SplashSphere::Origin,
            ..rules
        };
        assert_eq!(
            recorded_at(first_classic, 20),
            unplanted(first_classic),
            "Classic as flown: through anything, no beacon"
        );
        assert_eq!(
            recorded_at(Rules::ENHANCED, 20),
            unplanted(Rules::ENHANCED),
            "Enhanced as flown: no beacon"
        );
        for rules in [Rules::CLASSIC, Rules::ENHANCED, unplanted(Rules::ENHANCED)] {
            assert_eq!(
                recorded_at(rules, 21),
                as_flown_at_21(rules),
                "version 21 keeps it"
            );
        }
    }

    fn find_chunk(bytes: &[u8], wanted: [u8; 4]) -> usize {
        let mut at = 0;
        while at < bytes.len() {
            let tag: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
            if tag == wanted {
                return at;
            }
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            at += 8 + len;
        }
        panic!("no {} chunk", tag_name(wanted));
    }

    fn find_chunk_opt(bytes: &[u8], wanted: [u8; 4]) -> Option<usize> {
        let mut at = 0;
        while at < bytes.len() {
            let tag: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
            if tag == wanted {
                return Some(at);
            }
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            at += 8 + len;
        }
        None
    }

    /// **A livery survives a save**; a career with none writes no chunk and
    /// saves byte for byte as before; a sold Mech's is not written; and a
    /// malformed or duplicate record is refused.
    #[test]
    fn liveries_survive_save_and_reject_bad_records() {
        let mut file = fixture();
        let before = encode(&file);
        let owned: Vec<_> = file
            .career
            .hangar
            .iter()
            .filter_map(|m| m.identity)
            .collect();
        assert!(!owned.is_empty(), "the fixture owns a Mech");
        file.career.liveries.insert(
            owned[0],
            crate::livery::Livery {
                scheme: Some("tiger desert".into()),
                number: Some(42),
                visor: None,
            },
        );
        let bytes = encode(&file);
        assert_ne!(bytes, before);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded, file);
        assert_eq!(encode(&decoded), bytes);
        // No coating chosen: version 1, which a build before coatings reads.
        let at = find_chunk(&bytes, TAG_LIVERY);
        assert_eq!(u16::from_le_bytes([bytes[at + 8], bytes[at + 9]]), 1);
        // A coating: version 2, and it survives.
        file.career.liveries.get_mut(&owned[0]).unwrap().visor = Some("gold".into());
        let coated = encode(&file);
        let at = find_chunk(&coated, TAG_LIVERY);
        assert_eq!(u16::from_le_bytes([coated[at + 8], coated[at + 9]]), 2);
        assert_eq!(decode(&coated).unwrap(), file);
        file.career.liveries.get_mut(&owned[0]).unwrap().visor = None;
        // No choices: no chunk, and the bytes of a career before liveries.
        file.career.liveries.clear();
        assert_eq!(encode(&file), before);
        // A Mech the career no longer owns keeps nothing.
        file.career.liveries.insert(
            i32::MAX,
            crate::livery::Livery {
                number: Some(3),
                ..crate::livery::Livery::default()
            },
        );
        assert_eq!(encode(&file), before);
        // A duplicate identity, an invalid name, a trailing byte: refused.
        for record in [
            vec![1, 0, 2, 0, 1, 0, 0, 0, 5, 0, 1, 0, 0, 0, 6, 0],
            vec![1, 0, 1, 0, 1, 0, 0, 0, 255, 2, b'A', b'B'],
            vec![1, 0, 1, 0, 1, 0, 0, 0, 5, 0, 9],
            vec![1, 0, 1, 0, 1, 0, 0, 0, 255, 0],
            vec![2, 0, 1, 0, 1, 0, 0, 0, 5, 0, 2, b'G', b'x'],
        ] {
            let mut invalid = before.clone();
            push_chunk(&mut invalid, TAG_LIVERY, &record);
            assert!(decode(&invalid).is_err(), "{record:?}");
        }
    }

    /// **The co-op roster survives a save** (ADR 0222 §3); a career with no
    /// player writes no chunk and saves byte for byte as before; a player
    /// whose crew record is gone is not written; and a malformed, duplicate,
    /// dangling or newer chunk is refused.
    #[test]
    fn the_coop_roster_survives_save_and_rejects_bad_chunks() {
        let mut file = fixture();
        let before = encode(&file);
        assert!(file.career.coop.is_empty());
        let crew = crate::coop::admit(&mut file.career, [7; 32], "Natasha").unwrap();
        crate::coop::set_allowance(
            &mut file.career,
            &[7; 32],
            crate::coop::Allowance::Limit(250_000),
        )
        .unwrap();
        crate::coop::charge(&mut file.career, &[7; 32], 1_000).unwrap();
        crate::coop::record_mission(&mut file.career, &[7; 32], 3).unwrap();
        let bytes = encode(&file);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded, file);
        assert_eq!(encode(&decoded), bytes);
        let at = find_chunk(&bytes, TAG_COOP);
        assert_eq!(u16::from_le_bytes([bytes[at + 8], bytes[at + 9]]), 1);
        // Unlimited survives too.
        crate::coop::set_allowance(
            &mut file.career,
            &[7; 32],
            crate::coop::Allowance::Unlimited,
        )
        .unwrap();
        assert_eq!(decode(&encode(&file)).unwrap(), file);
        // A player let go: no chunk, and the bytes of a career before co-op
        // (the crew record and its identity's allocation aside).
        let mut gone = file.clone();
        assert!(crate::coop::dismiss(&mut gone.career, &[7; 32]));
        assert!(find_chunk_opt(&encode(&gone), TAG_COOP).is_none());
        // A player whose record went another way is not written.
        let mut lost = file.clone();
        lost.career.crew.retain(|p| p.identity != Some(crew));
        assert!(find_chunk_opt(&encode(&lost), TAG_COOP).is_none());
        // Bad chunks: a dangling crew identity, a bad allowance kind, a
        // trailing byte, a duplicate key, a newer version.
        let record = |version: u16, keys: &[u8], crew: i32, kind: u8, extra: &[u8]| {
            let mut body = Vec::new();
            body.extend_from_slice(&version.to_le_bytes());
            body.extend_from_slice(&(keys.len() as u16).to_le_bytes());
            for &k in keys {
                body.extend_from_slice(&[k; 32]);
                body.extend_from_slice(&crew.to_le_bytes());
                body.push(kind);
                body.extend_from_slice(&0i32.to_le_bytes());
                body.extend_from_slice(&0i32.to_le_bytes());
                body.extend_from_slice(&0u32.to_le_bytes());
                body.extend_from_slice(&0u32.to_le_bytes());
            }
            body.extend_from_slice(extra);
            body
        };
        let mut base = fixture();
        let member = base
            .career
            .crew
            .iter()
            .find(|p| !p.is_player)
            .and_then(|p| p.identity)
            .expect("the fixture has a hired crew member");
        let commander = base.career.player().and_then(|p| p.identity).unwrap();
        let plain = encode(&base);
        let mut good = plain.clone();
        push_chunk(&mut good, TAG_COOP, &record(1, &[1], member, 0, &[]));
        base.career.coop = decode(&good).unwrap().career.coop;
        assert_eq!(base.career.coop.joiners.len(), 1);
        for (label, body) in [
            ("dangling", record(1, &[1], i32::MAX, 0, &[])),
            ("the commander's", record(1, &[1], commander, 0, &[])),
            ("kind", record(1, &[1], member, 2, &[])),
            ("trailing", record(1, &[1], member, 0, &[9])),
            ("duplicate", record(1, &[1, 1], member, 0, &[])),
            ("newer", record(2, &[1], member, 0, &[])),
        ] {
            let mut invalid = plain.clone();
            push_chunk(&mut invalid, TAG_COOP, &body);
            assert!(decode(&invalid).is_err(), "{label}");
        }
        let mut twice = good.clone();
        push_chunk(&mut twice, TAG_COOP, &record(1, &[2], member, 0, &[]));
        assert!(decode(&twice).is_err(), "a second chunk");
        // A single-player career's bytes did not move.
        assert_eq!(encode(&fixture()), before);
    }

    /// **A co-op player's Mech and the company's inventory** cross to the
    /// player's Mechlab and back whole; a cut or padded record is refused.
    #[test]
    fn a_coop_mech_and_inventory_round_trip() {
        let file = fixture();
        let mech = &file.career.hangar[0];
        let inventory = &file.career.inventory;
        assert!(!inventory.is_empty(), "the fixture holds items");
        let (m, i) = encode_coop_mech(mech, inventory);
        let (mech_back, items_back) = decode_coop_mech(&m, &i).unwrap();
        assert_eq!(&mech_back, mech);
        assert_eq!(&items_back, inventory);
        assert_eq!(i.len(), coop_inventory_bytes(inventory.len()));
        assert!(decode_coop_mech(&m[..m.len() - 1], &i).is_err());
        assert!(decode_coop_mech(&m, &i[..i.len() - 1]).is_err());
        let mut long = m.clone();
        long.push(0);
        assert!(decode_coop_mech(&long, &i).is_err());
        let (_, empty) = encode_coop_mech(mech, &[]);
        assert!(decode_coop_mech(&m, &empty).unwrap().1.is_empty());
        // Its repair targets, its repair reference and the lab's mark too.
        let mut worn = mech.clone();
        worn.repair_levels = Some([[7, 3, 5]; 8]);
        worn.repair_config = Some(config("reference"));
        worn.lab_committed = !worn.lab_committed;
        let (m, i) = encode_coop_mech(&worn, inventory);
        assert_eq!(decode_coop_mech(&m, &i).unwrap().0, worn);
    }

    /// **The lobby's Mech record carries its fire modes** (item 32, the
    /// record's version 2), so a co-op player's Mechlab shows and sets
    /// them: a Mech with a group in group fire crosses whole; one with none
    /// is written at version 1, byte for byte what it was, and a version 1
    /// record reads with every group in chain fire. A mode byte past the
    /// five groups is refused.
    #[test]
    fn a_coop_mech_carries_its_fire_modes() {
        let file = fixture();
        let inventory = &file.career.inventory;
        let plain = file.career.hangar[0].clone();
        assert_eq!(plain.group_fire, [false; 5]);
        let (m, i) = encode_coop_mech(&plain, inventory);
        assert_eq!(u16::from_le_bytes([m[0], m[1]]), 1, "no mode: version 1");
        assert_eq!(decode_coop_mech(&m, &i).unwrap().0.group_fire, [false; 5]);
        let mut moded = plain.clone();
        moded.group_fire = [true, false, true, false, false];
        let (mm, mi) = encode_coop_mech(&moded, inventory);
        assert_eq!(u16::from_le_bytes([mm[0], mm[1]]), 2, "a mode: version 2");
        assert_eq!(mi, i, "the inventory's record is as it was");
        assert_eq!(
            &mm[2..m.len()],
            &m[2..],
            "the rest as version 1, then the modes"
        );
        assert_eq!(mm.len(), m.len() + 1);
        let (back, _) = decode_coop_mech(&mm, &mi).unwrap();
        assert_eq!(back, moded);
        let mut wrong = mm.clone();
        *wrong.last_mut().unwrap() = 0b10_0000;
        assert!(decode_coop_mech(&wrong, &mi).is_err(), "a sixth group");
        assert!(decode_coop_mech(&mm[..mm.len() - 1], &mi).is_err(), "cut");
    }

    #[test]
    fn company_art_and_pending_recovery_survive_save_and_reject_bad_chunks() {
        let mut file = fixture();
        file.career.crest = Some(crate::crest::CompanyCrest {
            rgba: vec![170; crate::crest::RGBA_LEN],
        });
        file.career.pending_salvage.push(crate::salvage::Recovery {
            chassis: "tbr00".into(),
            label: "Wreck".into(),
            sections: [[10, 0, 5]; 8],
            rolls: [55; 96],
            gift: false,
            company: None,
            name: None,
        });
        let bytes = encode(&file);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded, file);
        assert_eq!(encode(&decoded), bytes);
        let mut invalid = bytes.clone();
        push_chunk(&mut invalid, TAG_CREST, &[1, 0, 0]);
        assert!(decode(&invalid).is_err());
        let old = encode(&fixture());
        let old = decode(&old).unwrap();
        assert!(old.career.crest.is_none() && old.career.pending_salvage.is_empty());
    }

    /// **The career's calendar survives a save** (item 17): the date, how
    /// well it is known, the day it keeps and what it has charged. A career
    /// without one writes no chunk and saves byte for byte as before, a
    /// reader that predates the chunk carries it as an unknown one, and a
    /// malformed, duplicate or newer chunk is refused by name.
    #[test]
    fn the_calendar_survives_save_and_rejects_bad_chunks() {
        use crate::calendar::{Calendar, Date, Job, Window};
        let before = encode(&fixture());
        assert!(find_chunk_opt(&before, TAG_CALENDAR).is_none());
        assert_eq!(decode(&before).unwrap().career.calendar, None);
        let mut file = fixture();
        let mut calendar = Calendar::known(Date::new(3045, 1, 31).unwrap());
        calendar.sign(6, Job::Generated);
        calendar.settle_flown(6);
        file.career.calendar = Some(calendar);
        let bytes = encode(&file);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded, file);
        assert_eq!(encode(&decoded), bytes);
        let saved = decoded.career.calendar.unwrap();
        assert_eq!(saved.stamp().label(), "28 February 3045");
        let mut next = saved;
        assert!(!next.settle_flown(6), "what is charged stays charged");
        next.sign(7, Job::Generated);
        next.settle_flown(7);
        assert_eq!(next.stamp().label(), "31 March 3045", "the kept day");
        // A signed contract's own dates are saved as signed, with how far
        // the deployment has got.
        let window = Window {
            begin: Date::new(3044, 12, 1).unwrap(),
            end: Date::new(3045, 1, 15).unwrap(),
        };
        let mut on_contract = Calendar::estimated(3044, 11);
        on_contract.sign(3, Job::Authored(window));
        on_contract.settle_flown(3);
        for calendar in [
            on_contract,
            Calendar::estimated(3044, 6),
            Calendar::year_only(3039),
        ] {
            file.career.calendar = Some(calendar);
            assert_eq!(decode(&encode(&file)).unwrap(), file);
        }
        file.career.calendar = Some(on_contract);
        let mut resumed = decode(&encode(&file)).unwrap().career.calendar.unwrap();
        assert!(resumed.complete(3));
        assert_eq!(resumed.stamp().label(), "15 January 3045");
        // Everything else in the save is where it was: the chunk is added
        // after the known ones and nothing before it moves.
        assert_eq!(&bytes[..before.len()], &before[..]);
        struct Record {
            version: u16,
            date: (u8, u8),
            precision: u8,
            anchor: u8,
            signed: (u8, u32, u8),
            window: [(i32, u8, u8); 2],
            extra: &'static [u8],
        }
        let good_record = || Record {
            version: 1,
            date: (2, 28),
            precision: 0,
            anchor: 31,
            signed: (1, 4, 2),
            window: [(3045, 1, 1), (3045, 3, 1)],
            extra: &[],
        };
        let body = |record: &Record| {
            let mut body = Vec::new();
            body.extend_from_slice(&record.version.to_le_bytes());
            body.extend_from_slice(&3045i32.to_le_bytes());
            body.extend_from_slice(&[record.date.0, record.date.1, record.precision]);
            body.push(record.anchor);
            body.push(record.signed.0);
            body.extend_from_slice(&record.signed.1.to_le_bytes());
            body.push(record.signed.2);
            for (year, month, day) in record.window {
                body.extend_from_slice(&year.to_le_bytes());
                body.extend_from_slice(&[month, day]);
            }
            body.extend_from_slice(&[1, 0]);
            body.extend_from_slice(record.extra);
            body
        };
        let mut good = before.clone();
        push_chunk(&mut good, TAG_CALENDAR, &body(&good_record()));
        assert!(decode(&good).unwrap().career.calendar.is_some());
        let bad: [(&str, Record); 11] = [
            (
                "no such day",
                Record {
                    date: (2, 30),
                    ..good_record()
                },
            ),
            (
                "no such month",
                Record {
                    date: (13, 1),
                    ..good_record()
                },
            ),
            (
                "precision",
                Record {
                    precision: 3,
                    ..good_record()
                },
            ),
            (
                "an estimate with a day",
                Record {
                    precision: 1,
                    ..good_record()
                },
            ),
            (
                "anchor",
                Record {
                    anchor: 0,
                    ..good_record()
                },
            ),
            (
                "trailing",
                Record {
                    extra: &[9],
                    ..good_record()
                },
            ),
            (
                "newer",
                Record {
                    version: 2,
                    ..good_record()
                },
            ),
            (
                "job kind",
                Record {
                    signed: (1, 4, 3),
                    ..good_record()
                },
            ),
            (
                "no serial",
                Record {
                    signed: (1, 0, 2),
                    ..good_record()
                },
            ),
            (
                "absent yet filled",
                Record {
                    signed: (0, 4, 2),
                    ..good_record()
                },
            ),
            (
                "an end before its start",
                Record {
                    window: [(3045, 3, 1), (3045, 1, 1)],
                    ..good_record()
                },
            ),
        ];
        for (label, record) in &bad {
            let mut invalid = before.clone();
            push_chunk(&mut invalid, TAG_CALENDAR, &body(record));
            assert!(decode(&invalid).is_err(), "{label}");
        }
        let mut short = before.clone();
        push_chunk(&mut short, TAG_CALENDAR, &body(&good_record())[..9]);
        assert!(decode(&short).is_err(), "short");
        let mut twice = good.clone();
        push_chunk(&mut twice, TAG_CALENDAR, &body(&good_record()));
        assert!(decode(&twice).is_err(), "a second chunk");
        // A mod's chunk beside it is still carried.
        let mut modded = good.clone();
        push_chunk(&mut modded, *b"MODX", &[1, 2, 3]);
        let loaded = decode(&modded).unwrap();
        assert_eq!(loaded.unknown.len(), 1);
        assert!(loaded.career.calendar.is_some());
        assert_eq!(decode(&encode(&loaded)).unwrap(), loaded);
    }

    /// **Each owned Mech's fire modes are saved with the career** (tester
    /// feedback item 23), in a chunk of their own: a career with none set
    /// writes none and its bytes are what they were; one with a mode set
    /// reads back the same, the groups in the Mech's own record; a save
    /// from before the chunk loads with every group in chain fire.
    #[test]
    fn fire_modes_are_saved_per_owned_mech_and_only_when_set() {
        let mut file = fixture();
        let before = encode(&file);
        assert!(find_chunk_opt(&before, TAG_FIRE_MODES).is_none());
        let old = decode(&before).expect("a save from before the chunk");
        assert!(old.career.hangar.iter().all(|m| m.group_fire == [false; 5]));

        // The first Mech: a weapon in group 3, groups 1 and 4 in group
        // fire. The second: nothing set.
        file.career.hangar[0].config.weapons[0].mount_metadata = 0x0200;
        let grouped = encode(&file);
        assert!(
            find_chunk_opt(&grouped, TAG_FIRE_MODES).is_none(),
            "a group is the configuration's, and needs no chunk"
        );
        file.career.hangar[0].group_fire = [true, false, false, true, false];
        let bytes = encode(&file);
        let at = find_chunk(&bytes, TAG_FIRE_MODES);
        let identity = file.career.hangar[0].identity.unwrap();
        let mut record = vec![1, 0, 1, 0];
        record.extend_from_slice(&identity.to_le_bytes());
        record.push(0b0_1001);
        assert_eq!(&bytes[at + 8..at + 8 + record.len()], record.as_slice());
        assert_eq!(
            u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize,
            record.len(),
            "one record: the Mech with nothing set has none"
        );
        // Nothing else in the file moved.
        assert_eq!(&bytes[..at], grouped.as_slice());
        let loaded = decode(&bytes).expect("it loads");
        assert_eq!(loaded, file);
        assert_eq!(
            loaded.career.hangar[0].config.weapons[0].constructor_selector(),
            2
        );
        assert_eq!(loaded.career.hangar[1].group_fire, [false; 5]);
        assert_eq!(encode(&loaded), bytes, "and writes back the same");
        assert!(loaded.unknown.is_empty());

        // Both Mechs set: two records, in the hangar's order.
        file.career.hangar[1].group_fire = [false, false, false, false, true];
        let both = decode(&encode(&file)).expect("it loads");
        assert_eq!(both, file);

        // Every group back in chain fire: the chunk goes.
        for mech in &mut file.career.hangar {
            mech.group_fire = [false; 5];
        }
        assert_eq!(encode(&file), grouped);
    }

    /// **The chunk is checked against what it holds, and outlives a sale
    /// it was not told of**: a record for a Mech no longer owned (a build
    /// from before the chunk keeps it verbatim, and sells the Mech) is let
    /// go; an offered Mech takes no mode; a mode byte naming a sixth
    /// group, an empty mode, the same Mech twice, a second chunk, a count
    /// that disagrees and a newer version are each refused.
    #[test]
    fn the_fire_mode_chunk_is_checked_and_survives_a_sale() {
        let file = fixture();
        let before = encode(&file);
        let owned: Vec<i32> = file
            .career
            .hangar
            .iter()
            .map(|m| m.identity.unwrap())
            .collect();
        let body = |version: u16, records: &[(i32, u8)], count: Option<u16>| {
            let mut body = version.to_le_bytes().to_vec();
            body.extend_from_slice(&count.unwrap_or(records.len() as u16).to_le_bytes());
            for (identity, bits) in records {
                body.extend_from_slice(&identity.to_le_bytes());
                body.push(*bits);
            }
            body
        };
        let with = |chunk: &[u8]| {
            let mut bytes = before.clone();
            push_chunk(&mut bytes, TAG_FIRE_MODES, chunk);
            bytes
        };

        // A sold Mech's record beside an owned one's.
        let sold = 9_000;
        assert!(!owned.contains(&sold));
        let loaded = decode(&with(&body(1, &[(sold, 0b10), (owned[1], 0b1_0000)], None)))
            .expect("a stale record is let go");
        assert_eq!(loaded.career.hangar[0].group_fire, [false; 5]);
        assert_eq!(
            loaded.career.hangar[1].group_fire,
            [false, false, false, false, true]
        );
        let offered = &loaded.contract.as_ref().unwrap().offered.mechs;
        assert!(offered.iter().all(|m| m.group_fire == [false; 5]));
        // Written back, the stale record is gone and the owned one stays.
        let again = encode(&loaded);
        let at = find_chunk(&again, TAG_FIRE_MODES);
        assert_eq!(
            &again[at + 8..],
            body(1, &[(owned[1], 0b1_0000)], None).as_slice()
        );

        let bad: [(&str, Vec<u8>); 7] = [
            ("a sixth group", body(1, &[(owned[0], 0b10_0000)], None)),
            ("no group in group fire", body(1, &[(owned[0], 0)], None)),
            (
                "the same Mech twice",
                body(1, &[(owned[0], 1), (owned[0], 2)], None),
            ),
            ("no record", body(1, &[], None)),
            ("a count too many", body(1, &[(owned[0], 1)], Some(2))),
            (
                "a count too few",
                body(1, &[(owned[0], 1), (owned[1], 1)], Some(1)),
            ),
            ("a newer version", body(3, &[(owned[0], 1)], None)),
        ];
        for (what, chunk) in bad {
            assert!(decode(&with(&chunk)).is_err(), "{what} is refused");
        }
        let mut twice = with(&body(1, &[(owned[0], 1)], None));
        push_chunk(&mut twice, TAG_FIRE_MODES, &body(1, &[(owned[1], 1)], None));
        assert!(decode(&twice).is_err(), "a second chunk is refused");
    }

    /// **A weapon's groups, several or none, are saved with the Mech**
    /// (tester feedback item 29): only where a weapon's set is not its one
    /// group, in the `WGRP` chunk's version 2. A career with none writes
    /// what it wrote before (no chunk, or version 1 for modes alone); one
    /// with a set writes version 2, reads back the same and writes the same
    /// bytes again; a Batch 4 save (version 1) loads unchanged.
    #[test]
    fn weapon_sets_are_saved_in_wgrp_version_2_only_when_set() {
        let mut file = fixture();
        file.career.hangar[0].group_fire = [true, false, false, false, false];
        let modes_only = encode(&file);
        let at = find_chunk(&modes_only, TAG_FIRE_MODES);
        assert_eq!(
            &modes_only[at + 8..at + 10],
            &1u16.to_le_bytes(),
            "modes alone: version 1"
        );
        // A set equal to the weapon's one group is no set.
        let weapon = &file.career.hangar[1].config.weapons[0];
        let (code, own) = (
            weapon.equipment_code,
            crate::career::one_group_set(weapon.constructor_selector()),
        );
        file.career.hangar[1].weapon_sets.insert(code, own);
        assert_eq!(encode(&file), modes_only, "its own group: nothing written");
        // A weapon in groups 1 and 3 on the second Mech, which has no mode.
        assert_ne!(own, 0b101);
        file.career.hangar[1].weapon_sets.insert(code, 0b101);
        let bytes = encode(&file);
        let at = find_chunk(&bytes, TAG_FIRE_MODES);
        assert_eq!(
            &bytes[at + 8..at + 10],
            &2u16.to_le_bytes(),
            "a set: version 2"
        );
        let loaded = decode(&bytes).expect("it loads");
        assert_eq!(loaded.career.hangar[1].weapon_sets.get(&code), Some(&0b101));
        assert_eq!(loaded.career.hangar[1].weapon_set(0), 0b101);
        assert_eq!(
            loaded.career.hangar[0].group_fire,
            [true, false, false, false, false]
        );
        assert_eq!(encode(&loaded), bytes, "and writes back the same");
        // A weapon in no group.
        file.career.hangar[1].weapon_sets.insert(code, 0);
        let none = decode(&encode(&file)).expect("it loads");
        assert_eq!(none.career.hangar[1].weapon_set(0), 0, "in no group");
        // The Batch 4 save (no set) loads as it was and writes its bytes.
        let old = decode(&modes_only).expect("a version 1 chunk");
        assert!(old.career.hangar.iter().all(|m| m.weapon_sets.is_empty()));
        assert_eq!(encode(&old), modes_only);
        // A set past the five groups and codes out of order are refused.
        let identity = file.career.hangar[1].identity.unwrap();
        let record = |sets: &[(u32, u8)]| {
            let mut body = 2u16.to_le_bytes().to_vec();
            body.extend_from_slice(&1u16.to_le_bytes());
            body.extend_from_slice(&identity.to_le_bytes());
            body.push(0);
            body.extend_from_slice(&(sets.len() as u16).to_le_bytes());
            for (code, set) in sets {
                body.extend_from_slice(&code.to_le_bytes());
                body.push(*set);
            }
            body
        };
        let base = encode(&fixture());
        let with = |chunk: &[u8]| {
            let mut bytes = base.clone();
            push_chunk(&mut bytes, TAG_FIRE_MODES, chunk);
            bytes
        };
        assert!(decode(&with(&record(&[(code, 0b101)]))).is_ok());
        for (what, chunk) in [
            ("a sixth group", record(&[(code, 0b10_0000)])),
            ("codes out of order", record(&[(code + 1, 1), (code, 2)])),
            ("no mode and no set", record(&[])),
        ] {
            assert!(decode(&with(&chunk)).is_err(), "{what} is refused");
        }
    }

    /// **A lost weapon's groups are saved** while a repair can bring it
    /// back: its set is in the chunk with the fitted weapons', the layout
    /// the same. One no repair knows is let go.
    #[test]
    fn a_lost_weapons_set_is_saved_with_its_repair() {
        let mut file = fixture();
        let mech = &mut file.career.hangar[1];
        let code = mech.config.weapons[0].equipment_code;
        mech.weapon_sets.insert(code, 0b101);
        let fitted = encode(&file);
        let mech = &mut file.career.hangar[1];
        mech.repair_config = Some(mech.config.clone());
        mech.config.weapons.remove(0);
        mech.config.weapon_count = mech.config.weapons.len() as u32;
        assert!(mech.shared_weapon_sets().is_empty(), "no slot flies it");
        let bytes = encode(&file);
        let chunk = |bytes: &[u8]| {
            let at = find_chunk(bytes, TAG_FIRE_MODES);
            let length = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap());
            bytes[at..at + 8 + length as usize].to_vec()
        };
        assert_eq!(chunk(&bytes), chunk(&fitted), "the same record");
        let loaded = decode(&bytes).expect("it loads");
        assert_eq!(loaded.career.hangar[1].weapon_sets.get(&code), Some(&0b101));
        assert_eq!(encode(&loaded), bytes);
        let mech = &mut file.career.hangar[1];
        mech.repair_config.as_mut().unwrap().weapons.clear();
        let gone = decode(&encode(&file)).expect("it loads");
        assert!(gone.career.hangar[1].weapon_sets.is_empty());
    }

    /// **A launch carries the sets at its version 3** (item 29), only where
    /// a slot has one: a launch with modes alone keeps version 2's bytes.
    #[test]
    fn a_launch_carries_weapon_sets_at_version_3_only_when_one_is_set() {
        let file = fixture();
        let slot = |mech: Mech| LanceSlot {
            mech,
            person: Some(1),
            person_name: "Pilot".to_owned(),
            attributes: [1, 500, 300, 400, 1, 0, 0, 0],
            livery: None,
        };
        let mut launch = crate::career::Launch {
            generated: None,
            crest: None,
            scene: "bet1scn1".to_owned(),
            player: slot(file.career.hangar[0].clone()),
            lance: vec![slot(file.career.hangar[1].clone())],
            aerotech: None,
            star_index: 0,
            ruleset: Ruleset::ENHANCED,
        };
        launch.player.mech.group_fire = [true, false, false, false, false];
        let moded = encode_launch(&launch);
        assert_eq!(&moded[..2], &2u16.to_le_bytes(), "modes alone: version 2");
        let code = launch.lance[0].mech.config.weapons[0].equipment_code;
        launch.lance[0].mech.weapon_sets.insert(code, 0b1_0010);
        let shared = encode_launch(&launch);
        assert_eq!(&shared[..2], &3u16.to_le_bytes(), "a set: version 3");
        let read = decode_launch(&shared).expect("version 3 reads");
        assert_eq!(read, launch);
        assert_eq!(read.lance[0].mech.weapon_set(0), 0b1_0010);
        assert!(decode_launch(&moded).is_ok(), "version 2 still reads");
    }

    /// **The co-op record carries the sets at its version 3** (item 29), so
    /// a guest's lab shows and sends them; modes alone keep version 2.
    #[test]
    fn a_coop_mech_carries_its_weapon_sets_at_version_3() {
        let file = fixture();
        let inventory = &file.career.inventory;
        let mut mech = file.career.hangar[0].clone();
        mech.group_fire = [false, true, false, false, false];
        let (m2, i2) = encode_coop_mech(&mech, inventory);
        assert_eq!(
            u16::from_le_bytes([m2[0], m2[1]]),
            2,
            "modes alone: version 2"
        );
        let code = mech.config.weapons[0].equipment_code;
        mech.weapon_sets.insert(code, 0);
        let (m3, i3) = encode_coop_mech(&mech, inventory);
        assert_eq!(u16::from_le_bytes([m3[0], m3[1]]), 3, "a set: version 3");
        assert_eq!(i3, i2);
        assert_eq!(&m3[2..m2.len()], &m2[2..], "version 2's, then the sets");
        let (back, _) = decode_coop_mech(&m3, &i3).unwrap();
        assert_eq!(back, mech);
        assert_eq!(back.weapon_set(0), 0, "in no group");
        assert!(decode_coop_mech(&m3[..m3.len() - 1], &i3).is_err(), "cut");
        // A set only, no mode: version 3 carries the mode byte as zero.
        let mut plain = file.career.hangar[0].clone();
        plain.weapon_sets.insert(code, 0b11);
        let (mp, ip) = encode_coop_mech(&plain, inventory);
        assert_eq!(u16::from_le_bytes([mp[0], mp[1]]), 3);
        assert_eq!(decode_coop_mech(&mp, &ip).unwrap().0, plain);
    }

    /// **Damaged parts cross every codec** (ADR 0336), each at a version of
    /// its own that only a Mech with one is written at: the save's owned and
    /// offered Mechs, a launch with a hired aerotech and without, and the
    /// co-op record. Ammunition, codes out of order and a cut record are
    /// refused, and a mark of a part no longer fitted is not written.
    #[test]
    fn damaged_parts_cross_every_codec_and_change_no_other_record() {
        let mut file = fixture();
        let before = encode(&file);
        let code = file.career.hangar[0].config.weapons[0].equipment_code as u16;
        file.career.hangar[0].damaged_parts = [6_999].into();
        assert_eq!(encode(&file), before, "no such part is fitted");
        file.career.hangar[0].damaged_parts = [code].into();
        let mut offered = file.career.hangar[0].clone();
        offered.identity = None;
        if let Some(contract) = &mut file.contract {
            contract.offered.mechs.push(offered);
        }
        let bytes = encode(&file);
        let read = decode(&bytes).expect("version 5 reads");
        assert_eq!(read.career, file.career);
        assert_eq!(read.contract, file.contract);

        let mech = file.career.hangar[0].clone();
        let (m, i) = encode_coop_mech(&mech, &[]);
        assert_eq!(u16::from_le_bytes([m[0], m[1]]), 4);
        assert_eq!(decode_coop_mech(&m, &i).unwrap().0, mech);
        assert!(decode_coop_mech(&m[..m.len() - 1], &i).is_err(), "cut");
        for wrong in [0u16, 10_001] {
            let mut bad = m.clone();
            let at = bad.len() - 2;
            bad[at..].copy_from_slice(&wrong.to_le_bytes());
            assert!(decode_coop_mech(&bad, &i).is_err(), "{wrong}");
        }
        let mut twice = m.clone();
        let at = twice.len() - 4;
        twice[at..at + 2].copy_from_slice(&2u16.to_le_bytes());
        twice.extend(code.to_le_bytes());
        assert!(decode_coop_mech(&twice, &i).is_err(), "one part twice");
        let whole = Mech {
            damaged_parts: Default::default(),
            ..mech
        };
        let (plain, _) = encode_coop_mech(&whole, &[]);
        assert!(u16::from_le_bytes([plain[0], plain[1]]) < 4);

        let slot = |mech: &Mech| crate::career::LanceSlot {
            mech: mech.clone(),
            person: Some(1),
            person_name: "Pilot".into(),
            attributes: [0; 8],
            livery: None,
        };
        let hurt = &file.career.hangar[0];
        for aerotech in [None, Some(slot(&whole))] {
            let launch = crate::career::Launch {
                generated: None,
                crest: None,
                scene: "bet1scn1".into(),
                player: slot(&whole),
                lance: vec![slot(hurt)],
                aerotech,
                star_index: 0,
                ruleset: file.ruleset,
            };
            let bytes = encode_launch(&launch);
            assert_eq!(&bytes[..2], &5u16.to_le_bytes());
            let read = decode_launch(&bytes).expect("version 5 reads");
            assert_eq!(read.lance[0].mech.damaged_parts, hurt.damaged_parts);
            assert!(read.player.mech.damaged_parts.is_empty());
            assert_eq!(read.aerotech.is_some(), launch.aerotech.is_some());
        }
    }

    /// **A Mech's given name** (tester feedback item 41): the shell names an
    /// owned Mech by it, with its model's own beside it; 24 characters at
    /// most, the shell's glyphs only, an owned Mech's, and an empty one gives
    /// the designation back.
    #[test]
    fn a_mech_takes_a_given_name_and_an_empty_one_restores_its_designation() {
        use crate::career::{MECH_NAME_LIMIT, RenameRefusal};
        let mut career = fixture().career;
        let identity = career.hangar[0].identity.unwrap();
        let model = career.hangar[0].config.display_name.clone();
        assert_eq!(career.hangar[0].model_name(), model);
        assert_eq!(career.mech_name(&career.hangar[0]), model);
        assert_eq!(career.given_name(Some(identity)), None);
        career.rename_mech(identity, "  Lucky Strike  ").unwrap();
        assert_eq!(career.given_name(Some(identity)), Some("Lucky Strike"));
        assert_eq!(career.mech_name(&career.hangar[0]), "Lucky Strike");
        assert_eq!(
            career.hangar[0].model_name(),
            model,
            "the model keeps its own"
        );
        assert_eq!(career.given_name(None), None, "an offered Mech has none");
        let longest = "X".repeat(MECH_NAME_LIMIT);
        career.rename_mech(identity, &longest).unwrap();
        for (name, refusal) in [
            ("X".repeat(MECH_NAME_LIMIT + 1), RenameRefusal::TooLong),
            ("\u{c9}t\u{e9}".to_owned(), RenameRefusal::Glyph('\u{c9}')),
            ("a\tb".to_owned(), RenameRefusal::Glyph('\t')),
        ] {
            assert_eq!(
                career.rename_mech(identity, &name),
                Err(refusal),
                "{name:?}"
            );
        }
        assert_eq!(
            career.rename_mech(i32::MAX, "Nobody's"),
            Err(RenameRefusal::NoSuchMech)
        );
        assert_eq!(
            career.given_name(Some(identity)),
            Some(longest.as_str()),
            "a refusal changes nothing"
        );
        career.rename_mech(identity, "   ").unwrap();
        assert_eq!(career.given_name(Some(identity)), None);
        assert!(career.mech_names.is_empty());
        assert_eq!(career.mech_name(&career.hangar[0]), model);
        // A configuration with no name of its own goes by its designation.
        let mut bare = career.hangar[1].clone();
        bare.config.display_name = " ".into();
        assert_eq!(bare.model_name(), bare.designation);
    }

    /// The `MNAM` chunk's body: its version, then each record.
    fn names_body(version: u16, records: &[(i32, &str)]) -> Vec<u8> {
        let mut body = Body::default();
        body.u16(version);
        body.u16(records.len() as u16);
        for (identity, name) in records {
            body.i32(*identity);
            body.str(name);
        }
        body.bytes
    }

    /// **A given name survives a save** in its own optional chunk, `MNAM`:
    /// a career with none writes no chunk and saves byte for byte as it did
    /// before names, so an older save reads back with none and a save made
    /// now is read again as written; a sold Mech's name is not written, a
    /// stale record is let go, and a malformed or newer chunk is refused.
    #[test]
    fn a_mechs_given_name_survives_a_save_and_an_older_save_has_none() {
        let mut file = fixture();
        let before = encode(&file);
        assert!(find_chunk_opt(&before, TAG_MECH_NAMES).is_none());
        assert!(decode(&before).unwrap().career.mech_names.is_empty());
        let owned: Vec<_> = file
            .career
            .hangar
            .iter()
            .filter_map(|m| m.identity)
            .collect();
        file.career.rename_mech(owned[1], "Lucky Strike").unwrap();
        let bytes = encode(&file);
        let at = find_chunk(&bytes, TAG_MECH_NAMES);
        assert_eq!(u16::from_le_bytes([bytes[at + 8], bytes[at + 9]]), 1);
        let loaded = decode(&bytes).unwrap();
        assert_eq!(loaded, file);
        assert_eq!(
            loaded.career.mech_name(&loaded.career.hangar[1]),
            "Lucky Strike"
        );
        assert_eq!(encode(&loaded), bytes, "written again as it was read");
        assert_eq!(
            fingerprint(&before),
            FIXTURE_FINGERPRINT,
            "a career without names is the bytes it was"
        );
        // A sold Mech's name goes with it.
        let mut sold = file.clone();
        sold.career.hangar.retain(|m| m.identity != Some(owned[1]));
        let mut plain = fixture();
        plain.career.hangar.retain(|m| m.identity != Some(owned[1]));
        assert_eq!(encode(&sold), encode(&plain));
        // Cleared: no chunk, and the bytes of a career before names.
        file.career.rename_mech(owned[1], "").unwrap();
        assert_eq!(encode(&file), before);
        // A record for a Mech no longer owned is let go, not refused: a
        // build that predates the chunk keeps it through a sale.
        let mut stale = before.clone();
        push_chunk(
            &mut stale,
            TAG_MECH_NAMES,
            &names_body(1, &[(i32::MAX, "Gone")]),
        );
        assert!(decode(&stale).unwrap().career.mech_names.is_empty());
        let mut kept = before.clone();
        push_chunk(
            &mut kept,
            TAG_MECH_NAMES,
            &names_body(1, &[(owned[0], "Kept")]),
        );
        assert_eq!(
            decode(&kept).unwrap().career.given_name(Some(owned[0])),
            Some("Kept")
        );
        let long = "X".repeat(crate::career::MECH_NAME_LIMIT + 1);
        let mut trailing = names_body(1, &[(owned[0], "Kept")]);
        trailing.push(0);
        for body in [
            names_body(1, &[]),
            names_body(1, &[(owned[0], "A"), (owned[0], "B")]),
            names_body(1, &[(owned[0], "")]),
            names_body(1, &[(owned[0], " Padded")]),
            names_body(1, &[(owned[0], &long)]),
            names_body(1, &[(owned[0], "Tab\there")]),
            names_body(2, &[(owned[0], "Newer")]),
            trailing,
        ] {
            let mut invalid = before.clone();
            push_chunk(&mut invalid, TAG_MECH_NAMES, &body);
            assert!(decode(&invalid).is_err(), "{body:?}");
        }
        let mut twice = kept.clone();
        push_chunk(
            &mut twice,
            TAG_MECH_NAMES,
            &names_body(1, &[(owned[1], "Two")]),
        );
        assert!(decode(&twice).is_err(), "one chunk");
    }

    /// The `SNAM` chunk's body: its version, then each record.
    fn wreck_names_body(version: u16, records: &[(u16, u64, &str)]) -> Vec<u8> {
        let mut body = Body::default();
        body.u16(version);
        body.u16(records.len() as u16);
        for (index, print, name) in records {
            body.u16(*index);
            body.u64(*print);
            body.str(name);
        }
        body.bytes
    }

    /// `bytes` with every `tag` chunk taken out.
    fn without_chunk(bytes: &[u8], tag: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            if bytes[at..at + 4] != tag {
                out.extend_from_slice(&bytes[at..at + 8 + len]);
            }
            at += 8 + len;
        }
        out
    }

    /// **A wreck's given name survives a save of the pending pile** (ADR
    /// 0290), in its own optional chunk, `SNAM`: a pile with no name writes
    /// no chunk and saves byte for byte as it did before, so an older pile
    /// loads with none and recovers under the model's name; a record whose
    /// wreck is not in the pile (one a build that predates the chunk carried
    /// past its pile) is let go; a malformed or newer chunk is refused.
    #[test]
    fn a_pending_wrecks_given_name_survives_a_save_and_an_older_pile_has_none() {
        let wreck = |roll: u16, name: Option<&str>| crate::salvage::Recovery {
            chassis: "tbr00".into(),
            label: "Wreck".into(),
            sections: [[10, 0, 5]; 8],
            rolls: [roll; 96],
            gift: false,
            company: None,
            name: name.map(str::to_owned),
        };
        let mut file = fixture();
        file.career.pending_salvage = vec![
            wreck(55, None),
            wreck(56, Some("Lucky Strike")),
            wreck(57, Some("Second Wind")),
        ];
        let mut unnamed = file.clone();
        for record in &mut unnamed.career.pending_salvage {
            record.name = None;
        }
        let before = encode(&unnamed);
        let bytes = encode(&file);
        let loaded = decode(&bytes).unwrap();
        assert_eq!(
            loaded.career.pending_salvage, file.career.pending_salvage,
            "each wreck keeps its own name"
        );
        assert_eq!(loaded, file);
        assert_eq!(encode(&loaded), bytes, "written again as it was read");
        let at = find_chunk(&bytes, TAG_SALVAGE_NAMES);
        assert_eq!(u16::from_le_bytes([bytes[at + 8], bytes[at + 9]]), 1);
        assert_eq!(
            without_chunk(&bytes, TAG_SALVAGE_NAMES),
            before,
            "the rest is the pile's bytes as before"
        );
        // A pile with no name: no chunk, and it loads and writes back as it was.
        assert!(find_chunk_opt(&before, TAG_SALVAGE_NAMES).is_none());
        let old = decode(&before).unwrap();
        assert!(old.career.pending_salvage.iter().all(|r| r.name.is_none()));
        assert_eq!(encode(&old), before);
        // A record whose wreck is not in the pile is let go, not refused.
        let print = |i: usize| fingerprint(&salvage_body(&file.career.pending_salvage[i]));
        for body in [
            wreck_names_body(1, &[(1, print(0), "Wrong wreck")]),
            wreck_names_body(1, &[(9, print(1), "No wreck")]),
        ] {
            let mut stale = before.clone();
            push_chunk(&mut stale, TAG_SALVAGE_NAMES, &body);
            let read = decode(&stale).unwrap();
            assert!(read.career.pending_salvage.iter().all(|r| r.name.is_none()));
        }
        let mut kept = before.clone();
        push_chunk(
            &mut kept,
            TAG_SALVAGE_NAMES,
            &wreck_names_body(1, &[(0, print(0), "Kept")]),
        );
        assert_eq!(
            decode(&kept).unwrap().career.pending_salvage[0]
                .name
                .as_deref(),
            Some("Kept")
        );
        let long = "X".repeat(crate::career::MECH_NAME_LIMIT + 1);
        let mut trailing = wreck_names_body(1, &[(0, print(0), "Kept")]);
        trailing.push(0);
        for body in [
            wreck_names_body(1, &[]),
            wreck_names_body(1, &[(1, print(1), "A"), (1, print(1), "B")]),
            wreck_names_body(1, &[(2, print(2), "A"), (1, print(1), "B")]),
            wreck_names_body(1, &[(0, print(0), "")]),
            wreck_names_body(1, &[(0, print(0), " Padded")]),
            wreck_names_body(1, &[(0, print(0), &long)]),
            wreck_names_body(1, &[(0, print(0), "Tab\there")]),
            wreck_names_body(2, &[(0, print(0), "Newer")]),
            trailing,
        ] {
            let mut invalid = before.clone();
            push_chunk(&mut invalid, TAG_SALVAGE_NAMES, &body);
            assert!(decode(&invalid).is_err(), "{body:?}");
        }
        let mut twice = kept.clone();
        push_chunk(
            &mut twice,
            TAG_SALVAGE_NAMES,
            &wreck_names_body(1, &[(1, print(1), "Two")]),
        );
        assert!(decode(&twice).is_err(), "one chunk");
    }
}
