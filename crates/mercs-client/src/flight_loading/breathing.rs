//! **The desktop answered while a flight is assembled** (Linux, ADR 0315).
//!
//! A flight is built between two runs of the window's event loop: the shell's
//! run ends, the mission is assembled and the device filled on the window's
//! thread, and the flight's run begins. For those seconds nothing read the
//! display connection, so a Wayland desktop (or an X11 window manager with
//! `_NET_WM_PING`) found the game silent and offered to close it.
//!
//! A [`Breathing`] lease lends the event loop to [`breathe`] for the load.
//! The load calls `breathe` at each stage and inside its long loops; once
//! [`EVERY`] has passed since the last turn, `breathe` turns winit's own
//! loop once (`run_app_on_demand` with a handler that exits after its first
//! poll), on this thread, so winit reads the connection and answers the
//! desktop itself, exactly as on every other screen. Nothing else reads the
//! connection, nothing runs on another thread, and the mission is assembled
//! by the same code in the same order.
//!
//! What arrives during a turn is not the shell's or the flight's: input,
//! redraw requests and the rest are dropped. The last focus and modifiers,
//! a resize and a close request are held ([`Held`]) and handed to the flight
//! at its first turn ([`take_held`]).
use std::{
    cell::RefCell,
    marker::PhantomData,
    panic::Location,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{Modifiers, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::run_on_demand::EventLoopExtRunOnDemand,
    window::WindowId,
};

/// How long the load may keep the window's thread from its loop before a
/// turn: a tenth of a second, well inside the desktop's five.
pub(crate) const EVERY: Duration = Duration::from_millis(100);

/// What a turn during a load keeps for the flight: the window's state as it
/// last was, and whether the player asked to close it.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Held {
    focused: Option<bool>,
    modifiers: Option<Modifiers>,
    resized: bool,
    close: bool,
}

impl Held {
    /// A window event that came during a load: kept if it is the window's
    /// state or a close, dropped otherwise (keys, clicks, the pointer, the
    /// wheel, touch, redraw requests, files, the IME and the rest).
    pub(crate) fn keep(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::Focused(focused) => self.focused = Some(focused),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = Some(modifiers),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resized = true,
            WindowEvent::CloseRequested => self.close = true,
            _ => {}
        }
    }

    /// The held events for the flight, in the order it should read them:
    /// the focus, the modifiers, the window's size now, then a close.
    pub(crate) fn events(self, size: PhysicalSize<u32>) -> Vec<WindowEvent> {
        let mut events = Vec::new();
        if let Some(focused) = self.focused {
            events.push(WindowEvent::Focused(focused));
        }
        if let Some(modifiers) = self.modifiers {
            events.push(WindowEvent::ModifiersChanged(modifiers));
        }
        if self.resized {
            events.push(WindowEvent::Resized(size));
        }
        if self.close {
            events.push(WindowEvent::CloseRequested);
        }
        events
    }
}

/// One turn of the loop: the first iteration (`Init`) and one poll, which
/// reads the connection, then out. The loop's own control flow is put back.
struct OneTurn<'h> {
    held: &'h mut Held,
    flow: Option<ControlFlow>,
    waits: u8,
}

impl ApplicationHandler for OneTurn<'_> {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if cause == StartCause::Init {
            self.flow = Some(event_loop.control_flow());
            event_loop.set_control_flow(ControlFlow::Poll);
        }
    }

    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        self.held.keep(event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.waits += 1;
        if self.waits >= 2 {
            if let Some(flow) = self.flow.take() {
                event_loop.set_control_flow(flow);
            }
            event_loop.exit();
        }
    }
}

type Turn = Box<dyn FnMut(&mut Held)>;

/// Where in the code a stay began or ended: a call of [`breathe`], a
/// stage's change, the lease's start; `None` for the lease's end.
type Place = Option<&'static Location<'static>>;

/// The lent loop and the load's account.
struct Lent {
    turn: Turn,
    every: Duration,
    began: Instant,
    last: Instant,
    /// Where the last turn was taken.
    last_at: Place,
    turns: u32,
    stage: usize,
    longest: [Duration; STAGES],
    /// The longest stay of all, and where it began and ended.
    worst: (Duration, Place, Place),
}

impl Lent {
    /// A stay of `stay` that ends at `at`, counted in the stage it ends in.
    fn stayed(&mut self, stay: Duration, at: Place) {
        let stage = self.stage;
        self.longest[stage] = self.longest[stage].max(stay);
        if stay > self.worst.0 {
            self.worst = (stay, self.last_at, at);
        }
    }

    /// **The load's account in one line**: how often the loop turned, the
    /// longest stay away from it by stage, and where in the code the longest
    /// of all began and ended.
    fn account(&self) -> String {
        let place = |at: Place| {
            at.map_or_else(
                || "the lease's end".to_owned(),
                |at| {
                    let file = at.file().rsplit(['/', '\\']).next().unwrap_or(at.file());
                    format!("{file}:{}", at.line())
                },
            )
        };
        format!(
            "loading: the window's loop turned {} times in {:.1} s, the longest stay away {:.0} ms ({}), from {} to {}; every {:.0} ms",
            self.turns,
            self.began.elapsed().as_secs_f64(),
            self.worst.0.as_secs_f64() * 1e3,
            STAGE_NAMES
                .iter()
                .zip(self.longest)
                .map(|(name, stay)| format!("{name} {:.0}", stay.as_secs_f64() * 1e3))
                .collect::<Vec<_>>()
                .join(", "),
            place(self.worst.1),
            place(self.worst.2),
            self.every.as_secs_f64() * 1e3
        )
    }
}

/// The stays are counted by the stage they ended in: the build's three, and
/// the device's fill.
const STAGES: usize = 4;
const STAGE_NAMES: [&str; STAGES] = ["Mission", "Terrain", "Mechs", "Renderer"];

thread_local! {
    static LENT: RefCell<Option<Lent>> = const { RefCell::new(None) };
    static HELD: RefCell<Held> = RefCell::new(Held::default());
}

/// **A load's lease on the event loop.** While it stands, [`breathe`] may
/// turn the loop; it borrows the loop, so nothing else runs it meanwhile.
/// Dropping it ends the lease and prints the load's account.
pub(crate) struct Breathing<'a> {
    _loop: PhantomData<&'a mut EventLoop<()>>,
}

impl<'a> Breathing<'a> {
    #[track_caller]
    pub(crate) fn new(event_loop: &'a mut EventLoop<()>) -> Self {
        let event_loop: *mut EventLoop<()> = event_loop;
        Self::with_turn(
            Box::new(move |held: &mut Held| {
                // SAFETY: the lease holds the loop's `&'a mut` for as long as
                // this turn can be called (`Drop` takes the turn away), so no
                // other reference to the loop is used meanwhile. A turn runs on
                // the thread that lent the loop, outside any of its callbacks:
                // the lease is taken out of `LENT` while it turns, so a call
                // from inside the turn does nothing.
                let event_loop = unsafe { &mut *event_loop };
                let mut turn = OneTurn {
                    held,
                    flow: None,
                    waits: 0,
                };
                if let Err(error) = event_loop.run_app_on_demand(&mut turn) {
                    eprintln!("loading: the event loop would not turn ({error})");
                }
            }),
            EVERY,
        )
    }

    /// A lease whose turn is `turn`, taken once at the start (whatever kept
    /// the loop waiting before the lease ends there) and then once `every`
    /// has passed: the real loop's in [`Breathing::new`], a counter in the
    /// tests.
    #[track_caller]
    fn with_turn(turn: Turn, every: Duration) -> Self {
        let now = Instant::now();
        HELD.with(|held| *held.borrow_mut() = Held::default());
        LENT.with(|lent| {
            *lent.borrow_mut() = Some(Lent {
                turn,
                every,
                began: now,
                last: now,
                last_at: Some(Location::caller()),
                turns: 0,
                stage: 0,
                longest: [Duration::ZERO; STAGES],
                worst: (Duration::ZERO, None, None),
            });
        });
        turn_if(true, Location::caller());
        Self { _loop: PhantomData }
    }

    /// End the lease where the load ends, before the scope that took it
    /// does: dropping it gives the loop back and prints the load's account.
    /// A named end, because the lease of every other platform is an empty
    /// value with nothing to drop.
    pub(crate) fn end(self) {}
}

impl Drop for Breathing<'_> {
    fn drop(&mut self) {
        let Some(mut lent) = LENT.with(|lent| lent.borrow_mut().take()) else {
            return;
        };
        let stay = lent.last.elapsed();
        lent.stayed(stay, None);
        let account = lent.account();
        println!("{account}");
        // In the game's own log too, where a game the launcher started
        // keeps it (its console is not kept).
        crate::reporting::note_loading(&account);
    }
}

/// Whether a load holds a lease on this thread.
pub(crate) fn lent() -> bool {
    LENT.with(|lent| lent.borrow().is_some())
}

/// **Turn the loop if the load has kept it waiting** [`EVERY`]: nothing
/// without a lease, on another thread, or inside a turn.
#[track_caller]
pub(crate) fn breathe() {
    turn_if(false, Location::caller());
}

/// A turn if the lease's time is up, or `now`; `at` is the caller's place.
fn turn_if(now: bool, at: &'static Location<'static>) {
    let Some(mut lent) = LENT.with(|lent| lent.borrow_mut().take()) else {
        return;
    };
    let stay = lent.last.elapsed();
    if now || stay >= lent.every {
        lent.stayed(stay, Some(at));
        HELD.with(|held| (lent.turn)(&mut held.borrow_mut()));
        lent.turns += 1;
        lent.last = Instant::now();
        lent.last_at = Some(at);
    }
    LENT.with(|slot| *slot.borrow_mut() = Some(lent));
}

/// The load moved on to `stage` (0 to 3, [`super::Stage`]'s order): the
/// stays that follow are counted there.
pub(crate) fn at_stage(stage: usize) {
    LENT.with(|lent| {
        if let Some(lent) = lent.borrow_mut().as_mut() {
            lent.stage = stage.min(STAGES - 1);
        }
    });
}

/// What the turns held for the flight, taken once.
pub(crate) fn take_held() -> Held {
    HELD.with(|held| std::mem::take(&mut *held.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    fn counting(every: Duration) -> (Breathing<'static>, Rc<Cell<u32>>) {
        let turns = Rc::new(Cell::new(0));
        let counter = turns.clone();
        let lease = Breathing::with_turn(Box::new(move |_| counter.set(counter.get() + 1)), every);
        (lease, turns)
    }

    /// **The load yields at every stage** once its lease's time is up: the
    /// build's three stage changes are three turns of the loop.
    #[test]
    fn a_load_turns_the_loop_at_each_stage() {
        let (lease, turns) = counting(Duration::ZERO);
        assert_eq!(turns.get(), 1, "a lease turns the loop at once");
        crate::flight_loading::stage(crate::flight_loading::Stage::Terrain);
        crate::flight_loading::stage(crate::flight_loading::Stage::Mechs);
        crate::flight_loading::stage(crate::flight_loading::Stage::Renderer);
        assert_eq!(turns.get(), 4);
        drop(lease);
        assert!(!lent());
    }

    /// **Not more often than asked**, and never without a lease.
    #[test]
    fn a_turn_waits_for_its_time_and_its_lease() {
        crate::flight_loading::breathe();
        let (lease, turns) = counting(Duration::from_secs(3600));
        for _ in 0..1000 {
            crate::flight_loading::breathe();
        }
        assert_eq!(
            turns.get(),
            1,
            "the lease's own turn, then none: its time had not passed"
        );
        drop(lease);
        let (lease, turns) = counting(Duration::from_millis(5));
        std::thread::sleep(Duration::from_millis(6));
        crate::flight_loading::breathe();
        crate::flight_loading::breathe();
        assert_eq!(turns.get(), 2, "one turn, then the clock starts again");
        drop(lease);
        crate::flight_loading::breathe();
        assert_eq!(turns.get(), 2, "the lease is over");
    }

    /// **A turn inside a turn does nothing**: the lease is out of its slot
    /// while it turns.
    #[test]
    fn a_turn_does_not_turn_again_from_inside() {
        let turns = Rc::new(Cell::new(0));
        let counter = turns.clone();
        let lease = Breathing::with_turn(
            Box::new(move |_| {
                counter.set(counter.get() + 1);
                breathe();
            }),
            Duration::ZERO,
        );
        assert_eq!(turns.get(), 1);
        breathe();
        assert_eq!(turns.get(), 2, "the turn's own call did nothing");
        drop(lease);
    }

    /// **The account names where the longest stay was**: the call that
    /// began it and the call that ended it, by file and line.
    #[test]
    fn the_account_names_the_longest_stays_place() {
        let (lease, _) = counting(Duration::ZERO);
        let began = line!() + 1;
        crate::flight_loading::breathe();
        std::thread::sleep(Duration::from_millis(30));
        let ended = line!() + 1;
        crate::flight_loading::breathe();
        let account = LENT.with(|lent| lent.borrow().as_ref().map(Lent::account));
        let account = account.expect("a lease");
        assert!(
            account.contains(&format!(
                "from breathing.rs:{began} to breathing.rs:{ended}"
            )),
            "{account}"
        );
        assert!(
            account.starts_with("loading: the window's loop turned 3 times"),
            "{account}"
        );
        drop(lease);
    }

    fn pointer() -> winit::event::DeviceId {
        winit::event::DeviceId::dummy()
    }

    /// **Input during a load is dropped**; the window's state and a close
    /// are held for the flight, in the order it reads them.
    #[test]
    fn input_is_dropped_and_the_window_state_held() {
        use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase};
        let mut held = Held::default();
        held.keep(WindowEvent::MouseInput {
            device_id: pointer(),
            state: ElementState::Pressed,
            button: MouseButton::Left,
        });
        held.keep(WindowEvent::CursorMoved {
            device_id: pointer(),
            position: (10.0, 20.0).into(),
        });
        held.keep(WindowEvent::MouseWheel {
            device_id: pointer(),
            delta: MouseScrollDelta::LineDelta(0.0, 1.0),
            phase: TouchPhase::Moved,
        });
        held.keep(WindowEvent::RedrawRequested);
        assert_eq!(held, Held::default(), "nothing of the input is kept");
        assert!(held.events(PhysicalSize::new(1280, 720)).is_empty());

        let mut held = Held::default();
        held.keep(WindowEvent::Focused(false));
        held.keep(WindowEvent::CloseRequested);
        held.keep(WindowEvent::Resized(PhysicalSize::new(800, 600)));
        held.keep(WindowEvent::Focused(true));
        held.keep(WindowEvent::MouseInput {
            device_id: pointer(),
            state: ElementState::Released,
            button: MouseButton::Right,
        });
        let events = held.events(PhysicalSize::new(1024, 768));
        assert_eq!(
            events,
            vec![
                WindowEvent::Focused(true),
                WindowEvent::Resized(PhysicalSize::new(1024, 768)),
                WindowEvent::CloseRequested,
            ],
            "the last focus, the size as it is now, then the close"
        );
    }

    /// **A close during a load reaches the flight**: what the turns held is
    /// taken once, and a new lease starts with nothing held.
    #[test]
    fn a_close_during_a_load_is_handed_to_the_flight_once() {
        let (lease, _) = counting(Duration::ZERO);
        HELD.with(|held| held.borrow_mut().keep(WindowEvent::CloseRequested));
        drop(lease);
        let events = take_held().events(PhysicalSize::new(1, 1));
        assert_eq!(events, vec![WindowEvent::CloseRequested]);
        assert!(take_held().events(PhysicalSize::new(1, 1)).is_empty());
        HELD.with(|held| held.borrow_mut().keep(WindowEvent::CloseRequested));
        let (lease, _) = counting(Duration::ZERO);
        assert!(take_held().events(PhysicalSize::new(1, 1)).is_empty());
        drop(lease);
    }
}
