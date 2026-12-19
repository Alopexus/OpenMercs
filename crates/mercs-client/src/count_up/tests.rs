//! The count against its clock: the figures at each moment, and the record a
//! toolkit context keeps of the debrief counting.

use super::*;

/// The shell's grouping in threes, as the screens write a figure.
fn grouped(value: i32) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if value < 0 { format!("− {out}") } else { out }
}

/// Moments a twentieth of a second apart, through the count and past it.
fn moments() -> impl Iterator<Item = f64> {
    (0..=60).map(|i| f64::from(i) * 0.05)
}

/// **The reward counts, waits half a second, then the total counts**: at
/// the start the reward is nothing and the total its old figure; partway
/// through the reward's count the total still shows its old figure; the
/// reward arrives at [`REWARD_SECONDS`] and holds through the pause, the
/// total unmoved; the total is between its two figures partway through its
/// own count and on its new one at the end.
#[test]
fn the_reward_counts_then_waits_then_the_total() {
    let (pay, before, after) = (300_000, 1_000_000, 1_257_500);
    let start = Moment::at(0.0);
    assert_eq!((start.reward(pay), start.total(before, after)), (0, before));
    let mid_reward = Moment::at(REWARD_SECONDS * 0.5);
    let shown = mid_reward.reward(pay);
    assert!(0 < shown && shown < pay, "partway the reward is {shown}");
    assert_eq!(
        mid_reward.total(before, after),
        before,
        "the total waits for the reward"
    );
    let pause = Moment::at(REWARD_SECONDS + PAUSE_SECONDS * 0.5);
    assert_eq!(pause.reward(pay), pay, "the reward has arrived");
    assert_eq!(pause.total(before, after), before, "the pause");
    let edge = Moment::at(REWARD_SECONDS + PAUSE_SECONDS);
    assert_eq!(
        edge.total(before, after),
        before,
        "the pause lasts its half second"
    );
    let mid_total = Moment::at(REWARD_SECONDS + PAUSE_SECONDS + TOTAL_SECONDS * 0.5);
    let total = mid_total.total(before, after);
    assert!(
        before < total && total < after,
        "partway the total is {total}"
    );
    assert!(!mid_total.finished());
    let end = Moment::at(SECONDS);
    assert_eq!((end.reward(pay), end.total(before, after)), (pay, after));
    assert!(end.finished());
    assert!(!start.finished());
    // Never past its figure, and never backwards.
    let mut last = (0, before);
    for t in moments() {
        let now = Moment::at(t);
        let shown = (now.reward(pay), now.total(before, after));
        assert!(shown.0 >= last.0 && shown.0 <= pay, "{t}: {shown:?}");
        assert!(shown.1 >= last.1 && shown.1 <= after, "{t}: {shown:?}");
        last = shown;
    }
    assert_eq!(Moment::FINISHED.total(before, after), after);
}

/// **A net loss counts down**: the total falls from what it was to what it
/// is, never below it; a reward of nothing stays nothing; and a reward that
/// is a charge counts down from nothing.
#[test]
fn a_net_loss_counts_down() {
    let (before, after) = (1_000_000, 957_500);
    let mut last = before;
    let mut moved = false;
    for t in moments() {
        let now = Moment::at(t);
        assert_eq!(now.reward(0), 0, "{t}: a mission that paid nothing");
        let total = now.total(before, after);
        assert!(total <= last && total >= after, "{t}: {total}");
        moved |= total != before && total != after;
        last = total;
    }
    assert!(moved, "it counts, not jumps");
    assert_eq!(last, after);
    // Into the red.
    let mid = Moment::at(REWARD_SECONDS + PAUSE_SECONDS + TOTAL_SECONDS * 0.5);
    let shown = mid.total(20_000, -30_000);
    assert!(-30_000 < shown && shown < 20_000, "{shown}");
    let charge = Moment::at(REWARD_SECONDS * 0.5).reward(-50_000);
    assert!(-50_000 < charge && charge < 0, "{charge}");
}

/// **Each count lasts about a second whatever its size** and ends exactly
/// on its figure.
#[test]
fn each_count_takes_its_time_whatever_its_size() {
    for pay in [7, 1_250, 450_000, 9_999_999] {
        assert_ne!(Moment::at(REWARD_SECONDS * 0.9).reward(pay), 0);
        assert_eq!(Moment::at(REWARD_SECONDS).reward(pay), pay, "{pay}");
        let almost = Moment::at(REWARD_SECONDS * 0.8).reward(pay);
        assert!(almost <= pay, "{pay}: {almost}");
        if pay >= 1_250 {
            assert!(almost < pay, "{pay}: settles only at the end");
        }
    }
}

/// **A counting figure keeps its place**: its text is as wide as the
/// figure it counts to, its digits grouped in threes, and the figure
/// counted to is written exactly as today.
#[test]
fn a_counting_figure_keeps_its_place() {
    let last = 1_257_500;
    let partway = figure(31_250, last, grouped);
    assert_eq!(partway, "   31,250");
    assert_eq!(partway.chars().count(), grouped(last).chars().count());
    assert_eq!(figure(0, last, grouped).chars().count(), 9);
    assert_eq!(figure(last, last, grouped), "1,257,500");
    assert_eq!(figure(-5, -42_500, grouped), "     − 5");
    assert_eq!(figure(-42_500, -42_500, grouped), grouped(-42_500));
}

fn fresh() -> egui::Context {
    egui::Context::default()
}

/// One pass at `time` with `events`, the debrief drawn when `drawn`:
/// the moment it stood at.
fn pass(context: &egui::Context, time: f64, events: Vec<egui::Event>, drawn: bool) -> Moment {
    let mut moment = None;
    let _ = context.run(
        egui::RawInput {
            time: Some(time),
            events,
            ..egui::RawInput::default()
        },
        |context| {
            if drawn {
                moment = Some(debrief(context, false, egui::Id::new("a debrief")));
            }
        },
    );
    moment.unwrap_or(Moment::FINISHED)
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    }
}

/// **By the clock, not by passes**: twenty passes at one instant move the
/// count no further than one; the moment is the time since the debrief
/// first drew; and the test's clock stands in for the input's.
#[test]
fn the_clock_not_the_passes_moves_it() {
    let context = fresh();
    pass(&context, 40.0, Vec::new(), true);
    let once = pass(&context, 40.5, Vec::new(), true);
    let mut again = once;
    for _ in 0..20 {
        again = pass(&context, 40.5, Vec::new(), true);
    }
    assert_eq!(once, again);
    assert_eq!(once, Moment::at(0.5));
    assert!(counting(&context));
    let end = pass(&context, 40.0 + SECONDS, Vec::new(), true);
    assert!(end.finished());
    assert!(!counting(&context), "counted to the end");
    // The test's clock.
    let context = fresh();
    context.data_mut(|d| d.insert_temp(egui::Id::new(crate::write_in::CLOCK), 3.0_f64));
    pass(&context, 0.0, Vec::new(), true);
    let held = pass(&context, 100.0, Vec::new(), true);
    assert_eq!(held, Moment::at(0.0));
}

/// **Any press finishes both counts at once**: a key (a pad's buttons
/// arrive as keys), a pointer's button, the wheel or a finger; a pointer
/// moving does not.
#[test]
fn a_press_finishes_both_counts() {
    let at = egui::pos2(10.0, 10.0);
    let presses = [
        key(egui::Key::Enter),
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        },
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -1.0),
            modifiers: egui::Modifiers::default(),
        },
        egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Start,
            pos: at,
            force: None,
        },
    ];
    for press in presses {
        let context = fresh();
        pass(&context, 1.0, Vec::new(), true);
        assert!(!pass(&context, 1.2, Vec::new(), true).finished());
        let pressed = pass(&context, 1.25, vec![press.clone()], true);
        assert!(pressed.finished(), "{press:?} finishes it on its pass");
        assert!(!counting(&context));
        assert!(
            pass(&context, 1.3, Vec::new(), true).finished(),
            "{press:?}"
        );
    }
    let context = fresh();
    pass(&context, 1.0, Vec::new(), true);
    let hover = pass(&context, 1.1, vec![egui::Event::PointerMoved(at)], true);
    assert!(!hover.finished(), "a hover leaves it counting");
}

/// **Shown again, it is finished**: a pass that draws anything else ends
/// the visit, and the same debrief drawn after it shows its figures; a new
/// debrief counts.
#[test]
fn coming_back_shows_it_finished() {
    let context = fresh();
    pass(&context, 1.0, Vec::new(), true);
    assert!(!pass(&context, 1.1, Vec::new(), true).finished());
    pass(&context, 1.2, Vec::new(), false);
    assert!(
        pass(&context, 1.3, Vec::new(), true).finished(),
        "came back"
    );
    assert!(!counting(&context));
    let mut next = None;
    let _ = context.run(
        egui::RawInput {
            time: Some(1.4),
            ..egui::RawInput::default()
        },
        |context| next = Some(debrief(context, false, egui::Id::new("the next debrief"))),
    );
    assert_eq!(next, Some(Moment::at(0.0)), "a new debrief counts");
}

/// **Held still**: a screen's picture shows the figures finished and
/// records nothing; the review's lever holds a moment and records nothing.
#[test]
fn a_still_is_finished_and_a_held_moment_records_nothing() {
    let context = fresh();
    for time in [0.0, 0.01] {
        let mut moment = None;
        let _ = context.run(
            egui::RawInput {
                time: Some(time),
                ..egui::RawInput::default()
            },
            |context| moment = Some(debrief(context, true, egui::Id::new("a debrief"))),
        );
        assert_eq!(moment, Some(Moment::FINISHED));
    }
    assert!(!counting(&context));
    let context = fresh();
    context.data_mut(|d| d.insert_temp(egui::Id::new(HELD), 1.25_f64));
    assert_eq!(pass(&context, 9.0, Vec::new(), true), Moment::at(1.25));
    assert!(!counting(&context), "a held moment records nothing");
}
