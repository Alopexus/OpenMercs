//! N20's layouts, on the CPU: the locks follow what they say, the compass
//! stays upright, and the populated HUD's elements stand where a seated
//! pilot reads them with the eyes. The angular table each run prints is
//! the layouts' numeric evidence.

use super::*;
use crate::cockpit_modes::Placement as Places;
use crate::instrument::GlyphAtlas;
use crate::views::{Lens, Tangents};
use mercs_render::overlay::Rect;
use mercs_xr::session::frame_loop::{product, quaternion_roll, quaternion_yaw_pitch, rotate};

/// The stand-in's eye: square, 2364 a side (the owner's headset's), 100
/// degrees across.
const SIDE: i32 = 2364;
const HALF_FIELD: f32 = 50.0;

/// **Both eyes for a head pose**, as the stand-in turns them: yaw left,
/// pitch up, roll right, degrees; the eyes 64 mm apart about the head.
fn eyes(yaw: f32, pitch: f32, roll: f32) -> [View; 2] {
    let q = product(
        quaternion_yaw_pitch(yaw.to_radians(), pitch.to_radians()),
        quaternion_roll(roll.to_radians()),
    );
    let v = |a: [f32; 3]| Vec3::new(a[0], a[1], a[2]);
    let t = HALF_FIELD.to_radians().tan();
    [-3.2_f32, 3.2].map(|x| View {
        rect: Rect::new(0, 0, SIDE, SIDE),
        lens: Lens::OffAxis(Tangents {
            left: -t,
            right: t,
            down: -t,
            up: t,
        }),
        forward: v(rotate(q, [0.0, 0.0, -1.0])),
        up: v(rotate(q, [0.0, 1.0, 0.0])),
        offset: v(rotate(q, [x, 0.0, 0.0])),
        cockpit: None,
    })
}

fn cockpit() -> Frame {
    Frame::looking(Vec3::new(0.0, 0.0, -1.0))
}

fn frames(eyes: &[View]) -> Frames {
    Frames {
        head: crate::vr_hud_place::head_frame(eyes).expect("eyes"),
        cockpit: cockpit(),
    }
}

/// The default placement: 2 m, 55 degrees.
fn placement() -> crate::vr_hud_place::Placement {
    crate::vr_hud_place::Placement::default()
}

fn note_of(layout: Layout, eyes: &[View], element: Element) -> ElementNote {
    let frames = frames(eyes);
    let p = placement();
    let planes = planes(
        layout,
        &frames,
        Places::ACTIVE,
        p.distance(),
        p.size(),
        p.compass_pitch(),
    )
    .expect("placed");
    let k = PLACED.iter().position(|e| *e == element).expect("placed");
    noted(&frames, &planes).placed[k]
}

/// **The words**: each layout reads back from its word, steps through all
/// four and round again from the default (fixed in the cockpit since B9),
/// and is kept by its word in the settings file.
#[test]
fn the_layouts_read_step_and_keep_their_words() {
    assert_eq!(Layout::default(), Layout::Cockpit);
    assert_eq!(Layout::ALL[0], Layout::Cockpit);
    assert_eq!(Layout::ALL[1], Layout::Pilot);
    for layout in Layout::ALL {
        assert_eq!(Layout::parse(layout.word()), Some(layout));
        assert_eq!(
            Layout::parse(&format!(" {} ", layout.word().to_ascii_uppercase())),
            Some(layout)
        );
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(json, format!("\"{}\"", layout.word()));
        assert_eq!(serde_json::from_str::<Layout>(&json).unwrap(), layout);
    }
    assert_eq!(Layout::parse("visor"), None);
    assert!(Layout::Single.table().is_none());
}

/// **The setting and the lever**: a file from before N20 takes the helmet;
/// the lever's word wins and is said; a word that does not read leaves the
/// setting; the V5 cockpit anchor draws the single plane whatever the
/// setting says.
#[test]
fn the_lever_wins_and_the_cockpit_anchor_draws_one_plane() {
    use crate::vr_hud_place::{Anchor, Levers, Placement, read};
    let old: Placement =
        serde_json::from_str(r#"{"distance_cm":150,"size_degrees":60,"dash_hide":true}"#).unwrap();
    assert_eq!(old.layout, Layout::Cockpit);
    assert_eq!((old.distance_cm, old.size_degrees), (150, 60));
    let saved = Placement {
        layout: Layout::Cockpit,
        ..Placement::default()
    };
    let (r, w) = read(Levers::default(), saved);
    assert!(w.is_empty() && !r.layout_lever);
    assert_eq!(r.layout(), Layout::Cockpit);
    let (r, w) = read(
        Levers {
            layout: Some("Horizon"),
            ..Levers::default()
        },
        saved,
    );
    assert!(w.is_empty() && r.layout_lever);
    assert_eq!(r.layout(), Layout::Horizon);
    let (r, w) = read(
        Levers {
            layout: Some("visor"),
            ..Levers::default()
        },
        saved,
    );
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(!r.layout_lever);
    assert_eq!(r.layout(), Layout::Cockpit);
    let (r, _) = read(
        Levers {
            anchor: Some("cockpit"),
            layout: Some("helmet"),
            ..Levers::default()
        },
        saved,
    );
    assert_eq!(r.anchor, Anchor::Cockpit);
    assert_eq!(r.layout(), Layout::Single);
}

/// **The helmet's compass does not roll with the head**: rolled 20 degrees,
/// its plane stays level (the single plane's leans 20), and it stays 14
/// degrees over the forward; pitched 30 down it pitches with the head.
#[test]
fn the_helmet_compass_stays_upright_when_the_head_rolls() {
    // N20's flat panels: the lean (B5) turns the weapons table's plane, so
    // its lean against level is not the head's roll alone.
    crate::vr_hud_place::lean::force(Some(crate::vr_hud_place::lean::Rule::Off));
    let still = note_of(Layout::Helmet, &eyes(0.0, 0.0, 0.0), Element::Compass);
    assert!(
        still.tilt.abs() < 0.01 && still.yaw.abs() < 0.01,
        "{still:?}"
    );
    assert!((still.pitch - 14.0).abs() < 0.05, "{still:?}");
    for roll in [-20.0_f32, 20.0] {
        let rolled = note_of(Layout::Helmet, &eyes(0.0, 0.0, roll), Element::Compass);
        assert!(rolled.tilt.abs() < 0.01, "{roll}: {rolled:?}");
        // Seen from the rolled head, the upright compass stands off its up
        // by the roll, 14 degrees out.
        let off = rolled.yaw.hypot(rolled.pitch);
        assert!((off - 14.0).abs() < 0.2, "{roll}: {rolled:?}");
        assert!(
            (rolled.yaw.atan2(rolled.pitch).to_degrees().abs() - roll.abs()).abs() < 0.5,
            "{roll}: {rolled:?}"
        );
        // The head-locked weapons table rolls with the head, as the single
        // plane does.
        let weapons = note_of(Layout::Helmet, &eyes(0.0, 0.0, roll), Element::Weapons);
        assert!((weapons.tilt.abs() - 20.0).abs() < 1.0, "{weapons:?}");
    }
    let down = note_of(Layout::Helmet, &eyes(0.0, -30.0, 0.0), Element::Compass);
    assert!(
        (down.pitch - 14.0).abs() < 0.05 && down.tilt.abs() < 0.01,
        "{down:?}"
    );
    crate::vr_hud_place::lean::force(None);
}

/// **Each lock follows what it says**: turned 45 degrees, the head, upright
/// and horizon locks turn with the head and the cockpit's stays; pitched 30
/// down, the head and upright locks pitch with it and the horizon's and the
/// cockpit's hold their height.
#[test]
fn each_lock_follows_what_it_says() {
    let ahead = eyes(0.0, 0.0, 0.0);
    let turned = eyes(45.0, 0.0, 0.0);
    let down = eyes(0.0, -30.0, 0.0);
    for layout in [
        Layout::Pilot,
        Layout::Helmet,
        Layout::Horizon,
        Layout::Cockpit,
    ] {
        let mut table = layout.table().unwrap();
        // The compass as high as the setting puts it (B6).
        if layout.raises_compass() {
            table.compass.pitch = placement().compass_pitch();
        }
        for element in PLACED {
            let spot = table.spot(element);
            let rest = note_of(layout, &ahead, element);
            let t = note_of(layout, &turned, element);
            let d = note_of(layout, &down, element);
            let label = format!("{layout:?} {element:?} {spot:?}");
            // At rest every pin is at its spot from the head.
            assert!((rest.yaw - spot.yaw).abs() < 0.3, "{label}: {rest:?}");
            assert!((rest.pitch - spot.pitch).abs() < 0.3, "{label}: {rest:?}");
            // The pin's direction in the world, and its height over the
            // horizon (the vertical is the cockpit's up, the world's).
            let world = |eyes: &[View]| direction(&frames(eyes), spot).0;
            let height = |v: Vec3| v.y.clamp(-1.0, 1.0).asin().to_degrees();
            let same = |a: Vec3, b: Vec3| a.minus(b).length() < 1e-4;
            match spot.lock {
                Lock::Head | Lock::Upright | Lock::Horizon => {
                    assert!((t.yaw - rest.yaw).abs() < 0.05, "{label}: {t:?}");
                }
                // A pin fixed in the cockpit does not move as the head
                // turns: turned left, it falls to the right of the view.
                Lock::Cockpit => {
                    assert!(same(world(&turned), world(&ahead)), "{label}");
                    assert!(t.yaw > rest.yaw + 40.0, "{label}: {t:?}");
                }
            }
            match spot.lock {
                Lock::Head | Lock::Upright => {
                    assert!((d.pitch - rest.pitch).abs() < 0.05, "{label}: {d:?}");
                }
                // Pitched down, the horizon's and the cockpit's pins hold
                // their height over the horizon, and so stand higher in the
                // view.
                Lock::Horizon | Lock::Cockpit => {
                    let (r, w) = (height(world(&ahead)), height(world(&down)));
                    assert!((r - w).abs() < 0.01, "{label}: {r} {w}");
                    assert!(d.pitch > rest.pitch + 20.0, "{label}: {d:?}");
                }
            }
            // Only the head lock ever rolls with the head (a leaned panel
            // stands at its own lean against level, B5, rolled or not).
            if spot.lock != Lock::Head {
                let rolled = note_of(layout, &eyes(0.0, 0.0, 20.0), element);
                assert!(
                    (rolled.tilt - rest.tilt).abs() < 0.01,
                    "{label}: {rolled:?}"
                );
            }
        }
    }
}

/// **The centre is N06's plane**: a head-locked spot on the axis with the
/// canvas's middle pinned gives the single plane, within rounding.
#[test]
fn the_centre_spot_is_the_single_plane() {
    use crate::vr_hud_place::{Resolved, plane};
    for (yaw, pitch, roll) in [(0.0, 0.0, 0.0), (30.0, -20.0, 15.0), (-60.0, 10.0, -20.0)] {
        let eyes = eyes(yaw, pitch, roll);
        let resolved = Resolved::default();
        let single = plane(&resolved, cockpit(), &eyes);
        let p = placement();
        let centre = spot_plane(
            &frames(&eyes),
            CENTRE,
            [CANVAS.0 as f32 * 0.5, CANVAS.1 as f32 * 0.5],
            p.distance(),
            p.size(),
        );
        for (a, b) in [
            (single.origin, centre.origin),
            (single.right, centre.right),
            (single.down, centre.down),
        ] {
            let d = a.minus(b).length() / a.length().max(1.0);
            assert!(d < 1e-4, "{a:?} {b:?}");
        }
    }
}

/// **A wider HUD grows as a whole**: at 70 degrees a spot stands where the
/// single plane's point would, farther out by the tangents' ratio.
#[test]
fn a_wider_hud_scales_its_spots() {
    assert!((scaled(55.0) - 1.0).abs() < 1e-6);
    let eyes = eyes(0.0, 0.0, 0.0);
    let frames = frames(&eyes);
    let p = placement();
    let wide = planes(
        Layout::Helmet,
        &frames,
        Places::ACTIVE,
        p.distance(),
        70.0,
        p.compass_pitch(),
    )
    .unwrap();
    let compass = noted(&frames, &wide).placed[0];
    let expected = (14.0_f32.to_radians().tan() * scaled(70.0))
        .atan()
        .to_degrees();
    assert!(
        (compass.pitch - expected).abs() < 0.05,
        "{compass:?} {expected}"
    );
}

/// The populated HUD on the VR canvas, a lance of two, the objectives up.
fn populated() -> mercs_render::hud::HudState {
    let mut hud = mercs_render::hud_cases::cases(1920, 1080)
        .into_iter()
        .find(|c| c.name == "populated")
        .expect("the populated HUD case")
        .state;
    let name = |words: &str| {
        let mut out = [0u8; mercs_render::hud::LANCE_NAME];
        for (o, b) in out.iter_mut().zip(words.bytes()) {
            *o = b;
        }
        out
    };
    for (k, (chassis, pilot, health)) in [("CATAPULT", "Hanson", 0.9), ("JENNER", "Rocco", 0.4)]
        .into_iter()
        .enumerate()
    {
        hud.lance[k] = Some(mercs_render::hud::Lancemate {
            point: u8::try_from(k + 2).unwrap(),
            chassis: name(chassis),
            pilot: name(pilot),
            health,
            order: mercs_render::hud::LanceOrder::default(),
            engage_at_will: false,
            destroyed: false,
        });
    }
    hud
}

/// **Each element's angular extent from the head** in `eye`: every corner
/// of its instances' quads on its plane, yaw right and pitch up from the
/// head's middle in the head's axes; the minimum and maximum of each.
fn extents(
    canvas: &[crate::instrument::Instance],
    groups: &[VrGroup],
    plane_of: &dyn Fn(Element) -> Plane,
    head: Frame,
) -> Vec<(Element, [f32; 4])> {
    let [right, up, ahead] = axes(head);
    let mut out: Vec<(Element, [f32; 4])> = Vec::new();
    for g in groups {
        let plane = plane_of(g.element);
        let mut e = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for i in &canvas[g.start..g.end] {
            let q = i.quad;
            for c in [[q[0], q[1]], [q[2], q[1]], [q[2], q[3]], [q[0], q[3]]] {
                let d = pin_point(&plane, c).minus(head.offset).normalised();
                let yaw = d.dot(right).atan2(d.dot(ahead)).to_degrees();
                let pitch = d.dot(up).clamp(-1.0, 1.0).asin().to_degrees();
                e = [
                    e[0].min(yaw),
                    e[1].min(pitch),
                    e[2].max(yaw),
                    e[3].max(pitch),
                ];
            }
        }
        match out.iter_mut().find(|(el, _)| *el == g.element) {
            Some((_, o)) => {
                *o = [
                    o[0].min(e[0]),
                    o[1].min(e[1]),
                    o[2].max(e[2]),
                    o[3].max(e[3]),
                ]
            }
            None => out.push((g.element, e)),
        }
    }
    out
}

/// **The populated HUD's elements, single plane against each layout**, at
/// rest and at the four review poses, printed as a table (the run's
/// numeric evidence). On the single plane the compass, the weapons table
/// and the lance list all stand 9 or more degrees above the axis; in every
/// layout, at rest, each stands within an eye movement: no more than 15
/// degrees up, 12 down, and 30 either side.
#[test]
fn the_populated_elements_stand_within_an_eye_movement() {
    let hud = populated();
    let mechs = crate::enhanced_hud::Mechs {
        own: None,
        target: None,
        lance: Vec::new(),
        ground: None,
        own_weapons: Vec::new(),
    };
    let cockpit_mode = crate::enhanced_hud::Cockpit {
        placement: Places::ACTIVE,
        ..crate::enhanced_hud::Cockpit::default()
    };
    let draw = |flat: bool| {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new(CANVAS, &mut atlas);
        let groups = crate::enhanced_hud::draw_vr_grouped(
            &mut canvas,
            &hud,
            1810,
            &mechs,
            cockpit_mode,
            flat,
        );
        (std::mem::take(&mut canvas.instances), groups)
    };
    let (single_canvas, single_groups) = draw(false);
    let (flat_canvas, flat_groups) = draw(true);
    let named = |groups: &[VrGroup]| {
        for e in [
            Element::Compass,
            Element::Weapons,
            Element::Lance,
            Element::Centre,
        ] {
            assert!(groups.iter().any(|g| g.element == e), "{e:?} drawn");
        }
    };
    named(&single_groups);
    named(&flat_groups);
    let p = placement();
    let poses = [
        ("still", 0.0, 0.0, 0.0),
        ("roll-20", 0.0, 0.0, 20.0),
        ("pitch-down-30", 0.0, -30.0, 0.0),
        ("yaw-left-45", 45.0, 0.0, 0.0),
    ];
    let mut rows = Vec::new();
    for layout in Layout::ALL {
        for (pose, yaw, pitch, roll) in poses {
            let eyes = eyes(yaw, pitch, roll);
            let frames = frames(&eyes);
            let resolved = crate::vr_hud_place::Resolved::default();
            let single = crate::vr_hud_place::plane(&resolved, cockpit(), &eyes);
            let laid = planes(
                layout,
                &frames,
                Places::ACTIVE,
                p.distance(),
                p.size(),
                p.compass_pitch(),
            );
            let found = match &laid {
                Some(planes) => extents(
                    &flat_canvas,
                    &flat_groups,
                    &|e| Plane {
                        origin: planes.of(e).origin,
                        right: planes.of(e).right,
                        down: planes.of(e).down,
                    },
                    frames.head,
                ),
                None => extents(
                    &single_canvas,
                    &single_groups,
                    &|_| Plane {
                        origin: single.origin,
                        right: single.right,
                        down: single.down,
                    },
                    frames.head,
                ),
            };
            let tilt = laid.as_ref().map(|planes| noted(&frames, planes));
            for (element, e) in &found {
                let k = PLACED.iter().position(|x| x == element);
                let lean = match (k, tilt) {
                    (Some(k), Some(n)) => n.placed[k].tilt,
                    // The single plane leans as the head rolls.
                    _ => -roll,
                };
                println!(
                    "n20 extent: layout={:<8} pose={pose:<14} element={:<8} yaw {:+6.1} to {:+6.1}, pitch {:+6.1} to {:+6.1}, lean {lean:+5.1}",
                    layout.word(),
                    format!("{element:?}").to_ascii_lowercase(),
                    e[0],
                    e[2],
                    e[1],
                    e[3],
                );
                rows.push((layout, pose, *element, *e));
            }
        }
    }
    let at = |layout: Layout, pose: &str, element: Element| {
        rows.iter()
            .find(|(l, p, e, _)| *l == layout && *p == pose && *e == element)
            .map(|(_, _, _, x)| *x)
            .expect("measured")
    };
    // The single plane: everything but the centre above the axis by 9 or
    // more, the compass about 21.
    for element in PLACED {
        let e = at(Layout::Single, "still", element);
        assert!(e[1] > 9.0, "single {element:?}: {e:?}");
    }
    let compass = at(Layout::Single, "still", Element::Compass);
    assert!(compass[3] > 19.0, "{compass:?}");
    // The pilot's layouts are the owner's own placement since B7 (fixed in
    // the cockpit since B8), measured
    // against his rule in `the_owners_placement_measured_against_his_rule`;
    // this canvas draws Active's top right table, which it does not.
    for layout in [Layout::Helmet, Layout::Horizon] {
        for element in PLACED {
            let e = at(layout, "still", element);
            let label = format!("{layout:?} {element:?}: {e:?}");
            // The compass as high as its setting puts it (B6), its strip's
            // top a degree over its pin.
            let top = if element == Element::Compass && layout.raises_compass() {
                p.compass_pitch() + 2.0
            } else {
                16.0
            };
            assert!(e[3] <= top && e[1] >= -12.0, "{label}");
            // Leaned for its place (B6), the weapons table's far end reaches
            // 30.3 degrees out.
            assert!(e[0] >= -30.0 && e[2] <= 31.0, "{label}");
        }
        // The panels clear the centre's brackets either side.
        let centre = at(layout, "still", Element::Centre);
        let weapons = at(layout, "still", Element::Weapons);
        let lance = at(layout, "still", Element::Lance);
        assert!(
            weapons[0] > 11.0 && lance[2] < -9.0,
            "{layout:?}: {centre:?}"
        );
    }
    // **The text's size** at the default width, at the middle of an eye of
    // the stand-in's: each of the sizes the panels and the compass use.
    let atlas = GlyphAtlas::new();
    let radians_per_pixel = 2.0 * (p.size() * 0.5).to_radians().tan() / CANVAS.0 as f32;
    let focal = SIDE as f32 * 0.5 / HALF_FIELD.to_radians().tan();
    for (what, size) in [
        ("compass numbers", 15.0),
        ("compass heading", 20.0),
        ("objectives", 18.0),
        ("pilots", 19.0),
        ("lance names", 21.0),
        ("weapons rows", 22.0),
    ] {
        let cap = atlas.cap_height(size);
        let degrees = (cap * radians_per_pixel).atan().to_degrees();
        println!(
            "n20 text: {what:<16} size {size:4.1}: cap {cap:4.1} canvas px, {degrees:.2} degrees, {:.1} px at the eye's middle",
            focal * (cap * radians_per_pixel)
        );
        assert!(degrees > 0.4, "{what}");
    }
}

/// **The side panels are drawn flat only for a layout**: the weapons
/// table's plane leans (a perspective row) on the single plane and the
/// desktop, and is flat for a layout; the desktop's draw after a layout's
/// is the desktop's again.
#[test]
fn only_a_layout_draws_the_side_panels_flat() {
    let hud = populated();
    let mechs = crate::enhanced_hud::Mechs {
        own: None,
        target: None,
        lance: Vec::new(),
        ground: None,
        own_weapons: Vec::new(),
    };
    let cockpit_mode = crate::enhanced_hud::Cockpit {
        placement: Places::ACTIVE,
        ..crate::enhanced_hud::Cockpit::default()
    };
    let weapons_leans = |flat: Option<bool>| {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new(CANVAS, &mut atlas);
        let groups = match flat {
            Some(flat) => crate::enhanced_hud::draw_vr_grouped(
                &mut canvas,
                &hud,
                1810,
                &mechs,
                cockpit_mode,
                flat,
            ),
            None => {
                crate::enhanced_hud::draw_placed(&mut canvas, &hud, 1810, &mechs, cockpit_mode);
                return canvas
                    .panels
                    .iter()
                    .any(|p| p.forward[6].abs() > 1e-6 || p.forward[7].abs() > 1e-6);
            }
        };
        let g = groups
            .iter()
            .find(|g| g.element == Element::Weapons)
            .expect("the weapons drawn");
        canvas.instances[g.start..g.end].iter().any(|i| {
            let f = canvas.panels[i.panel as usize].forward;
            f[6].abs() > 1e-6 || f[7].abs() > 1e-6
        })
    };
    assert!(weapons_leans(Some(false)));
    assert!(!weapons_leans(Some(true)));
    assert!(weapons_leans(None), "the desktop's panels lean again");
}

/// **Reprojected element by element, nothing is lost or doubled**: at rest
/// every instance of the populated HUD is drawn once in each eye, the
/// single-plane groups' instances where the single plane puts them.
#[test]
fn reprojection_keeps_every_instance_on_its_own_plane() {
    let hud = populated();
    let mechs = crate::enhanced_hud::Mechs {
        own: None,
        target: None,
        lance: Vec::new(),
        ground: None,
        own_weapons: Vec::new(),
    };
    let cockpit_mode = crate::enhanced_hud::Cockpit {
        placement: Places::ACTIVE,
        ..crate::enhanced_hud::Cockpit::default()
    };
    let eyes = eyes(0.0, 0.0, 0.0);
    let frames = frames(&eyes);
    let p = placement();
    let laid = planes(
        Layout::Helmet,
        &frames,
        Places::ACTIVE,
        p.distance(),
        p.size(),
        p.compass_pitch(),
    )
    .unwrap();
    let mut atlas = GlyphAtlas::new();
    let mut canvas = Canvas::new(CANVAS, &mut atlas);
    let groups =
        crate::enhanced_hud::draw_vr_grouped(&mut canvas, &hud, 1810, &mechs, cockpit_mode, true);
    let before = canvas.instances.len();
    let which = plane_of_each(before, &groups, false);
    for eye in &eyes {
        let mut each = Canvas::new(CANVAS, &mut *canvas.atlas);
        each.instances.clone_from(&canvas.instances);
        each.panels.clone_from(&canvas.panels);
        reproject(&mut each, &groups, &laid, eye, 1.0);
        assert_eq!(
            each.instances.len(),
            before,
            "every instance in view at rest"
        );
        // The weapons table's instances right of the eye's middle, the
        // lance list's left, the compass's above.
        for (i, k) in each.instances.iter().zip(&which) {
            let middle = [(i.quad[0] + i.quad[2]) * 0.5, (i.quad[1] + i.quad[3]) * 0.5];
            let half = SIDE as f32 * 0.5;
            match k {
                1 => assert!(middle[1] < half, "compass {i:?}"),
                2 => assert!(middle[0] > half, "weapons {i:?}"),
                3 => assert!(middle[0] < half, "lance {i:?}"),
                _ => {}
            }
            let panel = each.panels[i.panel as usize];
            assert!(panel.inverse.iter().all(|v| v.is_finite()));
        }
        drop(each);
    }
}

/// **The pilot's layout is the owner's placement** (B7, his Q6 and Q7 of
/// 2026-10-14 evening): the compass fixed in the cockpit 20 degrees over
/// the reticle's rest (the cockpit's forward), staying as the head turns,
/// pitches and rolls, facing the eye; every other panel pinned at the
/// placement's direction from the horizon, leaned as the placement gives
/// it, its rows level with the horizon looking ahead, turned 30 and pitched
/// 15 down, or rolled; the controls: B6's rule reads the weapons table's
/// lean from Quiet's fitted plane at the placement's spot, and off leaves
/// every panel facing the eye.
#[test]
fn the_pilot_layout_is_the_owners_placement() {
    use crate::vr_hud_place::lean::Rule;
    use crate::vr_hud_place::placement::APPROVED;
    crate::vr_hud_place::placement::force(Some(APPROVED));
    let ahead = eyes(0.0, 0.0, 0.0);
    let compass = note_of(Layout::Pilot, &ahead, Element::Compass);
    assert!(
        compass.yaw.abs() < 0.05 && (compass.pitch - 20.0).abs() < 0.05 && compass.lean < 0.05,
        "{compass:?}"
    );
    assert_eq!(placement().compass_pitch(), 20.0);
    // Turned 45 left, the compass stays over the cockpit's forward: 45 to
    // the right of the gaze; pitched 30 down, 20 over the forward is 50 over
    // the gaze; rolled, it stays level.
    let turned = note_of(Layout::Pilot, &eyes(45.0, 0.0, 0.0), Element::Compass);
    assert!(turned.yaw > 40.0, "{turned:?}");
    let down = note_of(Layout::Pilot, &eyes(0.0, -30.0, 0.0), Element::Compass);
    assert!((down.pitch - 50.0).abs() < 0.5, "{down:?}");
    let rolled = note_of(Layout::Pilot, &eyes(0.0, 0.0, 20.0), Element::Compass);
    assert!(rolled.tilt.abs() < 0.01, "{rolled:?}");
    // Every panel at its pin, leaned as given, rows level.
    let frames_at = |eyes: &[View]| frames(eyes);
    let p = placement();
    let laid = |eyes: &[View], places: Places| {
        planes(
            Layout::Pilot,
            &frames_at(eyes),
            places,
            p.distance(),
            p.size(),
            p.compass_pitch(),
        )
        .expect("placed")
    };
    let note = |eyes: &[View], planes: &Planes, element: Element| {
        let frames = frames_at(eyes);
        let (plane, pin) = match CARDS.iter().position(|e| *e == element) {
            Some(k) => {
                let cards = planes.cards.as_ref().expect("the cards placed");
                (
                    &cards.planes[k],
                    crate::enhanced_hud::vr_pivot(CANVAS, element, Places::QUIET),
                )
            }
            None => {
                let k = PLACED.iter().position(|e| *e == element).unwrap();
                (&planes.placed[k], planes.pins[k])
            }
        };
        element_note(frames.head, frames.cockpit.up, plane, pin)
    };
    let panels = [
        Element::Weapons,
        Element::Lance,
        Element::Target,
        Element::Own,
        Element::Console,
    ];
    for places in [Places::QUIET, Places::ACTIVE] {
        let at_rest = laid(&ahead, places);
        for element in panels {
            let panel = APPROVED.panel(element).unwrap();
            let n = note(&ahead, &at_rest, element);
            let label = format!("{element:?} {places:?}: {n:?}");
            assert!(
                (n.yaw - panel.yaw).abs() < 0.05 && (n.pitch - panel.pitch).abs() < 0.05,
                "{label}"
            );
            assert!(
                (n.lean - panel.lean.unwrap().degrees()).abs() < 0.1,
                "{label}"
            );
            assert!(n.tilt.abs() < 0.1, "rows level: {label}");
            // The horizon lock keeps the rows level as the head turns and
            // pitches, or rolls.
            for pose in [eyes(-30.0, -15.0, 0.0), eyes(0.0, 0.0, 20.0)] {
                let moved = note(&pose, &laid(&pose, places), element);
                assert!(moved.tilt.abs() < 0.1, "{label} moved: {moved:?}");
            }
            println!(
                "b7 placed: {:<8} {:<7} pin {:+6.2} yaw {:+6.2} pitch, {:5.2} degrees from facing, rows {:+5.2} from level",
                format!("{element:?}"),
                if places == Places::QUIET {
                    "quiet"
                } else {
                    "active"
                },
                n.yaw,
                n.pitch,
                n.lean,
                n.tilt
            );
        }
        // One weapons table, Quiet's, in both modes: the same pin.
        assert_eq!(
            at_rest.pins[1],
            crate::enhanced_hud::vr_pivot(CANVAS, Element::Weapons, Places::QUIET)
        );
    }
    // The controls: B6's rule leans the weapons table as Quiet's fitted
    // plane reads at the placement's spot; off, every panel faces the eye.
    crate::vr_hud_place::lean::force(Some(Rule::Placed));
    let b6 = laid(&ahead, Places::ACTIVE);
    crate::vr_hud_place::lean::force(Some(Rule::Off));
    let off = laid(&ahead, Places::ACTIVE);
    crate::vr_hud_place::lean::force(None);
    let expected = Rule::Placed
        .lean(
            Element::Weapons,
            Places::QUIET,
            APPROVED.weapons.yaw,
            APPROVED.weapons.pitch,
        )
        .unwrap();
    let n = note(&ahead, &b6, Element::Weapons);
    assert!(
        (n.lean - expected.degrees()).abs() < 0.1,
        "{n:?} {expected:?}"
    );
    for element in panels {
        assert!(note(&ahead, &off, element).lean < 0.05, "{element:?}");
    }
    // Not under the pilot's layout, no cards and Active's own table.
    let horizon = planes(
        Layout::Horizon,
        &frames_at(&ahead),
        Places::ACTIVE,
        p.distance(),
        p.size(),
        p.compass_pitch(),
    )
    .unwrap();
    assert!(horizon.cards.is_none());
    assert_eq!(
        horizon.pins[1],
        crate::enhanced_hud::vr_pivot(CANVAS, Element::Weapons, Places::ACTIVE)
    );
    crate::vr_hud_place::placement::force(None);
}

/// The populated HUD in the Quiet cockpit with both cards, drawn flat as
/// the owner's placement draws it ([`crate::enhanced_hud::draw_vr_placed`]).
fn quiet_canvas(
    atlas: &mut GlyphAtlas,
    cards: bool,
) -> (
    Vec<crate::instrument::Instance>,
    Vec<crate::instrument::Panel>,
    Vec<VrGroup>,
) {
    let hud = populated();
    let card = |weapons: Vec<(String, bool)>| crate::enhanced_hud::Card {
        silhouette: None,
        posed: None,
        name: "CATAPULT".to_owned(),
        designation: Some("CPLT-C1".to_owned()),
        tons: Some(65),
        range: Some(crate::enhanced_hud::RangeBand::Long),
        weapons,
        faction: None,
        rank: None,
    };
    let mechs = crate::enhanced_hud::Mechs {
        own: Some(card(Vec::new())),
        target: Some(card(
            ["LRM 15", "LRM 15", "M LASER", "M LASER", "JUMP JET"]
                .iter()
                .map(|w| ((*w).to_owned(), false))
                .collect(),
        )),
        lance: Vec::new(),
        ground: None,
        own_weapons: Vec::new(),
    };
    let cockpit_mode = crate::enhanced_hud::Cockpit {
        placement: Places::QUIET,
        ..crate::enhanced_hud::Cockpit::default()
    };
    let mut canvas = Canvas::new(CANVAS, atlas);
    let groups = crate::enhanced_hud::draw_vr_placed(
        &mut canvas,
        &hud,
        1810,
        &mechs,
        cockpit_mode,
        true,
        cards,
    );
    (
        std::mem::take(&mut canvas.instances),
        std::mem::take(&mut canvas.panels),
        groups,
    )
}

/// **The Quiet cockpit's cards on planes of their own, drawn flat** (B7):
/// under the owner's placement the target's card, the own Mech's and the
/// console each stand on their plane (the target's up and to the right,
/// the own Mech's down and to the left, the console under the middle),
/// every instance drawn once in each eye at rest, each flat on its plane
/// (no perspective row of its own); in the other layouts they stay with
/// the centre, drawn as before.
#[test]
fn the_quiet_cards_stand_on_planes_of_their_own() {
    crate::vr_hud_place::placement::force(Some(crate::vr_hud_place::placement::APPROVED));
    let mut atlas = GlyphAtlas::new();
    let (instances, panels, groups) = quiet_canvas(&mut atlas, true);
    for element in CARDS {
        let g: Vec<&VrGroup> = groups.iter().filter(|g| g.element == element).collect();
        assert!(!g.is_empty(), "{element:?} drawn");
        // Flat: every panel its instances use is the frame's own plane,
        // scaled and moved, no perspective.
        for g in g {
            for i in &instances[g.start..g.end] {
                let f = panels[i.panel as usize].forward;
                assert!(
                    f[6].abs() < 1e-6 && f[7].abs() < 1e-6,
                    "{element:?} flat: {f:?}"
                );
            }
        }
    }
    // Drawn as before, the cards and the console lean on their own.
    let (old_instances, old_panels, old_groups) = quiet_canvas(&mut atlas, false);
    for element in [Element::Target, Element::Own, Element::Console] {
        assert!(
            old_groups
                .iter()
                .filter(|g| g.element == element)
                .flat_map(|g| &old_instances[g.start..g.end])
                .any(|i| {
                    let f = old_panels[i.panel as usize].forward;
                    f[6].abs() > 1e-6 || f[7].abs() > 1e-6
                }),
            "{element:?} leans unflattened"
        );
    }
    let ahead = eyes(0.0, 0.0, 0.0);
    let p = placement();
    let laid = planes(
        Layout::Pilot,
        &frames(&ahead),
        Places::QUIET,
        p.distance(),
        p.size(),
        p.compass_pitch(),
    )
    .unwrap();
    let which = plane_of_each(instances.len(), &groups, true);
    assert!(which.contains(&4) && which.contains(&5) && which.contains(&6));
    for eye in &ahead {
        let mut each = Canvas::new(CANVAS, &mut atlas);
        each.instances.clone_from(&instances);
        each.panels.clone_from(&panels);
        reproject(&mut each, &groups, &laid, eye, 0.0);
        // The centre faded out (a dash glance) takes its instances with it;
        // the cards stay.
        let kept: usize = which.iter().filter(|k| **k != 0).count();
        assert_eq!(each.instances.len(), kept, "every placed instance in view");
        let half = SIDE as f32 * 0.5;
        for (i, k) in each.instances.iter().zip(which.iter().filter(|k| **k != 0)) {
            let middle = [(i.quad[0] + i.quad[2]) * 0.5, (i.quad[1] + i.quad[3]) * 0.5];
            match k {
                4 => assert!(middle[0] > half && middle[1] < half, "target {i:?}"),
                5 => assert!(middle[0] < half && middle[1] > half, "own {i:?}"),
                6 => assert!(middle[1] > half, "console {i:?}"),
                _ => {}
            }
        }
        drop(each);
    }
    crate::vr_hud_place::placement::force(None);
}

/// **One weapons table in a headset, Quiet's, in both modes** (B7, the
/// owner: "perhaps we should just have the one weapon table"): under the
/// pilot's layout the Active mode draws the bottom right's table, pinned by
/// its foot's left and growing upward, exactly as Quiet's; the single plane
/// keeps Active's top right table.
#[test]
fn one_weapons_table_in_both_modes() {
    use crate::vr_hud_place::{Anchor, Resolved};
    crate::vr_hud_place::placement::force(Some(crate::vr_hud_place::placement::APPROVED));
    // The default (fixed in the cockpit since B9) and the pilot's.
    assert_eq!(Resolved::default().layout(), Layout::Cockpit);
    for layout in [Layout::Cockpit, Layout::Pilot] {
        let pilot = Resolved {
            placement: crate::vr_hud_place::Placement {
                layout,
                ..crate::vr_hud_place::Placement::default()
            },
            ..Resolved::default()
        };
        assert_eq!(pilot.layout(), layout);
        assert_eq!(
            drawn_places(&pilot, Places::ACTIVE).weapons,
            Places::QUIET.weapons
        );
        assert_eq!(drawn_places(&pilot, Places::QUIET), Places::QUIET);
    }
    let single = Resolved {
        anchor: Anchor::Cockpit,
        ..Resolved::default()
    };
    assert_eq!(drawn_places(&single, Places::ACTIVE), Places::ACTIVE);
    let draw = |places: Places| {
        let mut atlas = GlyphAtlas::new();
        let mut canvas = Canvas::new(CANVAS, &mut atlas);
        let mechs = crate::enhanced_hud::Mechs {
            own: None,
            target: None,
            lance: Vec::new(),
            ground: None,
            own_weapons: Vec::new(),
        };
        let groups = crate::enhanced_hud::draw_vr_placed(
            &mut canvas,
            &populated(),
            1810,
            &mechs,
            crate::enhanced_hud::Cockpit {
                placement: places,
                ..crate::enhanced_hud::Cockpit::default()
            },
            true,
            true,
        );
        let g = groups
            .iter()
            .find(|g| g.element == Element::Weapons)
            .expect("the weapons drawn");
        canvas.instances[g.start..g.end].to_vec()
    };
    let quiet = draw(Places::QUIET);
    let active = draw(drawn_places(&Resolved::default(), Places::ACTIVE));
    // The same table where it is drawn (its panels' and glyphs' slots
    // differ: Quiet draws the console before it).
    let shape = |instances: &[crate::instrument::Instance]| {
        instances
            .iter()
            .map(|i| (i.quad, i.kind, i.colour))
            .collect::<Vec<_>>()
    };
    assert_eq!(shape(&quiet), shape(&active));
    let unplaced = draw(Places::ACTIVE);
    assert_ne!(
        shape(&unplaced),
        shape(&quiet),
        "Active's own top right table"
    );
    let pin = crate::enhanced_hud::vr_pivot(CANVAS, Element::Weapons, Places::QUIET);
    assert!(
        quiet.iter().all(|i| i.quad[3] <= pin[1] + 4.0),
        "it grows upward from its foot (its ground's edge 3 under the pin)"
    );
    crate::vr_hud_place::placement::force(None);
}

/// Yaw right and pitch up of the canvas point `at` on `plane`, from the
/// head, degrees.
fn seen_at(head: Frame, plane: &Plane, at: [f32; 2]) -> [f32; 2] {
    let [right, up, ahead] = axes(head);
    let d = pin_point(plane, at).minus(head.offset).normalised();
    [
        d.dot(right).atan2(d.dot(ahead)).to_degrees(),
        d.dot(up).clamp(-1.0, 1.0).asin().to_degrees(),
    ]
}

/// **A panel's rectangle about its pin**, canvas pixels `[left, top, right,
/// foot]`, `size` across and up, as the owner's placement pins it.
fn about_pin(element: Element, pin: [f32; 2], size: [f32; 2]) -> [f32; 4] {
    let [w, h] = size;
    match element {
        // Its foot's left (the weapons table), its bottom left (the own
        // Mech's card).
        Element::Weapons | Element::Own => [pin[0], pin[1] - h, pin[0] + w, pin[1]],
        Element::Lance => [pin[0], pin[1], pin[0] + w, pin[1] + h],
        Element::Target => [pin[0] - w, pin[1], pin[0], pin[1] + h],
        Element::Console => [pin[0] - w * 0.5, pin[1] - h, pin[0] + w * 0.5, pin[1]],
        _ => [
            pin[0] - w * 0.5,
            pin[1] - h * 0.5,
            pin[0] + w * 0.5,
            pin[1] + h * 0.5,
        ],
    }
}

/// **A placement's edge rule**, degrees: the top row's inner edges and
/// inner tops, the bottom row's inner edges and inner feet (the console's
/// foot is -22.8 in both).
#[derive(Debug, Clone, Copy)]
struct EdgeRule {
    top_inner: f32,
    top: f32,
    bottom_inner: f32,
    foot: f32,
}

/// The 2026-10-14 placement's (B7): every inner edge at the compass
/// strip's ends, 21.
const FINAL_RULE: EdgeRule = EdgeRule {
    top_inner: 21.0,
    top: 15.0,
    bottom_inner: 21.0,
    foot: -20.0,
};

/// The closer placement's (B8): the top row's inner edges at 13, the
/// bottom row's at 14.5 (clear of the console's ends), its feet at -18.
const CLOSER_RULE: EdgeRule = EdgeRule {
    top_inner: 13.0,
    top: 15.0,
    bottom_inner: 14.5,
    foot: -18.0,
};

/// **What the owner's rule measures on a panel**, degrees: its inner edge
/// (yaw) and its row's inner corner (pitch: the top row's top, the bottom
/// row's foot, the console's foot), with the rule's values; the compass its
/// two ends, each as its angle from the strip's middle along the strip
/// (the strip stands 20 degrees up, so the ends' yaw is wider: the tool's
/// 940 pixels are 20.9 degrees either side, 22.1 of yaw).
fn ruled(
    element: Element,
    head: Frame,
    plane: &Plane,
    r: [f32; 4],
    rule: EdgeRule,
) -> ([f32; 2], [f32; 2]) {
    let [l, t, rt, f] = r;
    let EdgeRule {
        top_inner,
        top,
        bottom_inner,
        foot,
    } = rule;
    match element {
        Element::Weapons => (seen_at(head, plane, [l, f]), [bottom_inner, foot]),
        Element::Own => (seen_at(head, plane, [rt, f]), [-bottom_inner, foot]),
        Element::Target => (seen_at(head, plane, [l, t]), [top_inner, top]),
        Element::Lance => (seen_at(head, plane, [rt, t]), [-top_inner, top]),
        Element::Console => (seen_at(head, plane, [(l + rt) * 0.5, f]), [0.0, -22.8]),
        _ => {
            let middle = (t + f) * 0.5;
            let from = |x: f32| {
                let d = |at: [f32; 2]| pin_point(plane, at).minus(head.offset).normalised();
                let (a, b) = (d([x, middle]), d([(l + rt) * 0.5, middle]));
                a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
            };
            ([-from(l), from(rt)], [-21.0, 21.0])
        }
    }
}

/// **The real panels against the tool's, by the owner's rule** (B7's item
/// 6): with the placement's pins as given, each panel's inner edge and its
/// row's inner top or foot, degrees from the head at rest, for the tool's
/// stand-ins (`tool_sizes_px`, the control: the rule was solved for them,
/// so they must land on it) and for the client's own drawn extents (the
/// populated Quiet HUD with both cards, flat, each group's instances'
/// bounds). Printed as the run's evidence, with the pin that puts each real
/// panel on the rule where it stands more than half a degree off (the pin
/// moved, its lean held), for the coordinator to put to the owner; nothing
/// re-solved is applied.
///
/// B8: both placements, each against its own rule and its own stand-ins:
/// the closer one ([`CLOSER_RULE`], the approved since B8) and the
/// 2026-10-14 one ([`FINAL_RULE`], the control).
#[test]
fn the_owners_placement_measured_against_his_rule() {
    use crate::vr_hud_place::placement::{APPROVED, FINAL, FINAL_TOOL_SIZES_PX, TOOL_SIZES_PX};
    for (name, placement, sizes, rule) in [
        ("closer", APPROVED, TOOL_SIZES_PX, CLOSER_RULE),
        ("final", FINAL, FINAL_TOOL_SIZES_PX, FINAL_RULE),
    ] {
        measured_against(name, placement, sizes, rule);
    }
}

fn measured_against(
    name: &str,
    approved: crate::vr_hud_place::placement::HudPlacement,
    tool_sizes: [(Element, [f32; 2]); 6],
    edge: EdgeRule,
) {
    use crate::vr_hud_place::placement::HudPlacement;
    let ahead = eyes(0.0, 0.0, 0.0);
    let head = frames(&ahead).head;
    let p = placement();
    let laid_with = |placement: HudPlacement| {
        crate::vr_hud_place::placement::force(Some(placement));
        crate::vr_hud_place::lean::force(Some(crate::vr_hud_place::lean::Rule::Owner));
        let laid = planes(
            Layout::Pilot,
            &frames(&ahead),
            Places::QUIET,
            p.distance(),
            p.size(),
            placement.compass.pitch,
        )
        .unwrap();
        crate::vr_hud_place::lean::force(None);
        crate::vr_hud_place::placement::force(None);
        laid
    };
    let plane_pin = |laid: &Planes, element: Element| -> (Plane, [f32; 2]) {
        let copy = |p: &Plane| Plane {
            origin: p.origin,
            right: p.right,
            down: p.down,
        };
        match CARDS.iter().position(|e| *e == element) {
            Some(k) => {
                let c = laid.cards.as_ref().unwrap();
                (
                    copy(&c.planes[k]),
                    crate::enhanced_hud::vr_pivot(CANVAS, element, Places::QUIET),
                )
            }
            None => {
                let k = PLACED.iter().position(|e| *e == element).unwrap();
                (copy(&laid.placed[k]), laid.pins[k])
            }
        }
    };
    let laid = laid_with(approved);
    // The real extents, each group's instances' bounds on the flat canvas.
    let mut atlas = GlyphAtlas::new();
    let (instances, _, groups) = quiet_canvas(&mut atlas, true);
    let real = |element: Element| {
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for g in groups.iter().filter(|g| g.element == element) {
            for i in &instances[g.start..g.end] {
                r = [
                    r[0].min(i.quad[0]),
                    r[1].min(i.quad[1]),
                    r[2].max(i.quad[2]),
                    r[3].max(i.quad[3]),
                ];
            }
        }
        r
    };
    for (element, tool) in tool_sizes {
        let (plane, pin) = plane_pin(&laid, element);
        let stand_in = about_pin(element, pin, tool);
        let r = real(element);
        let (tool_at, rule) = ruled(element, head, &plane, stand_in, edge);
        let (real_at, _) = ruled(element, head, &plane, r, edge);
        let residual = [real_at[0] - rule[0], real_at[1] - rule[1]];
        println!(
            "b7 rule: {name:<6} {:<8} rule {:+6.2} {:+6.2}; the tool's {:>3.0}x{:<3.0} {:+6.2} {:+6.2}; the real {:>3.0}x{:<3.0} (canvas {:.0},{:.0} to {:.0},{:.0}; pin {:.0},{:.0}) {:+6.2} {:+6.2}; residual {:+5.2} {:+5.2}",
            format!("{element:?}"),
            rule[0],
            rule[1],
            tool[0],
            tool[1],
            tool_at[0],
            tool_at[1],
            r[2] - r[0],
            r[3] - r[1],
            r[0],
            r[1],
            r[2],
            r[3],
            pin[0],
            pin[1],
            real_at[0],
            real_at[1],
            residual[0],
            residual[1]
        );
        // The control: the tool's stand-ins land on the rule.
        assert!(
            (tool_at[0] - rule[0]).abs() < 0.3 && (tool_at[1] - rule[1]).abs() < 0.3,
            "{element:?}: the tool's stand-in at {tool_at:?} against {rule:?}"
        );
        // **The re-solved pin** where the real panel stands more than half
        // a degree off: the pin moved by the residual until it lands, the
        // lean held. The compass's ends are its width's, which no pin moves.
        if element != Element::Compass && residual.iter().any(|r| r.abs() > 0.5) {
            let mut moved = approved;
            for _ in 0..40 {
                let laid = laid_with(moved);
                let (plane, _) = plane_pin(&laid, element);
                let (at, _) = ruled(element, head, &plane, real(element), edge);
                let panel = match element {
                    Element::Weapons => &mut moved.weapons,
                    Element::Lance => &mut moved.lance,
                    Element::Target => &mut moved.target,
                    Element::Own => &mut moved.own,
                    _ => &mut moved.console,
                };
                let miss = [rule[0] - at[0], rule[1] - at[1]];
                if element != Element::Console {
                    panel.yaw += miss[0];
                }
                panel.pitch += miss[1];
                if miss.iter().all(|m| m.abs() < 0.005) {
                    break;
                }
            }
            let panel = moved.panel(element).unwrap();
            println!(
                "b7 rule: {name:<6} {:<8} re-solved pin {:+6.2} yaw {:+6.2} pitch (was {:+6.2} {:+6.2})",
                format!("{element:?}"),
                panel.yaw,
                panel.pitch,
                approved.panel(element).unwrap().yaw,
                approved.panel(element).unwrap().pitch
            );
        }
    }
}

/// **The cockpit layout is the pilot's placement fixed in the cockpit** (B8,
/// the owner's Q20 of stage 3: "an option that locks the hud elements to
/// their positions inside of the cockpit ... We'll keep the center square
/// tracking to the head"): in both cockpit modes, with the head and the
/// cockpit facing ahead every element (the compass, the weapons table, the
/// lance list and the Quiet cockpit's cards) stands where the pilot's
/// layout puts it, as leaned and as level; every one rides the cockpit;
/// turned 30 or 60 either way, or pitched 20 up or down, each stays where
/// it was in the cockpit while the pilot's side panels follow the horizon;
/// the centre is head-locked in both; and the cockpit's move (the bounce
/// and the jolt's shift, B6) carries every fixed element by exactly that
/// move.
#[test]
fn the_cockpit_layout_is_the_placement_fixed_in_the_cockpit() {
    use crate::vr_hud_place::placement::APPROVED;
    crate::vr_hud_place::placement::force(Some(APPROVED));
    // B8's comparison, with B9's lift of the lower panels and B10's of the
    // console taken out (the levers' 0);
    // `the_cockpit_layouts_lower_panels_clear_the_displays` and
    // `the_cockpit_layouts_console_clears_the_centre_display` measure them.
    force_lift(Some(0.0));
    force_console_lift(Some(0.0));
    force_console_tilt(Some(PLACED_CONSOLE_TILT_DEGREES));
    let p = placement();
    let laid = |layout: Layout, eyes: &[View], places: Places, cockpit: Frame| {
        let frames = Frames {
            head: crate::vr_hud_place::head_frame(eyes).expect("eyes"),
            cockpit,
        };
        let planes = planes(
            layout,
            &frames,
            places,
            p.distance(),
            p.size(),
            p.compass_pitch(),
        )
        .expect("placed");
        (frames, planes)
    };
    let every = [
        Element::Compass,
        Element::Weapons,
        Element::Lance,
        Element::Target,
        Element::Own,
        Element::Console,
    ];
    // An element's plane and its pin, as `planes` pins it.
    let pick =
        |planes: &Planes, element: Element, places: Places| -> (Vec3, Vec3, Vec3, [f32; 2]) {
            let drawn = quiet_weapons(places);
            let plane = planes.of(element);
            let pin = match CARDS.iter().position(|e| *e == element) {
                Some(_) => crate::enhanced_hud::vr_pivot(CANVAS, element, drawn),
                None => planes.pins[PLACED.iter().position(|e| *e == element).unwrap()],
            };
            (plane.origin, plane.right, plane.down, pin)
        };
    let point = |planes: &Planes, element: Element, places: Places| {
        let (origin, right, down, pin) = pick(planes, element, places);
        pin_point(
            &Plane {
                origin,
                right,
                down,
            },
            pin,
        )
    };
    let close = |a: Vec3, b: Vec3| a.minus(b).length() <= 1e-3 * a.length().max(1.0);
    for places in [Places::QUIET, Places::ACTIVE] {
        let ahead = eyes(0.0, 0.0, 0.0);
        let (frames, pilot) = laid(Layout::Pilot, &ahead, places, cockpit());
        let (_, fixed) = laid(Layout::Cockpit, &ahead, places, cockpit());
        for element in every {
            let (o, r, d, pin) = pick(&fixed, element, places);
            let ours = element_note(
                frames.head,
                frames.cockpit.up,
                &Plane {
                    origin: o,
                    right: r,
                    down: d,
                },
                pin,
            );
            let (o, r, d, pin) = pick(&pilot, element, places);
            let theirs = element_note(
                frames.head,
                frames.cockpit.up,
                &Plane {
                    origin: o,
                    right: r,
                    down: d,
                },
                pin,
            );
            let label = format!("{element:?} {places:?}: {ours:?} against {theirs:?}");
            assert!(
                (ours.yaw - theirs.yaw).abs() < 0.01
                    && (ours.pitch - theirs.pitch).abs() < 0.01
                    && (ours.lean - theirs.lean).abs() < 0.01
                    && (ours.tilt - theirs.tilt).abs() < 0.01,
                "{label}"
            );
            println!(
                "b8 fixed: {:<8} {:<7} at rest {:+6.2} yaw {:+6.2} pitch, {:5.2} degrees from facing, rows {:+5.2} from level (the pilot's {:+6.2} {:+6.2})",
                format!("{element:?}"),
                if places == Places::QUIET {
                    "quiet"
                } else {
                    "active"
                },
                ours.yaw,
                ours.pitch,
                ours.lean,
                ours.tilt,
                theirs.yaw,
                theirs.pitch
            );
        }
        assert!(
            fixed.riding.iter().all(|r| *r),
            "every placed element rides"
        );
        assert!(fixed.cards.as_ref().unwrap().riding.iter().all(|r| *r));
        assert_eq!(
            pilot.riding,
            [true, false, false],
            "the pilot's compass alone"
        );
        assert!(
            close(fixed.centre.origin, pilot.centre.origin)
                && close(fixed.centre.right, pilot.centre.right)
        );
        for (yaw, pitch) in [
            (30.0, 0.0),
            (-30.0, 0.0),
            (60.0, 0.0),
            (-60.0, 0.0),
            (0.0, 20.0),
            (0.0, -20.0),
            (-30.0, -20.0),
        ] {
            let head = eyes(yaw, pitch, 0.0);
            let (_, moved) = laid(Layout::Cockpit, &head, places, cockpit());
            let (_, followed) = laid(Layout::Pilot, &head, places, cockpit());
            for element in every {
                assert!(
                    close(
                        point(&moved, element, places),
                        point(&fixed, element, places)
                    ),
                    "{element:?} {places:?} stays in the cockpit at {yaw} {pitch}"
                );
            }
            if yaw != 0.0 {
                assert!(
                    !close(
                        point(&followed, Element::Weapons, places),
                        point(&pilot, Element::Weapons, places)
                    ),
                    "the pilot's weapons table follows the horizon at {yaw}"
                );
            }
            // The centre follows the head in both.
            assert!(close(moved.centre.origin, followed.centre.origin));
            assert!(!close(moved.centre.origin, fixed.centre.origin));
        }
        // The cockpit's move this frame carries every fixed element by it.
        let ride = Vec3::new(3.0, -2.0, 1.5);
        let rode = Frame {
            offset: ride,
            ..cockpit()
        };
        let (_, after) = laid(Layout::Cockpit, &ahead, places, rode);
        for element in every {
            let moved = point(&after, element, places).minus(point(&fixed, element, places));
            assert!(close(moved, ride), "{element:?} rides by {moved:?}");
        }
    }
    force_lift(None);
    force_console_lift(None);
    force_console_tilt(None);
    crate::vr_hud_place::placement::force(None);
}

/// The dash's three displays in a cockpit package: each one's channel and
/// its rectangle of the decals.
const DASH_DISPLAYS: [(&str, &str); 3] = [
    ("dash_left/display_medium", "SCREEN_dash_left"),
    ("dash_centre/display_large", "SCREEN_dash_centre"),
    ("dash_right/display_medium", "SCREEN_dash_right"),
];

/// **A display's housing**: the package's opaque triangles whose every
/// corner lies within its page's slab (across `-0.2..1.2` of its width,
/// `-0.3..1.05` of its height down from its top, within 6 cm of its plane),
/// the screen and its bezel; and whether only the bezel and screen surfaces
/// are taken.
fn housing(
    interior: &crate::remake_cockpit::Interior,
    display: &crate::vr_hud::map_mfd::Display,
    bezel_only: bool,
) -> Vec<[[f32; 3]; 3]> {
    let sub = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|c| a[c] - b[c]) };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (a, d) = (display.across, display.down);
    let n = [
        a[1] * d[2] - a[2] * d[1],
        a[2] * d[0] - a[0] * d[2],
        a[0] * d[1] - a[1] * d[0],
    ];
    let len = dot(n, n).sqrt();
    let n = n.map(|c| c / len);
    let inside = |p: [f32; 3]| {
        let r = sub(p, display.top_left);
        let u = dot(r, a) / dot(a, a);
        let v = dot(r, d) / dot(d, d);
        (-0.2..=1.2).contains(&u) && (-0.3..=1.05).contains(&v) && dot(r, n).abs() <= 6.0
    };
    interior.indices[..interior.glass_from as usize]
        .chunks_exact(3)
        .filter(|t| {
            let surface = interior.vertices[t[0] as usize].word & 0xff;
            !bezel_only || surface == 0 || surface == 16
        })
        .map(|t| [t[0], t[1], t[2]].map(|i| interior.vertices[i as usize].position))
        .filter(|t| t.iter().all(|p| inside(*p)))
        .collect()
}

/// **The displays' top at `yaw`** (degrees, positive right) seen from the
/// eye: the highest pitch at which a line of sight at that yaw meets one of
/// `triangles`; `None` where none stands at that yaw.
fn top_at(triangles: &[[[f32; 3]; 3]], yaw: f32) -> Option<f32> {
    let (s, c) = yaw.to_radians().sin_cos();
    let ahead = [-s, 0.0, c];
    let normal = [-c, 0.0, -s];
    triangles
        .iter()
        .filter_map(|t| crate::vr_hud_place::glance::cut(t, ahead, normal))
        .map(|(_, high)| high)
        .max_by(f32::total_cmp)
}

/// **The lower panels clear the dash's displays** (B9, the owner's Q5 of
/// stage 4: "raise the positions of the two lower hud elements (weapon
/// list and own mech damage status) up a bit to ensure that they're clear
/// of the MFDs when running in 'fixed in the cockpit' mode"), measured as
/// the client draws them: the Catapult's package (the one cockpit with
/// displays; the archive's shells have none) about its eye in the model's
/// axes, the cockpit-fixed layout's planes in the same axes at the default
/// distance and width, each panel's real extent (the populated Quiet HUD,
/// both cards), and along each panel's lower edge the pitch it stands at
/// against the top of the displays' housings (screen and bezel) at that
/// yaw, from the reference eye.
///
/// **The control**: with no lift (B8's placement, the pilot's) the weapons
/// table's foot stands over the right display and the own Mech's card's
/// over the left. With [`DEFAULT_LIFT_DEGREES`] both clear by
/// [`LIFT_MARGIN_DEGREES`], and no lift under it is needed to: it was the
/// least half degree that does until the owner's Blender pass of 2026-11-30
/// lowered the Catapult's displays (the least is now 7.5; the HUD keeps its
/// height, his word). Printed: each display's screen top and housing top
/// ahead of it, and
/// each panel's least clearance at each lift.
#[test]
fn the_cockpit_layouts_lower_panels_clear_the_displays() {
    let dir = crate::remake::root().join("catapult");
    let interior = crate::remake_cockpit::load(&dir)
        .expect("it validates")
        .expect("it has one");
    let mut mfd = Vec::new();
    for (channel, screen) in DASH_DISPLAYS {
        let display = crate::vr_hud::map_mfd::Display::of_channel(&interior, channel, screen)
            .unwrap_or_else(|| panic!("{channel}"));
        let m = display.middle();
        let yaw = (-m[0]).atan2(m[2]).to_degrees();
        let pitch_of = |p: [f32; 3]| p[1].atan2(p[0].hypot(p[2])).to_degrees();
        let corners = [
            display.top_left,
            std::array::from_fn(|c| display.top_left[c] + display.across[c]),
        ];
        let screen_top = corners.map(pitch_of);
        let any = housing(&interior, &display, false);
        let bezel = housing(&interior, &display, true);
        println!(
            "b9 display: {channel:<26} middle {yaw:+6.2} yaw; the screen's top corners {:+6.2} {:+6.2}; the housing's top ahead of it {:+6.2} (bezel and screen, {} triangles) {:+6.2} (any surface, {} triangles)",
            screen_top[0],
            screen_top[1],
            top_at(&bezel, yaw).unwrap_or(f32::NAN),
            bezel.len(),
            top_at(&any, yaw).unwrap_or(f32::NAN),
            any.len()
        );
        mfd.extend(bezel);
    }
    // The planes in the model's axes about the eye: the cockpit (and the
    // head, at rest) facing +Z, up +Y, so yaw right is toward -X.
    let rest = Frame {
        forward: Vec3::new(0.0, 0.0, 1.0),
        up: Vec3::new(0.0, 1.0, 0.0),
        offset: Vec3::new(0.0, 0.0, 0.0),
    };
    let frames = Frames {
        head: rest,
        cockpit: rest,
    };
    let p = placement();
    let mut atlas = GlyphAtlas::new();
    let (instances, _, groups) = quiet_canvas(&mut atlas, true);
    let real = |element: Element| {
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for g in groups.iter().filter(|g| g.element == element) {
            for i in &instances[g.start..g.end] {
                r = [
                    r[0].min(i.quad[0]),
                    r[1].min(i.quad[1]),
                    r[2].max(i.quad[2]),
                    r[3].max(i.quad[3]),
                ];
            }
        }
        r
    };
    // The least clearance along each lower panel's foot, degrees, under a
    // lift; and whether it crosses a display at all.
    let clearance = |lift: f32| -> [(f32, f32, bool); 2] {
        force_lift(Some(lift));
        let laid = planes(
            Layout::Cockpit,
            &frames,
            Places::QUIET,
            p.distance(),
            p.size(),
            p.compass_pitch(),
        )
        .expect("placed");
        force_lift(None);
        let weapons = &laid.placed[PLACED.iter().position(|e| *e == Element::Weapons).unwrap()];
        let own = &laid.cards.as_ref().expect("cards").planes
            [CARDS.iter().position(|e| *e == Element::Own).unwrap()];
        [(Element::Weapons, weapons), (Element::Own, own)].map(|(element, plane)| {
            let [l, _, r, f] = real(element);
            let mut least = f32::MAX;
            let mut lowest = f32::MAX;
            let mut crosses = false;
            for k in 0..=48 {
                #[allow(clippy::cast_precision_loss)]
                let x = l + (r - l) * k as f32 / 48.0;
                let [yaw, pitch] = seen_at(rest, plane, [x, f]);
                lowest = lowest.min(pitch);
                if let Some(top) = top_at(&mfd, yaw) {
                    crosses = true;
                    least = least.min(pitch - top);
                }
            }
            (least, lowest, crosses)
        })
    };
    let before = clearance(0.0);
    let after = clearance(DEFAULT_LIFT_DEGREES);
    for (name, lift, c) in [
        ("no lift", 0.0, before),
        ("default", DEFAULT_LIFT_DEGREES, after),
    ] {
        println!(
            "b9 lift: {name:<7} {lift:4.1}: the weapons table's foot {:+6.2} over the displays (its lowest {:+6.2}), the own Mech's card's {:+6.2} (its lowest {:+6.2})",
            c[0].0, c[0].1, c[1].0, c[1].1
        );
    }
    #[allow(clippy::cast_precision_loss)]
    let least = (0..=40)
        .map(|k| k as f32 * 0.5)
        .find(|lift| clearance(*lift).iter().all(|c| c.0 >= LIFT_MARGIN_DEGREES))
        .expect("some lift clears");
    println!("b9 lift: the least half degree that clears both by {LIFT_MARGIN_DEGREES}: {least}");
    assert!(
        before[0].2 && before[1].2,
        "each foot crosses a display: {before:?}"
    );
    assert!(
        before[0].0 < 0.0 && before[1].0 < 0.0,
        "the control: unlifted, both feet stand over a display: {before:?}"
    );
    assert!(
        after[0].0 >= LIFT_MARGIN_DEGREES && after[1].0 >= LIFT_MARGIN_DEGREES,
        "lifted, both clear by the margin: {after:?}"
    );
    assert!(
        least <= DEFAULT_LIFT_DEGREES + 0.01,
        "the default clears with no less lift than the least that does: {least}"
    );
}

/// **The lift moves only the two lower panels, and only fixed in the
/// cockpit**: every other element of the cockpit-fixed layout, and every
/// element of the pilot's, stands where it stood; the lever reads and holds.
#[test]
fn the_lift_moves_the_two_lower_panels_fixed_in_the_cockpit_only() {
    use crate::vr_hud_place::placement::APPROVED;
    let lifted_ = lifted(APPROVED, 4.0);
    assert!((lifted_.weapons.pitch - APPROVED.weapons.pitch - 4.0).abs() < 1e-6);
    assert!((lifted_.own.pitch - APPROVED.own.pitch - 4.0).abs() < 1e-6);
    assert_eq!(lifted_.weapons.yaw, APPROVED.weapons.yaw);
    for (a, b) in [
        (lifted_.compass, APPROVED.compass),
        (lifted_.lance, APPROVED.lance),
        (lifted_.target, APPROVED.target),
        (lifted_.console, APPROVED.console),
    ] {
        assert_eq!(a, b);
    }
    force_lift(Some(4.0));
    let pilot = Layout::Pilot.placement().unwrap();
    let cockpit = Layout::Cockpit.placement().unwrap();
    force_lift(None);
    assert_eq!(pilot.weapons.pitch, APPROVED.weapons.pitch);
    assert!((cockpit.weapons.pitch - APPROVED.weapons.pitch - 4.0).abs() < 1e-6);
    assert!((cockpit.own.pitch - APPROVED.own.pitch - 4.0).abs() < 1e-6);
    assert_eq!(lift_of(None), Ok(DEFAULT_LIFT_DEGREES));
    assert_eq!(lift_of(Some(" 2.5 ")), Ok(2.5));
    assert_eq!(lift_of(Some("0")), Ok(0.0));
    assert_eq!(lift_of(Some("99")), Ok(LIFT_BOUNDS.1));
    assert!(lift_of(Some("high")).is_err());
}

/// **The console clears the centre display** (B10, the owner's Q6 of stage
/// 5: "Yes, I think they can probably come up a bit too, just enough to
/// clear the top of the centre MFD should be good enough"), measured as
/// B9 measured the lower panels: the Catapult's package about its eye, the
/// cockpit-fixed layout's planes in the same axes at the default distance
/// and width, the console's real extent (the populated Quiet HUD: its
/// speed bar, radar and heat bar), and along its lower edge the pitch it
/// stands at against the top of the centre display's housing (screen and
/// bezel) at that yaw, from the reference eye.
///
/// **The control**: with no console lift (B9's places, the pilot's) the
/// console's foot stands over the centre display. With
/// [`CLEARING_CONSOLE_LIFT_DEGREES`] it clears by [`LIFT_MARGIN_DEGREES`],
/// and no lift under it is needed to (the least half degree that does was
/// 11.5 until the owner's Blender pass of 2026-11-30 lowered the Catapult's
/// displays; it is now 11, and the reference is kept). Printed: the centre
/// display's
/// housing top, the console's least clearance, its lowest and highest
/// points at each lift, and what stands nearest it (the two lifted lower
/// panels, the head-locked centre square at rest).
///
/// **B11, the owner's Q5 of stage 6** ("lower it a bit (-ConsoleLift 9)
/// and pitch it forward a little more"): at [`DEFAULT_CONSOLE_LIFT_DEGREES`]
/// with the placement's tilt (the tilt's control), then with the tilt
/// stepped and at [`B11_CONSOLE_TILT_DEGREES`]: the tilt turns the
/// console about its foot (the foot's clearance unchanged), its top stands
/// lower than at the lift alone and well under B10's, and its text's height
/// in the stand-in's 2364 px eye stays within 85% of B10's. Printed: each
/// case's foot, span, top under the reticle and text height.
///
/// **B12, the owner's Q10 of stage 7** (-ConsoleTilt 40, flown): at
/// [`DEFAULT_CONSOLE_TILT_DEGREES`] the console still turns about its foot,
/// off the side displays, its top under B11's; its text's height is printed
/// against B11's and B10's (his eyes in the headset judged it, so no floor
/// is asserted).
#[test]
fn the_cockpit_layouts_console_clears_the_centre_display() {
    let dir = crate::remake::root().join("catapult");
    let interior = crate::remake_cockpit::load(&dir)
        .expect("it validates")
        .expect("it has one");
    let (channel, screen) = DASH_DISPLAYS[1];
    let display = crate::vr_hud::map_mfd::Display::of_channel(&interior, channel, screen)
        .unwrap_or_else(|| panic!("{channel}"));
    let centre = housing(&interior, &display, true);
    // Every display's housing: the console must not reach a side one.
    let mut every = Vec::new();
    for (channel, screen) in DASH_DISPLAYS {
        let d = crate::vr_hud::map_mfd::Display::of_channel(&interior, channel, screen)
            .unwrap_or_else(|| panic!("{channel}"));
        every.push(housing(&interior, &d, true));
    }
    println!(
        "b10 display: the centre display's housing top ahead {:+6.2} ({} triangles)",
        top_at(&centre, 0.0).unwrap_or(f32::NAN),
        centre.len()
    );
    let rest = Frame {
        forward: Vec3::new(0.0, 0.0, 1.0),
        up: Vec3::new(0.0, 1.0, 0.0),
        offset: Vec3::new(0.0, 0.0, 0.0),
    };
    let frames = Frames {
        head: rest,
        cockpit: rest,
    };
    let p = placement();
    let mut atlas = GlyphAtlas::new();
    let (instances, _, groups) = quiet_canvas(&mut atlas, true);
    let real = |element: Element| {
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for g in groups.iter().filter(|g| g.element == element) {
            for i in &instances[g.start..g.end] {
                r = [
                    r[0].min(i.quad[0]),
                    r[1].min(i.quad[1]),
                    r[2].max(i.quad[2]),
                    r[3].max(i.quad[3]),
                ];
            }
        }
        r
    };
    struct Seen {
        /// The least clearance over the centre display along the foot.
        least: f32,
        /// Whether the foot crosses the centre display.
        crosses: bool,
        /// Whether the foot crosses a side display.
        side: bool,
        /// The yaw span of the foot.
        yaw: [f32; 2],
        /// The lowest and highest pitch of the console's outline.
        pitch: [f32; 2],
        /// The highest pitch of the weapons table's and the own Mech's
        /// card's outlines' lower edges, and the lowest of the centre
        /// square's.
        neighbours: [f32; 3],
        /// The console's text (B11): its glyphs' height in the stand-in's
        /// eye, 2364 px a side, the least and the median, pixels.
        glyph_px: [f32; 2],
    }
    let glyphs: Vec<[f32; 4]> = groups
        .iter()
        .filter(|g| g.element == Element::Console)
        .flat_map(|g| instances[g.start..g.end].iter())
        .filter(|i| i.kind == crate::instrument::GLYPH)
        .map(|i| i.quad)
        .collect();
    assert!(!glyphs.is_empty(), "the console has text");
    // The stand-in eye's pixel of a direction, down from its middle.
    let eye_px = |[yaw, pitch]: [f32; 2]| {
        #[allow(clippy::cast_precision_loss)]
        let half = (SIDE / 2) as f32 / HALF_FIELD.to_radians().tan();
        -pitch.to_radians().tan() / yaw.to_radians().cos() * half
    };
    let seen = |console_lift: f32, console_tilt: f32| -> Seen {
        force_lift(Some(DEFAULT_LIFT_DEGREES));
        force_console_lift(Some(console_lift));
        force_console_tilt(Some(console_tilt));
        let laid = planes(
            Layout::Cockpit,
            &frames,
            Places::QUIET,
            p.distance(),
            p.size(),
            p.compass_pitch(),
        )
        .expect("placed");
        force_console_tilt(None);
        force_console_lift(None);
        force_lift(None);
        let cards = laid.cards.as_ref().expect("cards");
        let card = |e: Element| &cards.planes[CARDS.iter().position(|c| *c == e).unwrap()];
        let console = card(Element::Console);
        let [l, t, r, f] = real(Element::Console);
        let mut heights: Vec<f32> = glyphs
            .iter()
            .map(|q| {
                let x = (q[0] + q[2]) * 0.5;
                eye_px(seen_at(rest, console, [x, q[3]]))
                    - eye_px(seen_at(rest, console, [x, q[1]]))
            })
            .collect();
        heights.sort_by(f32::total_cmp);
        let mut seen = Seen {
            least: f32::MAX,
            crosses: false,
            side: false,
            yaw: [f32::MAX, f32::MIN],
            pitch: [f32::MAX, f32::MIN],
            neighbours: [f32::MIN, f32::MIN, f32::MAX],
            glyph_px: [heights[0], heights[heights.len() / 2]],
        };
        for k in 0..=48 {
            #[allow(clippy::cast_precision_loss)]
            let s = k as f32 / 48.0;
            let x = l + (r - l) * s;
            let [yaw, pitch] = seen_at(rest, console, [x, f]);
            seen.yaw = [seen.yaw[0].min(yaw), seen.yaw[1].max(yaw)];
            if let Some(top) = top_at(&centre, yaw) {
                seen.crosses = true;
                seen.least = seen.least.min(pitch - top);
            }
            if top_at(&every[0], yaw).is_some() || top_at(&every[2], yaw).is_some() {
                seen.side = true;
            }
            for at in [[x, t], [x, f], [l, t + (f - t) * s], [r, t + (f - t) * s]] {
                let [_, pitch] = seen_at(rest, console, at);
                seen.pitch = [seen.pitch[0].min(pitch), seen.pitch[1].max(pitch)];
            }
        }
        let weapons = &laid.placed[PLACED.iter().position(|e| *e == Element::Weapons).unwrap()];
        for (n, (element, plane)) in [
            (Element::Weapons, weapons),
            (Element::Own, card(Element::Own)),
        ]
        .into_iter()
        .enumerate()
        {
            let [l, _, r, f] = real(element);
            for k in 0..=16 {
                #[allow(clippy::cast_precision_loss)]
                let x = l + (r - l) * k as f32 / 16.0;
                let [_, pitch] = seen_at(rest, plane, [x, f]);
                seen.neighbours[n] = seen.neighbours[n].max(pitch);
            }
        }
        // The centre square's lowest drawn point, head-locked at rest.
        let [cl, _, cr, cf] = real(Element::Centre);
        for k in 0..=16 {
            #[allow(clippy::cast_precision_loss)]
            let x = cl + (cr - cl) * k as f32 / 16.0;
            let [_, pitch] = seen_at(rest, &laid.centre, [x, cf]);
            seen.neighbours[2] = seen.neighbours[2].min(pitch);
        }
        seen
    };
    let say = |tag: &str, name: &str, lift: f32, tilt: f32, s: &Seen| {
        println!(
            "{tag} console: {name:<9} lift {lift:4.1} tilt {tilt:4.1}: its foot {:+6.2} over the centre display (yaw {:+6.2} to {:+6.2}; a side display crossed: {}); the console from {:+6.2} to {:+6.2} pitch ({:5.2} tall, its top {:5.2} under the reticle's rest); its text {:4.1} px tall at least, {:4.1} the median, per 2364 px eye; the lifted weapons table's foot at most {:+6.2}, the own Mech's card's {:+6.2}; the centre square's foot {:+6.2}",
            s.least,
            s.yaw[0],
            s.yaw[1],
            s.side,
            s.pitch[0],
            s.pitch[1],
            s.pitch[1] - s.pitch[0],
            -s.pitch[1],
            s.glyph_px[0],
            s.glyph_px[1],
            s.neighbours[0],
            s.neighbours[1],
            s.neighbours[2]
        );
    };
    // **B10's measure**, at the placement's tilt: no lift (the control) and
    // the lift that clears.
    let before = seen(0.0, PLACED_CONSOLE_TILT_DEGREES);
    let after = seen(CLEARING_CONSOLE_LIFT_DEGREES, PLACED_CONSOLE_TILT_DEGREES);
    say("b10", "no lift", 0.0, PLACED_CONSOLE_TILT_DEGREES, &before);
    say(
        "b10",
        "clearing",
        CLEARING_CONSOLE_LIFT_DEGREES,
        PLACED_CONSOLE_TILT_DEGREES,
        &after,
    );
    #[allow(clippy::cast_precision_loss)]
    let least = (0..=40)
        .map(|k| k as f32 * 0.5)
        .find(|lift| seen(*lift, PLACED_CONSOLE_TILT_DEGREES).least >= LIFT_MARGIN_DEGREES)
        .expect("some lift clears");
    println!(
        "b10 console: the least half degree that clears the centre display by {LIFT_MARGIN_DEGREES}: {least}"
    );
    assert!(
        before.crosses && after.crosses,
        "the foot crosses the centre display"
    );
    assert!(
        !before.side && !after.side,
        "the console stays off the side displays"
    );
    assert!(
        before.least < 0.0,
        "the control: unlifted, the console's foot stands over the centre display: {}",
        before.least
    );
    assert!(
        after.least >= LIFT_MARGIN_DEGREES,
        "lifted, it clears by the margin: {}",
        after.least
    );
    assert!(
        least <= CLEARING_CONSOLE_LIFT_DEGREES + 0.01,
        "B10's lift clears with no less lift than the least that does: {least}"
    );
    // **B11, the owner's Q5 of stage 6**: lower (9) and pitched forward.
    // The lift alone at the placement's tilt (the tilt's control), then
    // the tilt stepped; the default printed last.
    let lowered = seen(DEFAULT_CONSOLE_LIFT_DEGREES, PLACED_CONSOLE_TILT_DEGREES);
    say(
        "b11",
        "lowered",
        DEFAULT_CONSOLE_LIFT_DEGREES,
        PLACED_CONSOLE_TILT_DEGREES,
        &lowered,
    );
    for tilt in [20.0, 28.0, 32.0] {
        say(
            "b11",
            "tilted",
            DEFAULT_CONSOLE_LIFT_DEGREES,
            tilt,
            &seen(DEFAULT_CONSOLE_LIFT_DEGREES, tilt),
        );
    }
    let b11 = seen(DEFAULT_CONSOLE_LIFT_DEGREES, B11_CONSOLE_TILT_DEGREES);
    say(
        "b11",
        "default",
        DEFAULT_CONSOLE_LIFT_DEGREES,
        B11_CONSOLE_TILT_DEGREES,
        &b11,
    );
    assert!(!b11.side, "the console stays off the side displays");
    assert!(
        (b11.least - lowered.least).abs() < 0.05,
        "the tilt turns the console about its foot: {} against {}",
        b11.least,
        lowered.least
    );
    assert!(
        b11.pitch[1] < after.pitch[1] - 2.0,
        "lower and pitched forward its top stands well under B10's: {} against {}",
        b11.pitch[1],
        after.pitch[1]
    );
    assert!(
        b11.pitch[1] < lowered.pitch[1] - 0.5,
        "the tilt takes height off its top: {} against {}",
        b11.pitch[1],
        lowered.pitch[1]
    );
    assert!(
        b11.glyph_px[0] >= 0.85 * after.glyph_px[0],
        "its text still reads: {} px against B10's {}",
        b11.glyph_px[0],
        after.glyph_px[0]
    );
    // **B12, the owner's Q10 of stage 7**: the tilt he flew, 40, the lift
    // still 9. Tilts between B11's and his printed on the way.
    for tilt in [36.0, 44.0] {
        say(
            "b12",
            "tilted",
            DEFAULT_CONSOLE_LIFT_DEGREES,
            tilt,
            &seen(DEFAULT_CONSOLE_LIFT_DEGREES, tilt),
        );
    }
    let owner = seen(DEFAULT_CONSOLE_LIFT_DEGREES, DEFAULT_CONSOLE_TILT_DEGREES);
    say(
        "b12",
        "default",
        DEFAULT_CONSOLE_LIFT_DEGREES,
        DEFAULT_CONSOLE_TILT_DEGREES,
        &owner,
    );
    assert!(
        (DEFAULT_CONSOLE_TILT_DEGREES - 40.0).abs() < f32::EPSILON,
        "the owner's 40"
    );
    assert!(!owner.side, "the console stays off the side displays");
    assert!(
        (owner.least - lowered.least).abs() < 0.05,
        "the tilt turns the console about its foot: {} against {}",
        owner.least,
        lowered.least
    );
    assert!(
        owner.pitch[1] < b11.pitch[1] - 0.5,
        "pitched further forward its top stands under B11's: {} against {}",
        owner.pitch[1],
        b11.pitch[1]
    );
    println!(
        "b12 console: at {DEFAULT_CONSOLE_TILT_DEGREES} its text is {:.0}% (least) and {:.0}% (median) of B11's at {B11_CONSOLE_TILT_DEGREES}, {:.0}% and {:.0}% of B10's",
        100.0 * owner.glyph_px[0] / b11.glyph_px[0],
        100.0 * owner.glyph_px[1] / b11.glyph_px[1],
        100.0 * owner.glyph_px[0] / after.glyph_px[0],
        100.0 * owner.glyph_px[1] / after.glyph_px[1]
    );
}

/// **The console's lift moves the console alone, and only fixed in the
/// cockpit**: every other element of the cockpit-fixed layout stands where
/// B9's lift puts it, every element of the pilot's where it stood; the
/// lever reads and holds.
#[test]
fn the_console_lift_moves_the_console_fixed_in_the_cockpit_only() {
    use crate::vr_hud_place::placement::APPROVED;
    let raised = console_lifted(APPROVED, 3.0);
    assert!((raised.console.pitch - APPROVED.console.pitch - 3.0).abs() < 1e-6);
    assert_eq!(raised.console.yaw, APPROVED.console.yaw);
    assert_eq!(raised.console.distance_m, APPROVED.console.distance_m);
    assert_eq!(raised.console.size, APPROVED.console.size);
    assert_eq!(raised.console.lean, APPROVED.console.lean);
    for (a, b) in [
        (raised.compass, APPROVED.compass),
        (raised.weapons, APPROVED.weapons),
        (raised.lance, APPROVED.lance),
        (raised.target, APPROVED.target),
        (raised.own, APPROVED.own),
    ] {
        assert_eq!(a, b);
    }
    crate::vr_hud_place::placement::force(Some(APPROVED));
    force_lift(Some(4.0));
    force_console_lift(Some(3.0));
    let pilot = Layout::Pilot.placement().unwrap();
    let cockpit = Layout::Cockpit.placement().unwrap();
    force_console_lift(Some(0.0));
    let unraised = Layout::Cockpit.placement().unwrap();
    force_console_lift(None);
    force_lift(None);
    crate::vr_hud_place::placement::force(None);
    assert_eq!(pilot.console, APPROVED.console);
    assert!((cockpit.console.pitch - APPROVED.console.pitch - 3.0).abs() < 1e-6);
    assert!((cockpit.weapons.pitch - APPROVED.weapons.pitch - 4.0).abs() < 1e-6);
    assert!((cockpit.own.pitch - APPROVED.own.pitch - 4.0).abs() < 1e-6);
    assert_eq!(cockpit.compass, unraised.compass);
    assert_eq!(cockpit.lance, unraised.lance);
    assert_eq!(cockpit.target, unraised.target);
    assert_eq!(cockpit.weapons, unraised.weapons);
    assert_eq!(cockpit.own, unraised.own);
    assert_eq!(unraised.console.pitch, APPROVED.console.pitch);
    assert_eq!(console_lift_of(None), Ok(DEFAULT_CONSOLE_LIFT_DEGREES));
    assert_eq!(console_lift_of(Some(" 2.5 ")), Ok(2.5));
    assert_eq!(console_lift_of(Some("0")), Ok(0.0));
    assert_eq!(console_lift_of(Some("99")), Ok(LIFT_BOUNDS.1));
    assert!(console_lift_of(Some("high")).is_err());
}

/// **The console's tilt turns the console alone, about its across axis,
/// and only fixed in the cockpit** (B11): the approved placement's console
/// reads [`PLACED_CONSOLE_TILT_DEGREES`] and is unchanged at it (the
/// control: within float rounding of the placement's own lean); at another
/// tilt its across axis, pin, yaw, pitch, distance and size are kept, its
/// axes stay a turn, and its face tilt reads back; every other element of
/// the cockpit-fixed layout and every element of the pilot's stands as it
/// was; the lever reads and holds.
#[test]
fn the_console_tilt_turns_the_console_fixed_in_the_cockpit_only() {
    use crate::vr_hud_place::placement::APPROVED;
    let placed = APPROVED.console.lean.expect("the console leans");
    assert!((face_tilt(&placed) - PLACED_CONSOLE_TILT_DEGREES).abs() < 0.01);
    let same = console_tilted(APPROVED, PLACED_CONSOLE_TILT_DEGREES)
        .console
        .lean
        .unwrap();
    for (a, b) in [
        (same.across, placed.across),
        (same.down, placed.down),
        (same.normal, placed.normal),
    ] {
        for k in 0..3 {
            assert!((a[k] - b[k]).abs() < 1e-4, "{a:?} against {b:?}");
        }
    }
    let turned = console_tilted(APPROVED, 24.0);
    let lean = turned.console.lean.unwrap();
    assert!((face_tilt(&lean) - 24.0).abs() < 0.01);
    assert_eq!(lean.across, placed.across);
    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    // The placement's axes are given to four places, so to 1e-3.
    assert!((dot(lean.down, lean.down) - 1.0).abs() < 1e-3);
    assert!((dot(lean.normal, lean.normal) - 1.0).abs() < 1e-3);
    assert!(dot(lean.down, lean.across).abs() < 1e-3);
    assert!(dot(lean.normal, lean.down).abs() < 1e-3);
    assert_eq!(
        crate::vr_hud_place::placement::Panel {
            lean: None,
            ..turned.console
        },
        crate::vr_hud_place::placement::Panel {
            lean: None,
            ..APPROVED.console
        }
    );
    for (a, b) in [
        (turned.compass, APPROVED.compass),
        (turned.weapons, APPROVED.weapons),
        (turned.lance, APPROVED.lance),
        (turned.target, APPROVED.target),
        (turned.own, APPROVED.own),
    ] {
        assert_eq!(a, b);
    }
    // A console facing the eye tilts from facing.
    let facing = crate::vr_hud_place::placement::HudPlacement {
        console: crate::vr_hud_place::placement::Panel {
            lean: None,
            ..APPROVED.console
        },
        ..APPROVED
    };
    let from_facing = console_tilted(facing, 10.0).console.lean.unwrap();
    assert!((face_tilt(&from_facing) - 10.0).abs() < 0.01);
    crate::vr_hud_place::placement::force(Some(APPROVED));
    force_console_tilt(Some(30.0));
    let pilot = Layout::Pilot.placement().unwrap();
    let cockpit = Layout::Cockpit.placement().unwrap();
    force_console_tilt(None);
    crate::vr_hud_place::placement::force(None);
    assert_eq!(pilot.console, APPROVED.console);
    assert!((face_tilt(&cockpit.console.lean.unwrap()) - 30.0).abs() < 0.01);
    assert_eq!(console_tilt_of(None), Ok(DEFAULT_CONSOLE_TILT_DEGREES));
    assert_eq!(console_tilt_of(Some(" 16 ")), Ok(16.0));
    assert_eq!(console_tilt_of(Some("-24")), Ok(24.0));
    assert_eq!(console_tilt_of(Some("99")), Ok(TILT_BOUNDS.1));
    assert!(console_tilt_of(Some("steep")).is_err());
}

/// **The owner's Steam Frame's eyes** (round eight's `-Case H` flight,
/// `vr-trace.csv`'s `e0_fov_*` and `e1_fov_*`, the same every frame):
/// OpenXR's left, right, up and down angles, radians. 49.7 degrees up and
/// 59.7 down in each eye.
const STEAM_FRAME: [[f32; 4]; 2] = [
    [-1.028_392_9, 0.881_573_7, 0.867_089_6, -1.042_489_6],
    [-0.877_850_2, 1.032_457, 0.869_969_5, -1.039_875_4],
];

/// [`eyes`] seen through the Steam Frame's lenses.
fn steam_frame_eyes(yaw: f32, pitch: f32, roll: f32) -> [View; 2] {
    let mut eyes = eyes(yaw, pitch, roll);
    for (eye, [left, right, up, down]) in eyes.iter_mut().zip(STEAM_FRAME) {
        eye.lens = Lens::OffAxis(Tangents::of_angles(left, right, down, up));
    }
    eyes
}

/// A canvas point of `plane`'s elevation in `eye`, degrees up from the
/// eye's axis, as the lens's own angles measure it.
fn elevation(plane: &Plane, eye: &View, v: f32) -> f32 {
    let at = Vec3::new(
        plane.origin.x + plane.right.x * 640.0 + plane.down.x * v,
        plane.origin.y + plane.right.y * 640.0 + plane.down.y * v,
        plane.origin.z + plane.right.z * 640.0 + plane.down.z * v,
    );
    let [_, up, ahead] = crate::vr_hud_place::in_eye(eye, at);
    up.atan2(ahead).to_degrees()
}

/// **The centre stands at the eyes' middle, not on the pose's axis**
/// (round nine, the owner's report of round eight: "the bottom of the box
/// is vertically aligned with the crosshair while the crosshair is centred
/// on the headset's screens"). Through the Steam Frame's lenses, 49.7
/// degrees up and 59.7 down, the middle of what each eye sees stands 5.0
/// degrees under its axis. **The default** puts the centre's canvas middle
/// there in both eyes (the eyes' middles differ by 0.15 degrees; the one
/// plane stands at their mean), and the brackets (canvas rows 388 to 700,
/// the "box") about it evenly to within their own 8 rows' difference (0.37
/// degrees) and that; **the control,
/// the axis as before round nine** (`centre_drop` 0, what HEAD drew), puts
/// the middle 5 degrees above it and the eyes' middle 2.5 degrees inside
/// the brackets' foot. On the stand-in's symmetric eyes the default is the
/// axis, as before. Whatever the head's turn and roll: the drop is in the
/// head's own axes.
#[test]
fn the_centre_stands_at_the_eyes_middle_through_an_asymmetric_lens() {
    use crate::vr_hud_place::{Placement, Resolved};
    let middle = |eye: &View| {
        let t = eye.lens.tangents();
        (t.up.atan() + t.down.atan()).to_degrees() * 0.5
    };
    let (top_row, foot_row) = (540.0 - 152.0, 540.0 + 160.0);
    let control = Resolved {
        placement: Placement {
            centre_drop: Some(0),
            ..Placement::default()
        },
        ..Resolved::default()
    };
    for (yaw, pitch, roll) in [(0.0, 0.0, 0.0), (30.0, -20.0, 15.0), (-60.0, 10.0, -20.0)] {
        for (lens, eyes) in [
            ("steam frame", steam_frame_eyes(yaw, pitch, roll)),
            ("symmetric", eyes(yaw, pitch, roll)),
        ] {
            let drop = crate::vr_hud_place::centre_drop_degrees(Placement::default(), &eyes);
            for (rule, resolved) in [("default", Resolved::default()), ("control", control)] {
                let laid = this_frame(&resolved, cockpit(), [0.0; 3], &eyes, Places::ACTIVE)
                    .expect("the cockpit layout is laid out");
                for (k, eye) in eyes.iter().enumerate() {
                    let m = middle(eye);
                    let centre = elevation(&laid.centre, eye, 540.0);
                    let top = elevation(&laid.centre, eye, top_row);
                    let foot = elevation(&laid.centre, eye, foot_row);
                    let (over, under) = (top - m, m - foot);
                    println!(
                        "centre: {lens},{rule},yaw={yaw},pitch={pitch},roll={roll},eye={k},drop={drop:.2},eye_middle={m:.2},centre={centre:.2},box_top={top:.2},box_foot={foot:.2},over={over:.2},under={under:.2}"
                    );
                    let symmetric = lens == "symmetric";
                    match (rule, symmetric) {
                        ("default", _) | ("control", true) => {
                            assert!(
                                (centre - m).abs() < 0.1,
                                "{lens} {rule} eye {k}: the centre at {centre} against the eyes' middle {m}"
                            );
                            assert!(
                                (over - under).abs() < 0.6,
                                "{lens} {rule} eye {k}: the box {over} over and {under} under the middle"
                            );
                        }
                        _ => {
                            assert!(
                                centre - m > 4.5 && under < 3.0 && over - under > 9.0,
                                "the control: the centre {centre} over the middle {m}, the foot {under} under it"
                            );
                        }
                    }
                }
            }
            if lens == "steam frame" {
                assert!((drop - 4.95).abs() < 0.05, "the Steam Frame's drop {drop}");
            } else {
                assert!(drop.abs() < 1e-4, "a symmetric eye's drop {drop}");
            }
        }
    }
}
