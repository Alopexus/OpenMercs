//! **The HUD's parity matrix**: named states that between them reach every
//! element [`crate::hud_original`] draws, for checking that two ways of
//! drawing the HUD agree pixel for pixel.
//!
//! `docs/PLAN_GPU_HUD.md` §6. Stage 1 draws each case before and after the
//! canvas split and requires identical layers; stage 2 draws each through the
//! CPU and GPU backends and requires the same. The states are chosen for
//! coverage, not realism: every pane mode in every slot, every relation and
//! reticle kind, the compass across its wrap, every damage band, the heat
//! thresholds, each lifecycle, and the panels drawn over everything.
//!
//! A case names a state and which entry point draws it. The frame size, the
//! art and the colours are the harness's, so one case runs at every size and
//! palette the matrix asks for.

use crate::hud::{
    CommandComputer, CommandRow, Contact, ElementDraw, HeatWarning, HudState, Lifecycle, LockOn,
    LockOnRing, ObjectiveText, PANE_COUNT, Relation, ReticleKind, SECTIONS, SectionState,
    SpeedNeedle, TARGET_NAME, TargetKind, TargetScreen, TargetState, WEAPON_NAME, WeaponPhase,
    WeaponState,
};

/// The frames and art scales the matrix is drawn at: `(width, height, scale,
/// every palette)`. The three frames of the plan with the art's own rule, the
/// original's unscaled blit at two of them, and a fractional override between
/// variants; the first run is the one drawn in every palette.
pub const RUNS: [(u32, u32, Option<f32>, bool); 6] = [
    (960, 600, None, true),
    (1920, 1080, None, false),
    (3360, 2100, None, false),
    (960, 600, Some(1.0), false),
    (3360, 2100, Some(1.0), false),
    (1920, 1080, Some(1.37), false),
];

/// Which entry point draws a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// [`crate::hud_original::draw`].
    Hud,
    /// [`crate::hud_original::draw_map_overlay`], radar mode 4.
    MapOverlay,
}

/// One state of the matrix.
#[derive(Debug, Clone)]
pub struct HudCase {
    pub name: String,
    pub entry: Entry,
    pub state: HudState,
}

fn bytes<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0; N];
    for (slot, byte) in out.iter_mut().zip(text.bytes()) {
        *slot = byte;
    }
    out
}

fn section(level: u8, destroyed: bool) -> SectionState {
    let left = 1.0 - f32::from(level) / 15.0;
    SectionState {
        armour: left,
        internal: left,
        front_armour: 20.0 * left,
        front_built: 20.0,
        rear_armour: 8.0 * left,
        rear_built: 8.0,
        destroyed,
        damage_level: level,
    }
}

/// Sections from untouched to destroyed, one band each.
fn damaged_sections() -> [SectionState; SECTIONS] {
    [
        section(0, false),
        section(3, false),
        section(6, false),
        section(9, false),
        section(12, false),
        section(14, false),
        section(15, false),
        section(15, true),
    ]
}

fn target(relation: Relation, kind: TargetKind, screen: Option<TargetScreen>) -> TargetState {
    TargetState {
        relation,
        kind,
        name: bytes::<TARGET_NAME>("Timber Wolf"),
        distance_units: 42_500.0,
        screen,
        sections: Some(damaged_sections()),
        destroyed: false,
        identified: true,
    }
}

/// A populated running HUD in a frame of `width` by `height`: weapons in
/// every phase, damage, a target on screen with contacts, heat and speed.
fn populated(width: i32, height: i32) -> HudState {
    let mut state = HudState {
        throttle: 0.6,
        speed_needle: SpeedNeedle::settled(0.6, false),
        heat: 46.0,
        heat_rate: 0.004,
        jump_fuel: Some(0.55),
        sections: damaged_sections(),
        reticle: Some((width / 2, height / 2)),
        heading_degrees: 137.5,
        torso_twist_degrees: -22.0,
        pitch_degrees: 6.0,
        speed_kph: 64,
        altitude_m: 12.5,
        radar_range: 200_000.0,
        ..HudState::default()
    };
    let names = ["ER LLAS", "LRM 15", "AC/20", "MG", "SRM 6", "PPC"];
    let phases = [
        WeaponPhase::Ready,
        WeaponPhase::Firing,
        WeaponPhase::Recycling,
        WeaponPhase::Ready,
        WeaponPhase::Recycling,
        WeaponPhase::Ready,
    ];
    for (slot, weapon) in state.weapons.iter_mut().take(names.len()).enumerate() {
        *weapon = WeaponState {
            present: true,
            ready: phases[slot] == WeaponPhase::Ready,
            selected: slot == 1,
            rounds: (slot % 2 == 1).then_some(30 - 7 * slot as i32),
            name: bytes::<WEAPON_NAME>(names[slot]),
            group: (slot % 3) as u8,
            phase: phases[slot],
            slot: slot as u8,
            band_m: [0.0, 270.0 + 180.0 * (slot % 3) as f32],
            nothing_m: 0.0,
            recycle_left_s: if phases[slot] == WeaponPhase::Recycling {
                1.5
            } else {
                0.0
            },
            recycle_spent: if phases[slot] == WeaponPhase::Recycling {
                0.4
            } else {
                0.0
            },
            destroyed: false,
        };
    }
    state.selected_name = bytes::<WEAPON_NAME>("LRM 15");
    state.target = Some(target(
        Relation::Enemy,
        TargetKind::Actor,
        Some(TargetScreen::OnScreen {
            x: width / 2 + width / 12,
            y: height / 2 - height / 20,
            half: height / 24,
        }),
    ));
    state.reticle_kind = ReticleKind::Target;
    let contacts = [
        (0.0, 30_000.0, Relation::Enemy, true, TargetKind::Actor),
        (
            -60_000.0,
            -20_000.0,
            Relation::Friendly,
            false,
            TargetKind::Actor,
        ),
        (
            95_000.0,
            10_000.0,
            Relation::Neutral,
            false,
            TargetKind::Static,
        ),
        (
            70_000.0,
            70_000.0,
            Relation::Enemy,
            false,
            TargetKind::Actor,
        ),
        (
            250_000.0,
            -40_000.0,
            Relation::Enemy,
            false,
            TargetKind::Actor,
        ),
        (
            -10_000.0,
            -180_000.0,
            Relation::Friendly,
            false,
            TargetKind::NavPoint,
        ),
    ];
    for (slot, (east, north, relation, is_target, kind)) in contacts.into_iter().enumerate() {
        state.contacts[slot] = Some(Contact {
            east,
            north,
            relation,
            is_target,
            kind,
            // Each actor turned a different way, so a review shows the marks turn.
            facing_degrees: (kind == TargetKind::Actor).then_some(slot as f32 * 70.0),
            id: 0,
        });
    }
    state
}

/// The matrix for a frame of `width` by `height` pixels. The states carry
/// frame positions (the reticle, the target box, the lock-on rings), which is
/// why the size is an argument.
#[must_use]
pub fn cases(width: u32, height: u32) -> Vec<HudCase> {
    let (w, h) = (width as i32, height as i32);
    let base = populated(w, h);
    let mut out = Vec::new();
    let mut push = |name: &str, entry: Entry, state: HudState| {
        out.push(HudCase {
            name: name.to_owned(),
            entry,
            state,
        });
    };

    push("default", Entry::Hud, HudState::default());
    push("populated", Entry::Hud, base);
    push(
        "weapons-hidden",
        Entry::Hud,
        HudState {
            show_weapons: false,
            ..base
        },
    );

    // Every pane mode in every slot.
    for mode in 0..=13u8 {
        push(
            &format!("panes-mode-{mode}"),
            Entry::Hud,
            HudState {
                pane_modes: [mode; PANE_COUNT],
                ..base
            },
        );
    }
    push(
        "target-pane-rendered",
        Entry::Hud,
        HudState {
            target_pane_rendered: true,
            radar_pane_rendered: true,
            ..base
        },
    );

    // The target: each relation on screen, off screen, a nav point, gone.
    for (label, relation) in [
        ("friendly", Relation::Friendly),
        ("enemy", Relation::Enemy),
        ("neutral", Relation::Neutral),
    ] {
        let on = base.target.and_then(|t| t.screen);
        push(
            &format!("target-{label}-on-screen"),
            Entry::Hud,
            HudState {
                target: Some(target(relation, TargetKind::Actor, on)),
                ..base
            },
        );
        push(
            &format!("target-{label}-off-screen"),
            Entry::Hud,
            HudState {
                target: Some(target(
                    relation,
                    TargetKind::Actor,
                    Some(TargetScreen::OffScreen { x: w - 8, y: h / 3 }),
                )),
                ..base
            },
        );
    }
    for (label, identified) in [("unreached", false), ("reached", true)] {
        push(
            &format!("target-navpoint-{label}"),
            Entry::Hud,
            HudState {
                target: Some(TargetState {
                    identified,
                    sections: None,
                    ..target(Relation::Neutral, TargetKind::NavPoint, None)
                }),
                ..base
            },
        );
    }
    push(
        "target-static-unidentified",
        Entry::Hud,
        HudState {
            target: Some(TargetState {
                identified: false,
                sections: None,
                ..target(Relation::Neutral, TargetKind::Static, None)
            }),
            ..base
        },
    );
    push(
        "target-destroyed",
        Entry::Hud,
        HudState {
            target: Some(TargetState {
                destroyed: true,
                ..target(Relation::Enemy, TargetKind::Actor, None)
            }),
            ..base
        },
    );
    push(
        "no-target",
        Entry::Hud,
        HudState {
            target: None,
            reticle_kind: ReticleKind::Plain,
            ..base
        },
    );

    // The lock-on flourish mid-spin, partly off the frame's edge.
    let ring = |centre: (i32, i32), half: (i32, i32), angle: f32| {
        Some(LockOnRing {
            centre,
            half,
            angle,
        })
    };
    push(
        "lock-on",
        Entry::Hud,
        HudState {
            lock_on: LockOn {
                rings: [
                    ring((w / 2 + 40, h / 2 - 10), (h / 10, h / 12), 33.0),
                    ring((w / 2 + 40, h / 2 - 10), (h / 7, h / 9), 71.5),
                    ring((w - 10, 10), (h / 5, h / 6), 118.0),
                ],
            },
            ..base
        },
    );

    // Every reticle kind, and a reticle off centre and partly off the frame.
    for (label, kind) in [
        ("inoperative", ReticleKind::Inoperative),
        ("plain", ReticleKind::Plain),
        ("target", ReticleKind::Target),
        ("missile-plain", ReticleKind::MissilePlain),
        ("missile-lock", ReticleKind::MissileLock),
        ("group-lock", ReticleKind::GroupLock),
        ("partial-lock", ReticleKind::PartialLock),
        ("no-lock", ReticleKind::NoLock),
    ] {
        push(
            &format!("reticle-{label}"),
            Entry::Hud,
            HudState {
                reticle_kind: kind,
                ..base
            },
        );
    }
    push(
        "reticle-at-edge",
        Entry::Hud,
        HudState {
            reticle: Some((3, h - 2)),
            ..base
        },
    );

    // The radar in each mode, with contacts inside, on and outside the rim,
    // and the map's overlay.
    for mode in [0u8, 1, 2] {
        push(
            &format!("radar-mode-{mode}"),
            Entry::Hud,
            HudState {
                radar_mode: mode,
                ..base
            },
        );
    }
    push(
        "radar-short-range",
        Entry::Hud,
        HudState {
            radar_range: 60_000.0,
            ..base
        },
    );
    push(
        "map-overlay",
        Entry::MapOverlay,
        HudState {
            radar_mode: 4,
            radar_pane_rendered: true,
            ..base
        },
    );
    push(
        "map-overlay-dead",
        Entry::MapOverlay,
        HudState {
            radar_mode: 4,
            lifecycle: Lifecycle::Dead,
            ..base
        },
    );

    // The compass across its wrap, with the torso twisted either way.
    for (heading, twist, pitch) in [
        (0.0, 0.0, 0.0),
        (359.6, 45.0, -12.0),
        (0.4, -90.0, 20.0),
        (90.25, 170.0, 0.0),
        (180.0, -170.0, -30.0),
        (271.9, 0.0, 30.0),
    ] {
        push(
            &format!("compass-{heading}-{twist}-{pitch}"),
            Entry::Hud,
            HudState {
                heading_degrees: heading,
                torso_twist_degrees: twist,
                pitch_degrees: pitch,
                ..base
            },
        );
    }

    // Heat across the label's thresholds and both warnings, each rate sign.
    for (heat, warning, rate) in [
        (0.0, HeatWarning::None, 0.0),
        (35.0, HeatWarning::None, -0.01),
        (72.0, HeatWarning::None, 0.02),
        (99.0, HeatWarning::Imminent, 0.05),
        (130.0, HeatWarning::Overridden, 0.08),
    ] {
        push(
            &format!("heat-{heat}"),
            Entry::Hud,
            HudState {
                heat,
                heat_warning: warning,
                heat_rate: rate,
                pane_modes: [11, 12, 13, 11, 12, 13, 9],
                ..base
            },
        );
    }

    // Speed, altitude and jump fuel at empty, partial and full, and reverse.
    for (label, speed, altitude, fuel, reverse, throttle) in [
        ("empty", 0, 0.0, Some(0.0), false, 0.0),
        ("partial", 48, 7.5, Some(0.4), false, 0.5),
        ("full", 97, 30.0, Some(1.0), false, 1.0),
        ("reverse", -21, 0.0, None, true, -0.5),
    ] {
        push(
            &format!("gauges-{label}"),
            Entry::Hud,
            HudState {
                speed_kph: speed,
                altitude_m: altitude,
                jump_fuel: fuel,
                reverse,
                throttle,
                // The recovered gauge's needle: the lever, settled.
                speed_needle: SpeedNeedle::settled(throttle.abs(), reverse),
                pane_modes: [9, 10, 9, 10, 9, 10, 9],
                ..base
            },
        );
    }

    // Undamaged and fully destroyed sections in both damage panes.
    for (label, sections) in [
        ("intact", [SectionState::default(); SECTIONS]),
        ("destroyed", [section(15, true); SECTIONS]),
    ] {
        push(
            &format!("damage-{label}"),
            Entry::Hud,
            HudState {
                sections,
                pane_modes: [1, 2, 8, 1, 2, 8, 1],
                ..base
            },
        );
    }

    // The panels: a long wrapped message, the objectives, the Command
    // Computer, MASC and autopilot.
    let mut messages = base.messages;
    messages.set(
        0,
        "Incoming transmission from the Dropship: the landing zone is under fire, all lances fall back to nav alpha and hold there until the artillery lifts",
    );
    messages.set(1, "Target destroyed");
    let mut objectives = ObjectiveText::default();
    for line in [
        "Primary: Destroy the Clan supply convoy before it reaches the Dropship",
        "Secondary: Recon Shutdown Mechs",
        "Nav-Gamma: Complete",
        "Elapsed Time: 00:12:47",
    ] {
        objectives.push(line);
    }
    let row = |key: u8, label: &'static str, detail: &'static str, available: bool| {
        Some(CommandRow {
            key,
            label,
            detail,
            available,
        })
    };
    push(
        "panels",
        Entry::Hud,
        HudState {
            messages,
            objectives: Some(objectives),
            command_computer: Some(CommandComputer {
                title: "COMMAND COMPUTER",
                rows: [
                    row(b'1', "Attack my target", "Lance", true),
                    row(b'2', "Form on me", "Lance", true),
                    row(b'3', "Hold position", "", true),
                    row(b'4', "Go to nav point", "Nav Alpha", false),
                    row(b'5', "Shut down", "", true),
                    None,
                    row(b'7', "Engage at will", "", true),
                    None,
                ],
                footer: "ESC to close",
                highlighted: Some(1),
            }),
            masc: true,
            autopilot: true,
            ..base
        },
    );

    // The lifecycles, each over a message so the bar is seen to survive.
    for (label, lifecycle) in [
        ("starting", Lifecycle::Starting),
        ("shutdown", Lifecycle::Shutdown),
        ("dead", Lifecycle::Dead),
    ] {
        push(
            &format!("lifecycle-{label}"),
            Entry::Hud,
            HudState {
                lifecycle,
                messages,
                ..base
            },
        );
    }
    // Element 20 at the viewpoint hold, over a dead Mech.
    let mut tracked = [0; crate::hud::TARGET_NAME];
    tracked[..6].copy_from_slice(b"Jenner");
    push(
        "tracking-dead",
        Entry::Hud,
        HudState {
            lifecycle: Lifecycle::Dead,
            tracking: Some(crate::hud::TrackingLine {
                name: tracked,
                dead: true,
                relation: Relation::Enemy,
            }),
            messages,
            ..base
        },
    );

    // **The sets through their transitions**: the start-up's labels, its
    // radar growing at the corner and the target pane opening there, the
    // other panes hidden; and the shutdown's shrinking radar.
    let corner = crate::overlay::Rect::new(0, h / 20, w / 6, 3);
    let mut pane_draws = [ElementDraw::Hidden; PANE_COUNT];
    pane_draws[1] = ElementDraw::At(corner);
    pane_draws[2] = ElementDraw::Normal;
    push(
        "lifecycle-starting-transitions",
        Entry::Hud,
        HudState {
            lifecycle: Lifecycle::Starting,
            weapon_labels: [true; crate::hud::WEAPON_SLOTS],
            radar_draw: ElementDraw::At(crate::overlay::Rect::new(0, 0, w / 8, w / 8)),
            pane_draws,
            ..base
        },
    );
    push(
        "lifecycle-shutdown-transitions",
        Entry::Hud,
        HudState {
            lifecycle: Lifecycle::Shutdown,
            radar_draw: ElementDraw::At(crate::overlay::Rect::new(0, 0, w / 20, w / 20)),
            pane_draws: [ElementDraw::Hidden; PANE_COUNT],
            ..base
        },
    );

    // The shot marks, one partly off the frame.
    let mut shot_marks = base.shot_marks;
    for (slot, mark) in shot_marks.iter_mut().take(5).enumerate() {
        let slot = slot as i32;
        *mark = Some((w / 2 - 30 + 15 * slot, h / 2 + 10 - 6 * slot));
    }
    shot_marks[5] = Some((1, 1));
    push("shot-marks", Entry::Hud, HudState { shot_marks, ..base });

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_names_are_unique() {
        let cases = cases(960, 600);
        let mut names: Vec<_> = cases.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len(), "duplicate case names");
        assert!(before > 60, "the matrix shrank to {before} cases");
    }
}
