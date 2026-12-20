//! **A hand's laser click, modelled** (no headset). A trigger pull drives
//! [`Pointers::update`] frame by frame while the aim moves as a hand's does
//! when the index finger squeezes: a slow tremor of a fraction of a degree
//! and a dip of a degree or two that follows the trigger down and back up.
//! The events the lasers push are run through a toolkit context on the
//! modelled clock, so the toolkit's own rule decides click, drag or nothing
//! (a press and a release on one control, at most `max_click_dist` apart,
//! within `max_click_duration`). Run with `--nocapture` to read the prints.
use super::tests::{CENTRE, SIZE, aim, snapshot};
use super::*;
use egui::{Rect, Sense, Vec2, pos2, vec2};

/// A headset's frame: 90 Hz.
const DT: f32 = 1. / 90.;
/// The right hand's aim origin, metres in the seat's frame: right of,
/// below and ahead of the eye (the panel is `DEPTH` ahead of the eye).
const HAND: [f32; 3] = [0.15, -0.30, -0.35];
/// The other hand, resting on the panel in the two-hand runs.
const LEFT_HAND: [f32; 3] = [-0.15, -0.30, -0.35];
/// Modelled pulls per control in the hit-rate table.
const PULLS: usize = 400;

/// A seeded generator (xorshift64*), so every run models the same pulls.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

/// One modelled pull. Angles in degrees, times in seconds, points on the
/// 1920 x 1080 panel (one point a pixel in the VR shell).
#[derive(Clone, Copy, Debug)]
struct Pull {
    /// The panel point the hand aims at before the pull.
    rest: Pos2,
    /// The aim's dip at a full pull, downwards, following the trigger.
    dip: f32,
    /// The tremor's amplitude on each axis, and its frequency.
    tremor: f32,
    hz: f32,
    phase: f32,
    /// At rest before the pull; the trigger's travel down, held, back up.
    lead: f32,
    rise: f32,
    hold: f32,
    fall: f32,
    /// The deepest travel the pull reaches.
    peak: f32,
    /// The finger's own tremor in travel (about 8 Hz).
    noise: f32,
    /// A deliberate turn while held, degrees a second (x right, y down).
    sweep: Vec2,
    /// A second pull: seconds between the first's release and the second's
    /// start, and the lowest travel between them.
    again: Option<(f32, f32)>,
}

impl Pull {
    fn steady(rest: Pos2, dip: f32) -> Self {
        Self {
            rest,
            dip,
            tremor: 0.15,
            hz: 9.,
            phase: 0.7,
            lead: 0.2,
            rise: 0.12,
            hold: 0.1,
            fall: 0.12,
            peak: 1.,
            noise: 0.,
            sweep: Vec2::ZERO,
            again: None,
        }
    }

    fn random(rng: &mut Rng, target: Rect) -> Self {
        let tremor = rng.range(0.05, 0.3);
        // The hand pulls once its marker sits on the control: its rest, with
        // the tremor about it, lies inside the control.
        let slack = |half: f32| (half - tremor * px_per_degree() - 2.).max(0.) * 0.8;
        let rest = target.center()
            + vec2(
                rng.range(-1., 1.) * slack(target.width() / 2.),
                rng.range(-1., 1.) * slack(target.height() / 2.),
            );
        Self {
            rest,
            dip: rng.range(0.5, 2.5),
            tremor,
            hz: rng.range(6., 12.),
            phase: rng.range(0., std::f32::consts::TAU),
            lead: rng.range(0.1, 0.3),
            rise: rng.range(0.06, 0.2),
            hold: rng.range(0., 0.25),
            fall: rng.range(0.06, 0.2),
            peak: rng.range(0.85, 1.),
            noise: rng.range(0., 0.03),
            sweep: Vec2::ZERO,
            again: None,
        }
    }

    fn length(&self) -> f32 {
        let one = self.rise + self.hold + self.fall;
        self.lead + one + self.again.map_or(0., |(pause, _)| pause + one) + 0.3
    }

    /// The trigger's travel at `t`.
    fn travel(&self, t: f32) -> f32 {
        let smooth = |x: f32| {
            let x = x.clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let one = |t: f32| {
            if t < 0. {
                0.
            } else if t < self.rise {
                smooth(t / self.rise)
            } else if t < self.rise + self.hold {
                1.
            } else {
                1. - smooth((t - self.rise - self.hold) / self.fall)
            }
        };
        let t = t - self.lead;
        let mut v = one(t);
        if let Some((pause, floor)) = self.again {
            let first = self.rise + self.hold + self.fall;
            v = v.max(one(t - first - pause));
            let between = self.rise + self.hold..first + pause + self.rise;
            if between.contains(&t) {
                v = v.max(floor);
            }
        }
        let v = v * self.peak;
        if v > 0.02 {
            (v + self.noise * (std::f32::consts::TAU * 8.3 * t + self.phase).sin()).clamp(0., 1.)
        } else {
            v
        }
    }

    /// The aim at `t`: towards the rest point, turned by the tremor, the
    /// dip (in proportion to the travel) and the sweep.
    fn ray(&self, t: f32) -> Ray {
        let [yaw, pitch] = angles_to(HAND, self.rest);
        let wave = |k: f32, p: f32| (std::f32::consts::TAU * self.hz * k * t + p).sin();
        let held = (t - self.lead - self.rise).clamp(0., self.hold);
        let yaw =
            yaw + (self.tremor * wave(0.77, 2. * self.phase) + self.sweep.x * held).to_radians();
        let pitch = pitch
            + (self.tremor * wave(1., self.phase)
                - self.dip * self.travel(t)
                - self.sweep.y * held)
                .to_radians();
        Ray {
            origin: HAND,
            direction: aim_at(yaw, pitch),
        }
    }
}

fn half() -> [f32; 2] {
    Panel::new(CENTRE, SIZE, [None; 2]).half
}

/// A panel point (points) in metres in the seat's frame.
fn metres(p: Pos2) -> [f32; 3] {
    let h = half();
    [
        (p.x / SIZE.0 as f32 - 0.5) * 2. * h[0],
        (0.5 - p.y / SIZE.1 as f32) * 2. * h[1],
        -DEPTH,
    ]
}

/// Yaw (right positive) and pitch (up positive), radians, from `from` to
/// a panel point.
fn angles_to(from: [f32; 3], p: Pos2) -> [f32; 2] {
    let m = metres(p);
    let v = [m[0] - from[0], m[1] - from[1], m[2] - from[2]];
    [v[0].atan2(-v[2]), v[1].atan2(v[0].hypot(v[2]))]
}

fn aim_at(yaw: f32, pitch: f32) -> [f32; 3] {
    [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    ]
}

/// The panel's points a degree of the hand's pitch covers at its centre.
fn px_per_degree() -> f32 {
    let centre = pos2(960., 540.);
    let [yaw, pitch] = angles_to(HAND, centre);
    let hit = |pitch: f32| {
        let panel = Panel::new(
            CENTRE,
            SIZE,
            [
                None,
                Some(Ray {
                    origin: HAND,
                    direction: aim_at(yaw, pitch),
                }),
            ],
        );
        panel.hit(1).unwrap()[1] * SIZE.1 as f32
    };
    hit(pitch - 1f32.to_radians()) - hit(pitch)
}

/// Controls laid out on the panel, one of them the one aimed at.
struct Scene {
    name: &'static str,
    controls: Vec<Rect>,
    target: usize,
    sense: Sense,
}

impl Scene {
    /// A small square button alone (a close button, a toggle: 28 points).
    fn small() -> Self {
        Self {
            name: "small button 28x28, alone",
            controls: vec![Rect::from_center_size(pos2(960., 540.), vec2(28., 28.))],
            target: 0,
            sense: Sense::click(),
        }
    }
    /// A data row (40 points) in a list, rows 2 apart.
    fn row() -> Self {
        let row = |k: f32| Rect::from_min_size(pos2(760., 520. + k * 42.), vec2(400., 40.));
        Self {
            name: "list row 400x40, rows 2 apart",
            controls: vec![row(-1.), row(0.), row(1.)],
            target: 1,
            sense: Sense::click(),
        }
    }
    /// A tab (150 x 48) in the top bar's row, tabs 4 apart.
    fn tab() -> Self {
        let tab = |k: f32| Rect::from_min_size(pos2(885. + k * 154., 516.), vec2(150., 48.));
        Self {
            name: "tab 150x48, tabs 4 apart",
            controls: vec![tab(-1.), tab(0.), tab(1.)],
            target: 1,
            sense: Sense::click(),
        }
    }
    fn all() -> [Self; 3] {
        [Self::small(), Self::row(), Self::tab()]
    }
}

/// What one modelled pull did.
#[derive(Default, Debug)]
struct Flight {
    clicks: Vec<usize>,
    dragged: usize,
    drag: Vec2,
    presses: Vec<Pos2>,
    releases: Vec<Pos2>,
    press_frames: Vec<usize>,
    release_frames: Vec<usize>,
    /// The farthest the toolkit's pointer went from the press while down.
    moved: f32,
    /// The toolkit pointer's longest step in one frame while down.
    step: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Outcome {
    /// The aimed control clicked, once.
    Click,
    /// Another control clicked.
    Wrong,
    /// The press landed on the aimed control and the toolkit refused the
    /// click (moved too far: a drag; or held too long).
    Refused,
    /// The press landed off the aimed control and nothing clicked.
    Off,
    /// The trigger never pressed.
    NoPress,
    /// More than one click.
    Twice,
}

impl Flight {
    fn outcome(&self, scene: &Scene) -> Outcome {
        let target = scene.controls[scene.target];
        match self.clicks.as_slice() {
            [k] if *k == scene.target => Outcome::Click,
            [_, _, ..] => Outcome::Twice,
            [_] => Outcome::Wrong,
            [] if self.presses.is_empty() => Outcome::NoPress,
            [] if target.expand(1.).contains(self.presses[0]) => Outcome::Refused,
            [] => Outcome::Off,
        }
    }
}

/// Fly one pull at a scene, the other hand resting on the panel or not.
fn fly(pull: &Pull, scene: &Scene, other_hand: bool) -> Flight {
    let mut pointers = Pointers::default();
    let mut ui = UiHost::new();
    let mut keys = crate::osk::Keyboard::default();
    let ctx = egui::Context::default();
    crate::ui::install_theme(&ctx);
    let mut flight = Flight::default();
    let mut toolkit: Option<Pos2> = None;
    let mut down: Option<Pos2> = None;
    let rest = pos2(500., 300.);
    let frames = (pull.length() / DT).ceil() as usize;
    for frame in 0..frames {
        let t = frame as f32 * DT;
        let other = other_hand.then(|| {
            let [yaw, pitch] = angles_to(LEFT_HAND, rest);
            let wave = (std::f32::consts::TAU * 7.3 * t).sin() * 0.2;
            Ray {
                origin: LEFT_HAND,
                direction: aim_at(yaw + wave.to_radians(), pitch - wave.to_radians()),
            }
        });
        let panel = Panel::new(CENTRE, SIZE, [other, Some(pull.ray(t))]);
        pointers.update(
            &mut ui,
            &mut keys,
            Some(panel),
            &snapshot(0., pull.travel(t)),
            SIZE,
            DT,
        );
        let events = ui.take_events();
        for event in &events {
            match *event {
                Event::PointerMoved(p) => {
                    if let (Some(o), Some(q)) = (down, toolkit) {
                        flight.moved = flight.moved.max(o.distance(p));
                        flight.step = flight.step.max(q.distance(p));
                    }
                    toolkit = Some(p);
                }
                Event::PointerButton { pos, pressed, .. } => {
                    if pressed {
                        flight.presses.push(pos);
                        flight.press_frames.push(frame);
                        down = Some(pos);
                    } else {
                        flight.releases.push(pos);
                        flight.release_frames.push(frame);
                        down = None;
                    }
                    toolkit = Some(pos);
                }
                _ => {}
            }
        }
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
            time: Some(f64::from(t)),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    for (k, rect) in scene.controls.iter().enumerate() {
                        let response = ui.interact(*rect, egui::Id::new(("model", k)), scene.sense);
                        if response.clicked() {
                            flight.clicks.push(k);
                        }
                        if response.dragged() {
                            flight.dragged += 1;
                            flight.drag += response.drag_delta();
                        }
                    }
                });
        });
    }
    flight
}

fn rate(count: usize, of: usize) -> String {
    format!("{:.1}%", 100. * count as f32 / of as f32)
}

/// The hit rates of `PULLS` random pulls at each control, one hand and two.
fn table() -> Vec<(String, [usize; 6])> {
    let mut rows = Vec::new();
    for other in [false, true] {
        for scene in Scene::all() {
            let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ scene.name.len() as u64);
            let mut counts = [0; 6];
            for _ in 0..PULLS {
                let pull = Pull::random(&mut rng, scene.controls[scene.target]);
                let k = match fly(&pull, &scene, other).outcome(&scene) {
                    Outcome::Click => 0,
                    Outcome::Wrong => 1,
                    Outcome::Refused => 2,
                    Outcome::Off => 3,
                    Outcome::NoPress => 4,
                    Outcome::Twice => 5,
                };
                counts[k] += 1;
            }
            let hands = if other { "two hands" } else { "one hand" };
            rows.push((format!("{} ({hands})", scene.name), counts));
        }
    }
    rows
}

/// **Step 1, the measurement**: the numbers, a sweep of the dip at each
/// control, the trigger near its thresholds, and the hit rates of a few
/// hundred random pulls. Asserts that the aimed control clicks first time
/// on at least 99 pulls in 100 at every size, with one hand and two.
#[test]
fn a_wobbling_pull_clicks_the_control_it_began_on() {
    let ppd = px_per_degree();
    let opts = egui::InputOptions::default();
    println!("model: panel {SIZE:?} points at {DEPTH} m from the eye, hand at {HAND:?} m");
    println!(
        "model: one degree of the hand's pitch = {ppd:.1} points at the panel's centre; \
         toolkit click: at most {} points from the press, within {} s",
        opts.max_click_dist, opts.max_click_duration
    );
    // The thresholds, read off the code's behaviour: raise the travel
    // slowly and lower it slowly; where do the press and release happen?
    let mut ui = UiHost::new();
    let mut keys = crate::osk::Keyboard::default();
    let mut cursor = Pointers::default();
    let panel = Panel::new(CENTRE, SIZE, [None, Some(aim(0., 0.))]);
    let (mut pressed_at, mut released_at) = (None, None);
    for k in (0..=100).chain((0..=100).rev()) {
        let v = k as f32 / 100.;
        cursor.update(&mut ui, &mut keys, Some(panel), &snapshot(0., v), SIZE, DT);
        for e in ui.take_events() {
            if let Event::PointerButton { pressed, .. } = e {
                if pressed {
                    pressed_at.get_or_insert(v);
                } else {
                    released_at.get_or_insert(v);
                }
            }
        }
    }
    println!("model: the trigger presses at travel {pressed_at:?} and releases at {released_at:?}");
    // A finger trembling at a threshold: +-0.05 travel at 8 Hz for a second.
    for centre in [0.65, 0.35] {
        let mut cursor = Pointers::default();
        let (mut presses, mut releases) = (0, 0);
        let mut frames = vec![0.; 5];
        frames.extend((0..90).map(|f| {
            let base = if centre < 0.5 && f < 10 { 1. } else { centre };
            base + 0.05 * (std::f32::consts::TAU * 8. * f as f32 * DT).sin()
        }));
        frames.extend([0.; 5]);
        for v in frames {
            cursor.update(&mut ui, &mut keys, Some(panel), &snapshot(0., v), SIZE, DT);
            for e in ui.take_events() {
                if let Event::PointerButton { pressed, .. } = e {
                    if pressed {
                        presses += 1;
                    } else {
                        releases += 1;
                    }
                }
            }
        }
        println!(
            "model: a finger trembling +-0.05 about travel {centre}: {presses} press(es), {releases} release(s)"
        );
    }
    // The sweep: a steady pull (rise 0.12 s, held 0.10 s, fall 0.12 s,
    // tremor 0.15 degrees at 9 Hz) aimed at each control's centre.
    println!(
        "model: sweep | control | dip deg | press dx,dy | release dx,dy | moved after press | frames press..release | outcome"
    );
    for scene in Scene::all() {
        let target = scene.controls[scene.target];
        for dip in [0., 0.5, 1., 1.5, 2., 2.5, 3., 4.] {
            let pull = Pull::steady(target.center(), dip);
            let f = fly(&pull, &scene, false);
            let off = |p: Option<&Pos2>| {
                p.map_or("-".to_owned(), |p| {
                    format!(
                        "{:+.1},{:+.1}",
                        p.x - target.center().x,
                        p.y - target.center().y
                    )
                })
            };
            let frames = f
                .press_frames
                .first()
                .zip(f.release_frames.first())
                .map_or("-".to_owned(), |(a, b)| format!("{}", b - a));
            println!(
                "model: sweep | {} | {dip:.1} | {} | {} | {:.1} | {frames} | {:?}",
                scene.name,
                off(f.presses.first()),
                off(f.releases.first()),
                f.moved,
                f.outcome(&scene)
            );
        }
    }
    println!(
        "model: table | control | click | wrong control | refused (drag) | pressed off | no press | twice"
    );
    let rows = table();
    for (name, c) in &rows {
        println!(
            "model: table | {name} | {} | {} | {} | {} | {} | {}",
            rate(c[0], PULLS),
            rate(c[1], PULLS),
            rate(c[2], PULLS),
            rate(c[3], PULLS),
            rate(c[4], PULLS),
            rate(c[5], PULLS)
        );
    }
    for (name, c) in &rows {
        assert!(
            c[0] * 100 >= PULLS * 99,
            "{name}: {} of {PULLS} pulls clicked the control they began on",
            c[0]
        );
    }
}

/// **Step 4**: a deliberate drag still drags, and the point lets go of the
/// pull's spot without a jump.
#[test]
fn a_slider_and_a_list_still_drag_without_a_jump() {
    let ppd = px_per_degree();
    for (name, rect, sense, sweep) in [
        (
            "slider",
            Rect::from_center_size(pos2(960., 540.), vec2(900., 24.)),
            Sense::click_and_drag(),
            vec2(20., 0.),
        ),
        (
            "list",
            Rect::from_center_size(pos2(960., 540.), vec2(400., 700.)),
            Sense::drag(),
            vec2(0., -20.),
        ),
    ] {
        let scene = Scene {
            name,
            controls: vec![rect],
            target: 0,
            sense,
        };
        let mut pull = Pull::steady(pos2(960., 540.), 1.5);
        pull.hold = 0.6;
        pull.sweep = sweep;
        let f = fly(&pull, &scene, false);
        // Twelve degrees of sweep: the drag covers most of them.
        let along = f.drag.dot(sweep.normalized()).abs();
        println!(
            "model: {name}: dragged {} frames, {along:.0} points along the sweep ({:.0} swept), longest step {:.1}",
            f.dragged,
            12. * ppd,
            f.step
        );
        assert!(f.clicks.is_empty(), "{name}: a drag clicked");
        assert!(f.dragged > 20, "{name}: dragged {} frames", f.dragged);
        assert!(along > 6. * ppd, "{name}: dragged {along} points");
        // A sweep of 20 degrees a second moves the aim about 3.4 points a
        // frame; the let-go adds a share of the gap, never the whole gap.
        assert!(f.step < 12., "{name}: the pointer jumped {} points", f.step);
    }
}

/// **Step 4**: two quick pulls are two clicks, whether the trigger opens
/// fully between them or only past its release.
#[test]
fn two_quick_pulls_are_two_clicks() {
    let scene = Scene::row();
    let target = scene.controls[scene.target];
    for floor in [0., 0.2] {
        let mut pull = Pull::steady(target.center(), 1.5);
        pull.rise = 0.07;
        pull.hold = 0.03;
        pull.fall = 0.07;
        pull.again = Some((0.08, floor));
        let f = fly(&pull, &scene, false);
        assert_eq!(f.clicks, vec![1, 1], "floor {floor}: {f:?}");
    }
}

/// **Step 4**: a pull begun off any control, whose dip carries the aim onto
/// one before the trigger presses, clicks nothing.
#[test]
fn a_pull_begun_off_a_control_clicks_nothing() {
    let row = Rect::from_min_size(pos2(760., 540.), vec2(400., 40.));
    let scene = Scene {
        name: "a lone row",
        controls: vec![row],
        target: 0,
        sense: Sense::click(),
    };
    // Ten points above the row, a two-degree dip: by the press the aim is
    // well inside it.
    let pull = Pull::steady(pos2(960., 530.), 2.);
    let f = fly(&pull, &scene, false);
    println!(
        "model: begun 10 points above a row: press at {:?}, clicks {:?}",
        f.presses.first(),
        f.clicks
    );
    assert!(f.clicks.is_empty(), "{f:?}");
}
