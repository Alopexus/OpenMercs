//! The HUD's transitions and the draws that run through them: the radar's and
//! the panes' start-up and shutdown, and the map's damaged draw.
//!
//! A **transition** is the original's `{active, was_active, elapsed}` state
//! over `{duration, from, to, out}` rectangles (`0x1004C0E0` starts one,
//! `0x1004C1E3` and `0x1004C2F5` step it). Everything here is presentation:
//! it is stepped once a frame with the frame's ticks, draws its randoms from
//! a stream the caller hands it, and changes nothing a tick computes. See
//! `docs/behavior/hud.md`, *The transitions*, *The start-up and shutdown sets*
//! and *The map's damaged draw*.

use mercs_render::hud::PANE_COUNT;
use mercs_render::hud_original::PANES;
use mercs_sim::movement::power;

/// `0x100076A0`: a 16.16 product, rounded on bit 15.
#[must_use]
pub fn fixmul(a: i32, b: i32) -> i32 {
    let product = i64::from(a) * i64::from(b);
    ((product >> 16) + ((product >> 15) & 1)) as i32
}

/// `0x1002A160`: a 16.16 quotient, truncated toward zero.
#[must_use]
pub fn fixdiv(a: i32, b: i32) -> i32 {
    if b == 0 {
        return 0;
    }
    ((i64::from(a) << 16) / i64::from(b)) as i32
}

/// A rectangle as the original's five-word records hold it: inclusive edges,
/// in pixels once converted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edges {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Edges {
    #[must_use]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The renderer's rectangle over the same pixels.
    #[must_use]
    pub fn rect(self) -> mercs_render::overlay::Rect {
        mercs_render::overlay::Rect::new(
            self.left,
            self.top,
            self.right - self.left + 1,
            self.bottom - self.top + 1,
        )
    }

    /// The edges of a renderer's rectangle.
    #[must_use]
    pub fn of(rect: mercs_render::overlay::Rect) -> Self {
        Self::new(
            rect.x,
            rect.y,
            rect.x + rect.width - 1,
            rect.y + rect.height - 1,
        )
    }
}

/// Which edges `0x1004C118` lerps: mode 0 all four, 1 the left and right,
/// 2 the top and bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pair {
    All,
    Across,
    Down,
}

/// `0x1004C118(start, end, out, t, mode)`: `out`'s chosen edges at
/// `start + (end − start) × t`, the others left as they are.
fn lerp(start: Edges, end: Edges, out: &mut Edges, t: i32, pair: Pair) {
    let at = |a: i32, b: i32| a + fixmul(t, b - a);
    if pair != Pair::Down {
        out.left = at(start.left, end.left);
        out.right = at(start.right, end.right);
    }
    if pair != Pair::Across {
        out.top = at(start.top, end.top);
        out.bottom = at(start.bottom, end.bottom);
    }
}

/// One transition's state and its duration in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub duration: i32,
    active: bool,
    was_active: bool,
    elapsed: i32,
}

impl Transition {
    #[must_use]
    pub const fn new(duration: i32) -> Self {
        Self {
            duration,
            active: false,
            was_active: false,
            elapsed: 0,
        }
    }

    /// `0x1004C0E0`: active, and not yet noticed.
    pub fn start(&mut self) {
        self.active = true;
        self.was_active = false;
    }

    /// The damaged map's jump into the middle (`0x100513D0`).
    pub fn set_elapsed(&mut self, elapsed: i32) {
        self.elapsed = elapsed;
    }

    /// `0x1004C1E3(dir, obj)`: all four edges from `from` to `to` — or back,
    /// `reverse` — over the duration. `None` once it has stopped.
    pub fn step_straight(
        &mut self,
        reverse: bool,
        from: Edges,
        to: Edges,
        frame_ticks: i32,
    ) -> Option<Edges> {
        self.step(reverse, from, to, frame_ticks, false)
    }

    /// `0x1004C2F5(dir, obj)`: two stages, one pair of edges at a time —
    /// across then down going forward, down then across going back.
    pub fn step_two_stage(
        &mut self,
        reverse: bool,
        from: Edges,
        to: Edges,
        frame_ticks: i32,
    ) -> Option<Edges> {
        self.step(reverse, from, to, frame_ticks, true)
    }

    fn step(
        &mut self,
        reverse: bool,
        from: Edges,
        to: Edges,
        frame_ticks: i32,
        two_stage: bool,
    ) -> Option<Edges> {
        let (start, end) = if reverse { (to, from) } else { (from, to) };
        let (first, second) = if reverse {
            (Pair::Down, Pair::Across)
        } else {
            (Pair::Across, Pair::Down)
        };
        let was = self.active;
        let mut active = was;
        let mut out = None;
        if was {
            if !self.was_active {
                self.elapsed = 0;
                out = Some(start);
            } else {
                self.elapsed += frame_ticks;
                let t = fixdiv(self.elapsed, self.duration);
                let mut edges;
                if t >= 0x10000 {
                    edges = end;
                    self.elapsed = 0;
                    active = false;
                } else if !two_stage {
                    edges = start;
                    lerp(start, end, &mut edges, t, Pair::All);
                } else if t <= 0x8000 {
                    edges = start;
                    lerp(start, end, &mut edges, fixmul(t, 0x20000), first);
                } else {
                    edges = end;
                    lerp(start, end, &mut edges, fixmul(t - 0x8000, 0x20000), second);
                }
                out = Some(edges);
            }
        }
        self.was_active = was;
        self.active = active;
        out
    }
}

/// `0x1004A818(rect, src, dst)`: a record's fractions times the element's
/// `right − left` and `bottom − top`, **with no offset** — so the result is
/// in the element's own coordinates and lands at the screen's corner.
#[must_use]
pub fn element_local(element: Edges, fractions: Edges) -> Edges {
    let (w, h) = (element.right - element.left, element.bottom - element.top);
    Edges::new(
        fixmul(fractions.left, w),
        fixmul(fractions.top, h),
        fixmul(fractions.right, w),
        fixmul(fractions.bottom, h),
    )
}

/// The authored start of the radar's, the target pane's and the shared
/// pane transition: the element's centre, as a point.
const CENTRE: Edges = Edges::new(0x8000, 0x8000, 0x8000, 0x8000);
/// Their authored end: the whole element.
const WHOLE: Edges = Edges::new(0, 0, 0x10000, 0x10000);

/// The radar's and the target pane's converted records: a point at
/// `(w/2, h/2)` and `(0, 0)–(w, h)`, at the screen's corner.
#[must_use]
pub fn corner_records(element: Edges) -> (Edges, Edges) {
    (
        element_local(element, CENTRE),
        element_local(element, WHOLE),
    )
}

/// **The shared pane transition's records**, as the six conversions leave
/// them: every edge zero at every display this project opens. See
/// `docs/behavior/hud.md`, *The transitions*.
pub const SHARED_PANE_RECORDS: (Edges, Edges) = (Edges::new(0, 0, 0, 0), Edges::new(0, 0, 0, 0));

/// The duration of the radar's, the target pane's and the shared pane
/// transition: 181 ticks, a second.
pub const ELEMENT_TRANSITION_TICKS: i32 = 181;
/// The map's: 543 ticks, three seconds.
pub const MAP_TRANSITION_TICKS: i32 = 543;

/// The map transition's two records as `0x1004F396`–`0x1004F423` convert
/// them for a `width` × `height` display: `0x1004AA8B` takes the x fractions
/// to the 320-wide design space and sets the top and the bottom both to
/// `ftol(pixel_aspect × 0.8333)`, and `0x1004AC3E` centres the result on the
/// screen. Two horizontal lines through the middle, 96 and 320 pixels wide.
#[must_use]
pub fn map_records(width: i32, height: i32) -> (Edges, Edges) {
    // `0x1004AA8B` writes the one value `ftol(pixel_aspect × 0.8333)` over
    // both the top and the bottom, so whatever the display the record is no
    // rows high, and `0x1004AC3E` measures its height from those two alone:
    // the value itself does not survive the centring.
    let convert = |fractions: Edges| {
        let left = fixmul(fractions.left, 319);
        let right = fixmul(fractions.right, 319);
        let (w, h) = (right - left, 0);
        // `0x1004AC3E`: `(extent − 1 − (size + 1)) / 2`, a signed halving.
        let dx = ((width - 1) - (w + 1) - 1) / 2;
        let dy = ((height - 1) - (h + 1) - 1) / 2;
        Edges::new(dx, dy, w + dx, h + dy)
    };
    (
        convert(Edges::new(0x599a, 0x599a, 0xa666, 0xa666)),
        convert(WHOLE),
    )
}

/// What the map draws this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapFrame {
    /// The map as ever.
    Normal,
    /// **Static**: the map, plan and overlay, drawn into this line alone,
    /// the rest of the screen the frame's clear, and no HUD.
    Static(Edges),
}

/// `0x100512B8`, the map's damaged draw: random quiet stretches of the
/// normal map and random static stretches between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamagedMap {
    /// `[0x100AF96C]`: 0 pick a quiet stretch, 1 quiet, 2 static.
    phase: u8,
    /// `[0x100AF960]`.
    quiet_until: i32,
    /// `[0x100AF964]`.
    static_until: i32,
    transition: Transition,
}

impl Default for DamagedMap {
    fn default() -> Self {
        Self {
            phase: 0,
            quiet_until: 0,
            static_until: 0,
            transition: Transition::new(MAP_TRANSITION_TICKS),
        }
    }
}

impl DamagedMap {
    /// One frame of the damaged map, run only while the radar element's
    /// state is not 0 and the map is up (`0x1004F7EC`, `0x10051423`).
    ///
    /// `menu_open` is overlay 4, `MAIN_MENU` (`0x1003D2DB(4)`); `rand(n)` is
    /// `0x1005169C`, a draw in `0..n` (a non-positive `n` taken as its
    /// magnitude, at least 1). The flag `[0x101087B8]` the same test reads has
    /// no writer in `.text` and is not kept.
    pub fn frame(
        &mut self,
        now: i32,
        frame_ticks: i32,
        menu_open: bool,
        (from, to): (Edges, Edges),
        mut rand: impl FnMut(i32) -> i32,
    ) -> MapFrame {
        let mut draw = |n: i32| rand(n.unsigned_abs().max(1) as i32);
        if menu_open {
            return MapFrame::Normal;
        }
        let duration = self.transition.duration;
        if self.phase == 0 {
            self.quiet_until = now + draw(duration);
            self.phase = 1;
        }
        if self.phase == 1 {
            if now < self.quiet_until {
                return MapFrame::Normal;
            }
            self.phase = 2;
            self.static_until = now + draw(duration);
            self.transition.start();
        }
        self.transition
            .set_elapsed(draw(duration - frame_ticks - 1));
        // `0x10051139(1, d, obj, 1)`: backwards, and with nothing from the
        // stepper the end it would have reached (`0x1005118A`).
        let line = self
            .transition
            .step_straight(true, from, to, frame_ticks)
            .unwrap_or(from);
        if now > self.static_until {
            self.phase = 0;
        }
        MapFrame::Static(line)
    }
}

/// How a pane or the radar is drawn this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SetDraw {
    /// As the running set draws it.
    #[default]
    Normal,
    /// Into these edges instead of its own rectangle.
    At(Edges),
    /// Not at all.
    Hidden,
}

/// Which draw set the lifecycle picks (`0x1001799E`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawSet {
    Running,
    StartUp,
    /// Every state but 1, 2, 4 and 5.
    Shutdown,
    /// 4 and 5, which draw nothing.
    Dead,
}

impl DrawSet {
    #[must_use]
    pub fn of(state: i32) -> Self {
        match state {
            power::RUNNING => Self::Running,
            power::STARTING => Self::StartUp,
            power::DESTROYED | power::EJECTED => Self::Dead,
            _ => Self::Shutdown,
        }
    }
}

/// The weapon slots' periods, `0x1008FA68[3..17]`: a slot's start-up label
/// shows once the mission clock passes its element's.
pub const WEAPON_PERIODS: [i32; 14] = [
    543, 573, 603, 633, 663, 693, 723, 814, 784, 754, 724, 693, 723, 753,
];

/// The element index of the target pane.
const TARGET_PANE: usize = 17;
/// The elements linked to the shared pane transition, `0x1008F9D8`, of the
/// seven panes; 32 and 33 have no link.
const SHARED_LINK: [usize; 4] = [2, 22, 26, 31];

/// What the start-up and shutdown sets draw this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetFrame {
    pub set: DrawSet,
    pub radar: SetDraw,
    /// In [`PANES`] order.
    pub panes: [SetDraw; PANE_COUNT],
    /// Which weapon slots' labels the start-up draws.
    pub weapon_labels: [bool; 14],
}

/// The draw sets' memory across frames: the radar's set word, the three
/// transitions and each pane's last recorded lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawSets {
    /// `[0x101087AC]`: 1 start-up, 3 shutdown, 4 running.
    radar_set: i32,
    /// The radars' one state, `0x100AF9D8`.
    radar: Transition,
    /// `0x100A6688`, shared by the linked panes.
    shared: Transition,
    /// `0x100A6678`, the target pane's own.
    target: Transition,
    /// Each pane element's `+0xB0`.
    last: [i32; PANE_COUNT],
}

impl Default for DrawSets {
    fn default() -> Self {
        Self {
            radar_set: 0,
            radar: Transition::new(ELEMENT_TRANSITION_TICKS),
            shared: Transition::new(ELEMENT_TRANSITION_TICKS),
            target: Transition::new(ELEMENT_TRANSITION_TICKS),
            last: [0; PANE_COUNT],
        }
    }
}

/// What a frame of the draw sets is given.
#[derive(Debug, Clone, Copy)]
pub struct SetInputs {
    /// The player's `+0xDD4`.
    pub state: i32,
    pub frame_ticks: i32,
    /// The mission clock.
    pub now: i32,
    pub radar_mode: u8,
    /// The radar's own rectangle in the current mode, when it has one.
    pub radar: Option<Edges>,
    pub pane_modes: [u8; PANE_COUNT],
    /// The target pane's rectangle.
    pub target_pane: Edges,
    /// `[0x100A0544]` is not 0.
    pub target_display: bool,
}

impl DrawSets {
    /// Step the set the lifecycle picks, in the order the original's pass
    /// calls it: the radar, then the elements in table order.
    pub fn frame(&mut self, inputs: &SetInputs) -> SetFrame {
        let set = DrawSet::of(inputs.state);
        let mut frame = SetFrame {
            set,
            radar: SetDraw::Normal,
            panes: [SetDraw::Normal; PANE_COUNT],
            weapon_labels: [false; 14],
        };
        match set {
            DrawSet::Dead => {
                frame.radar = SetDraw::Hidden;
                frame.panes = [SetDraw::Hidden; PANE_COUNT];
            }
            DrawSet::Running => {
                // `0x1004F56D` notes the set; the dispatch records 2 in every
                // enabled pane not in mode 0 (`0x1003E951`).
                self.radar_set = 4;
                for (index, mode) in inputs.pane_modes.iter().enumerate() {
                    if *mode != 0 {
                        self.last[index] = inputs.state;
                    }
                }
            }
            DrawSet::StartUp | DrawSet::Shutdown => {
                let starting = set == DrawSet::StartUp;
                frame.radar = self.radar_frame(inputs, starting);
                for (index, (element, _, _)) in PANES.iter().enumerate() {
                    frame.panes[index] = self.pane_frame(inputs, index, *element, starting);
                }
                if starting {
                    for (shown, period) in frame.weapon_labels.iter_mut().zip(WEAPON_PERIODS) {
                        *shown = inputs.now > period;
                    }
                }
            }
        }
        frame
    }

    /// `0x100511FC` and `0x100514FE`.
    fn radar_frame(&mut self, inputs: &SetInputs, starting: bool) -> SetDraw {
        let Some(rect) = inputs.radar.filter(|_| matches!(inputs.radar_mode, 1 | 2)) else {
            // The map draws itself through its own frame function; with the
            // radar off there is nothing.
            return SetDraw::Normal;
        };
        let set = if starting { 1 } else { 3 };
        if self.radar_set != set {
            self.radar.start();
        }
        self.radar_set = set;
        let (from, to) = corner_records(rect);
        match self
            .radar
            .step_straight(!starting, from, to, inputs.frame_ticks)
        {
            Some(edges) => SetDraw::At(edges),
            // Once it ends: the normal frame going up, nothing going down.
            None if starting => SetDraw::Normal,
            None => SetDraw::Hidden,
        }
    }

    /// `0x1003F2B7` and `0x1003F3E6` for a pane; `0x10066734` and
    /// `0x1006682F` for the target pane.
    fn pane_frame(
        &mut self,
        inputs: &SetInputs,
        index: usize,
        element: usize,
        starting: bool,
    ) -> SetDraw {
        let restart = if starting {
            self.last[index] != power::STARTING
        } else {
            !matches!(
                self.last[index],
                power::OFF | power::SHUTDOWN | power::DESTROYED
            )
        };
        let (transition, (from, to)) = if element == TARGET_PANE {
            if !inputs.target_display {
                return SetDraw::Hidden;
            }
            (&mut self.target, corner_records(inputs.target_pane))
        } else {
            if matches!(inputs.pane_modes[index], 0..=2) {
                return SetDraw::Hidden;
            }
            if !SHARED_LINK.contains(&element) {
                self.last[index] = inputs.state;
                return SetDraw::Hidden;
            }
            (&mut self.shared, SHARED_PANE_RECORDS)
        };
        if restart {
            transition.start();
        }
        let out = transition.step_two_stage(!starting, from, to, inputs.frame_ticks);
        self.last[index] = inputs.state;
        match out {
            // The shared records are all zero: a pane drawn into a point at
            // the corner, which shows nothing.
            Some(_) if element != TARGET_PANE => SetDraw::Hidden,
            Some(edges) => SetDraw::At(edges),
            None if starting => SetDraw::Normal,
            None => SetDraw::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixed-point helpers as the original computes them.
    #[test]
    fn the_fixed_point_helpers_round_as_compiled() {
        assert_eq!(fixmul(0x8000, 101), 51, "half of 101, rounded up on bit 15");
        assert_eq!(fixmul(0x599a, 319), 112);
        assert_eq!(fixmul(0xa666, 319), 207);
        assert_eq!(fixdiv(181, 181), 0x10000);
        assert_eq!(fixdiv(90, 181), 0x7f4a, "truncated");
    }

    /// **The map's two lines** at 640×480: the document's figures.
    #[test]
    fn the_map_records_are_centred_lines_one_pixel_high() {
        let (from, to) = map_records(640, 480);
        assert_eq!(from, Edges::new(271, 238, 366, 238));
        assert_eq!(to, Edges::new(159, 238, 478, 238));
    }

    /// A straight transition: the start on the first frame, a lerp, the end
    /// once, then nothing.
    #[test]
    fn a_straight_transition_runs_once_to_its_end() {
        let mut transition = Transition::new(100);
        let (from, to) = (Edges::new(50, 50, 50, 50), Edges::new(0, 0, 100, 100));
        assert_eq!(
            transition.step_straight(false, from, to, 10),
            None,
            "not started"
        );
        transition.start();
        assert_eq!(transition.step_straight(false, from, to, 10), Some(from));
        assert_eq!(
            transition.step_straight(false, from, to, 50),
            Some(Edges::new(25, 25, 75, 75))
        );
        assert_eq!(transition.step_straight(false, from, to, 50), Some(to));
        assert_eq!(transition.step_straight(false, from, to, 50), None);
    }

    /// **Two stages**: across first and then down going forward, down first
    /// and then across going back.
    #[test]
    fn a_two_stage_transition_opens_across_then_down() {
        let (from, to) = (Edges::new(50, 40, 50, 40), Edges::new(0, 0, 100, 80));
        let mut opening = Transition::new(100);
        opening.start();
        opening.step_two_stage(false, from, to, 0);
        let quarter = opening.step_two_stage(false, from, to, 25).unwrap();
        assert_eq!(quarter, Edges::new(25, 40, 75, 40), "a line widening");
        let three_quarters = opening.step_two_stage(false, from, to, 50).unwrap();
        assert_eq!(three_quarters, Edges::new(0, 20, 100, 60), "opening down");

        let mut closing = Transition::new(100);
        closing.start();
        assert_eq!(closing.step_two_stage(true, from, to, 0), Some(to));
        let quarter = closing.step_two_stage(true, from, to, 25).unwrap();
        assert_eq!(quarter, Edges::new(0, 20, 100, 60), "closing down first");
    }

    /// **A shared transition is advanced by each of its callers**: two panes
    /// finish it in half the time.
    #[test]
    fn two_panes_share_one_clock() {
        let mut sets = DrawSets::default();
        let mut modes = mercs_render::hud::PANE_OPENING_MODES;
        modes[0] = 1; // the wireframe, which the start-up leaves blank
        let inputs = |now| SetInputs {
            state: power::STARTING,
            frame_ticks: 10,
            now,
            radar_mode: 1,
            radar: Some(Edges::new(12, 9, 166, 163)),
            pane_modes: modes,
            target_pane: Edges::new(20, 349, 122, 431),
            target_display: true,
        };
        let mut hidden_frames = 0;
        for frame in 0..40 {
            let out = sets.frame(&inputs(frame * 10));
            // Pane 22 (index 2) runs the shared transition.
            if out.panes[2] == SetDraw::Hidden {
                hidden_frames += 1;
            } else {
                assert_eq!(out.panes[2], SetDraw::Normal);
            }
            assert_eq!(out.panes[0], SetDraw::Hidden, "mode 1 draws nothing");
            assert_eq!(out.panes[5], SetDraw::Hidden, "32 has no link");
        }
        // Both start it on the first frame; from the second each adds its ten
        // ticks, so pane 22, which calls first, reaches 190 on the eleventh
        // and takes the end there — still drawn into the zero record — and
        // pane 26 finds it stopped. Eleven frames, half a second's worth of
        // a transition authored as one.
        assert_eq!(hidden_frames, 11);
    }

    /// The start-up's radar grows at the corner for a second and then draws
    /// in place; the shutdown's shrinks and then draws nothing.
    #[test]
    fn the_radar_grows_at_the_corner_and_shrinks_away() {
        let mut sets = DrawSets::default();
        let radar = Edges::new(12, 9, 166, 163);
        let inputs = |state, now| SetInputs {
            state,
            frame_ticks: 60,
            now,
            radar_mode: 1,
            radar: Some(radar),
            pane_modes: mercs_render::hud::PANE_OPENING_MODES,
            target_pane: Edges::new(20, 349, 122, 431),
            target_display: true,
        };
        let first = sets.frame(&inputs(power::STARTING, 0));
        assert_eq!(first.radar, SetDraw::At(Edges::new(77, 77, 77, 77)));
        let mut last = first.radar;
        for now in 1..6 {
            last = sets.frame(&inputs(power::STARTING, now * 60)).radar;
        }
        assert_eq!(last, SetDraw::Normal, "in place once it has grown");
        sets.frame(&inputs(power::RUNNING, 400));
        let down = sets.frame(&inputs(power::SHUTDOWN, 460));
        assert_eq!(down.radar, SetDraw::At(Edges::new(0, 0, 154, 154)));
        assert!(down.panes.iter().all(|pane| *pane != SetDraw::Normal));
        let mut last = down.radar;
        for now in 1..6 {
            last = sets.frame(&inputs(power::SHUTDOWN, 460 + now * 60)).radar;
        }
        assert_eq!(last, SetDraw::Hidden);
    }

    /// The weapon labels appear by their element's period.
    #[test]
    fn the_weapon_labels_appear_by_period() {
        let mut sets = DrawSets::default();
        let inputs = SetInputs {
            state: power::STARTING,
            frame_ticks: 1,
            now: 700,
            radar_mode: 0,
            radar: None,
            pane_modes: mercs_render::hud::PANE_OPENING_MODES,
            target_pane: Edges::new(20, 349, 122, 431),
            target_display: true,
        };
        let frame = sets.frame(&inputs);
        assert_eq!(
            frame.weapon_labels,
            [
                true, true, true, true, true, true, false, false, false, false, false, true, false,
                false
            ]
        );
    }

    /// The damaged map: quiet, then static lines between the two records,
    /// then quiet again.
    #[test]
    fn the_damaged_map_alternates_quiet_and_static() {
        let records = map_records(640, 480);
        let mut map = DamagedMap::default();
        let mut draws = [100, 50, 7, 300].into_iter().cycle();
        let mut rand = move |n: i32| draws.next().unwrap() % n;
        assert_eq!(
            map.frame(0, 10, false, records, &mut rand),
            MapFrame::Normal
        );
        assert_eq!(
            map.frame(90, 10, false, records, &mut rand),
            MapFrame::Normal
        );
        // The quiet stretch (100) ends and the static runs to 150.
        let MapFrame::Static(first) = map.frame(100, 10, false, records, &mut rand) else {
            panic!("static");
        };
        assert_eq!(first, records.1, "the first static frame is the wide line");
        let MapFrame::Static(line) = map.frame(105, 10, false, records, &mut rand) else {
            panic!("static");
        };
        assert_eq!((line.top, line.bottom), (238, 238));
        assert!(line.left >= records.1.left && line.right <= records.1.right);
        assert!(line.left <= records.0.left && line.right >= records.0.right);
        assert_eq!(
            map.frame(200, 10, true, records, &mut rand),
            MapFrame::Normal,
            "the main menu shows the map undamaged"
        );
    }
}
