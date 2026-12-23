//! **The loading picture moves on macOS** (ADR 0315's amendment).
//!
//! The mission is assembled on the window's thread, which draws nothing
//! until it is done. On Windows the glint moves all the same because the
//! shell's device is handed to a thread that has nothing else to do
//! (`presenter`). On macOS that device is the flight's own
//! (`crate::handover`) and is wanted for the load, so nothing took its place
//! and the picture stood still.
//!
//! Here a thread is lent the window's surface alone
//! ([`crate::hardware::lent_surface`]) and shows the picture every
//! [`EVERY`], through the device's fill as well, until the flight takes the
//! surface back. A Metal layer's images may be asked for and shown from any
//! thread, and reach the display while the window's own thread is busy. What
//! belongs to that thread stays on it: the window, its events, and the
//! surface's making and sizing.
//!
//! One line a load says how it went, on the console and in the game's log
//! ([`Account`]). **`MERCS_LOADING_PICTURE=still`** leaves the picture as
//! the shell drew it, the control.

use super::{Stage, track};
use crate::hardware::{Hardware, lent_surface::LentSurface};
use mercs_render::raster::Framebuffer;
use std::{
    cell::RefCell,
    ops::Range,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
use winit::window::Window;

/// The lever: `still` leaves the picture as the shell drew it.
pub(crate) const LEVER: &str = "MERCS_LOADING_PICTURE";

/// The picture's pace, Windows' own.
const EVERY: Duration = Duration::from_millis(66);

/// How long the flight waits for its surface. The thread gives it back
/// between two pictures; one that does not is stuck in the driver, and the
/// flight makes another surface rather than wait for it.
const RETURN: Duration = Duration::from_secs(5);

/// The stages by name, in [`Stage`]'s order.
const STAGES: [&str; 4] = ["Mission", "Terrain", "Mechs", "Renderer"];

/// What a picture is shown on: the lent surface, or a test's counter.
pub(super) trait Screen: Send + 'static {
    fn show(&mut self, frame: &Framebuffer, rows: Range<usize>) -> Result<bool, String>;
}

impl Screen for LentSurface {
    fn show(&mut self, frame: &Framebuffer, rows: Range<usize>) -> Result<bool, String> {
        Self::show(self, frame, rows)
    }
}

/// **How often the picture was shown in a load**, by stage, how often the
/// surface had no image, and the longest wait between two shown. On macOS a
/// layer has three images at the most and gives one again only once the
/// display is done with it, so a count far above three says that the
/// pictures reached the display while the load held the window's thread.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Account {
    pub shown: [u32; STAGES.len()],
    pub missed: u32,
    pub longest: Duration,
    pub ran: Duration,
}

impl std::fmt::Display for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "loading: the picture was drawn {} times in {:.1} s (",
            self.shown.iter().sum::<u32>(),
            self.ran.as_secs_f64()
        )?;
        for (i, (name, shown)) in STAGES.iter().zip(self.shown).enumerate() {
            write!(f, "{}{name} {shown}", if i == 0 { "" } else { ", " })?;
        }
        write!(
            f,
            "), {} missed, the longest wait between two {:.0} ms",
            self.missed,
            self.longest.as_secs_f64() * 1e3
        )
    }
}

/// The thread that has the screen.
pub(super) struct Moving<S> {
    stages: mpsc::Sender<Stage>,
    back: mpsc::Receiver<(S, Account)>,
}

impl<S: Screen> Moving<S> {
    /// `frame` shown on `screen` from a thread of its own, its track moving.
    pub(super) fn start(mut screen: S, mut frame: Framebuffer) -> std::io::Result<Self> {
        let (stages, told) = mpsc::channel();
        let (give, back) = mpsc::channel();
        thread::Builder::new()
            .name("flight loading".into())
            .spawn(move || {
                let began = Instant::now();
                let mut last = began;
                let mut stage = Stage::Mission;
                let mut account = Account::default();
                let mut whole = Some(0..frame.height as usize);
                loop {
                    match told.recv_timeout(EVERY) {
                        Ok(next) => stage = next,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                    let moved = track(&mut frame, stage, began.elapsed().as_secs_f32());
                    match screen.show(&frame, whole.take().unwrap_or(moved)) {
                        Ok(true) => {
                            account.shown[stage as usize] += 1;
                            let now = Instant::now();
                            account.longest = account.longest.max(now - last);
                            last = now;
                        }
                        Ok(false) => account.missed += 1,
                        Err(error) => {
                            eprintln!("loading: the picture stands still ({error})");
                            // The surface is given back when it is asked for.
                            while told.recv().is_ok() {}
                            break;
                        }
                    }
                }
                account.ran = began.elapsed();
                let _ = give.send((screen, account));
            })?;
        Ok(Self { stages, back })
    }

    pub(super) fn stage(&self, next: Stage) {
        let _ = self.stages.send(next);
    }

    /// The screen back, and how the load went; `None` if the thread does
    /// not answer within `limit`.
    pub(super) fn finish(self, limit: Duration) -> Option<(S, Account)> {
        drop(self.stages);
        self.back.recv_timeout(limit).ok()
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Moving<LentSurface>>> = const { RefCell::new(None) };
}

/// **The shell is done and its device waits for the flight**
/// (`crate::handover`): its surface lent and the picture moving. Nothing
/// where no device waits, which is every platform but macOS.
pub(super) fn start(layer: &mut Framebuffer) {
    crate::handover::with_waiting(|_, device| {
        if std::env::var(LEVER).is_ok_and(|v| v.trim() == "still") {
            println!("loading: the picture stands still ({LEVER}=still)");
            return;
        }
        let Some(surface) = device.lend_surface((layer.width, layer.height)) else {
            return;
        };
        let frame = std::mem::replace(layer, Framebuffer::new(1, 1));
        match Moving::start(surface, frame) {
            Ok(moving) => ACTIVE.with(|active| *active.borrow_mut() = Some(moving)),
            Err(error) => eprintln!("loading: no thread for the picture ({error})"),
        }
    });
}

pub(super) fn stage(next: Stage) {
    ACTIVE.with(|active| {
        if let Some(moving) = active.borrow().as_ref() {
            moving.stage(next);
        }
    });
}

/// **The load is over: `device` has `window`'s surface again**, on the
/// window's thread. Nothing if none was lent.
pub(crate) fn finish(window: &Arc<Window>, device: &mut Hardware) {
    if !device.surface_suspended() || !crate::handover::enabled() {
        return;
    }
    let moving = ACTIVE.with(|active| active.borrow_mut().take());
    match moving.and_then(|moving| moving.finish(RETURN)) {
        Some((surface, account)) => {
            device.take_back(surface);
            println!("{account}");
            // In the game's own log too: a game the launcher started has
            // no console to read.
            crate::reporting::note_loading(&account.to_string());
        }
        None => {
            eprintln!("loading: the window's surface did not come back; another is made");
            if let Err(error) = device.resume_surface(Arc::clone(window)) {
                eprintln!("loading: no surface on the window ({error})");
            }
        }
    }
}

/// [`finish`] for a launch no flight took up (a scene that did not
/// assemble, a match that was refused): the device still waits.
pub(super) fn finish_waiting() {
    crate::handover::with_waiting(finish);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, atomic::AtomicBool, atomic::Ordering};

    type Shown = Arc<Mutex<Vec<(Vec<[u8; 4]>, Range<usize>)>>>;

    /// What was shown, picture by picture; refuses each while `shut`.
    struct Counter {
        shown: Shown,
        shut: Arc<AtomicBool>,
    }

    impl Screen for Counter {
        fn show(&mut self, frame: &Framebuffer, rows: Range<usize>) -> Result<bool, String> {
            if self.shut.load(Ordering::Relaxed) {
                return Err("shut".into());
            }
            let mut shown = self.shown.lock().unwrap();
            shown.push((frame.colour.clone(), rows));
            Ok(true)
        }
    }

    fn moving() -> (Moving<Counter>, Shown, Arc<AtomicBool>) {
        let (shown, shut) = (Shown::default(), Arc::new(AtomicBool::new(false)));
        let screen = Counter {
            shown: Arc::clone(&shown),
            shut: Arc::clone(&shut),
        };
        let mut frame = Framebuffer::new(320, 200);
        super::super::first(&mut frame);
        (Moving::start(screen, frame).unwrap(), shown, shut)
    }

    /// Wait, at most ten seconds, for `n` pictures.
    fn until(shown: &Shown, n: usize) {
        let began = Instant::now();
        while shown.lock().unwrap().len() < n {
            assert!(began.elapsed().as_secs() < 10, "the picture stood still");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// **The picture moves while the load holds the window's thread**: this
    /// one is held and calls nothing, and the glint goes on, in the stage
    /// last named; the first picture is uploaded whole and the rest by the
    /// track's rows. The screen comes back at the end, with the count.
    #[test]
    fn the_picture_moves_while_the_load_holds_the_windows_thread() {
        let (moving, shown, _) = moving();
        until(&shown, 4);
        moving.stage(Stage::Renderer);
        let so_far = shown.lock().unwrap().len();
        until(&shown, so_far + 4);
        let (screen, account) = moving.finish(RETURN).expect("the screen comes back");
        assert!(Arc::ptr_eq(&screen.shown, &shown));
        let shown = shown.lock().unwrap();
        assert!(
            shown.windows(2).all(|pair| pair[0].0 != pair[1].0),
            "each picture differs from the last"
        );
        assert_eq!(shown[0].1, 0..200, "the first is whole");
        let track = 169..171;
        assert!(shown[1..].iter().all(|(_, rows)| *rows == track));
        assert_eq!(account.shown.iter().sum::<u32>() as usize, shown.len());
        assert!(account.shown[Stage::Mission as usize] >= 4);
        assert!(account.shown[Stage::Renderer as usize] >= 3);
        assert_eq!(account.missed, 0);
        assert!(account.longest >= Duration::from_millis(1) && account.longest <= account.ran);
    }

    /// **A real window's surface, lent while this thread fills the device**
    /// and holds the window's events: the pictures reach the window all the
    /// same, the device shows nothing meanwhile, and shows again once it
    /// has the surface back. The window is never seen. (Windows, where a
    /// test may make a window off the process's first thread; the code
    /// under test is every platform's.)
    #[cfg(windows)]
    #[test]
    #[ignore = "makes a hidden window and needs a GPU"]
    fn a_windows_surface_is_lent_while_its_device_is_filled() {
        use winit::platform::windows::EventLoopBuilderExtWindows as _;
        let (_done, wait) = mpsc::channel::<()>();
        thread::spawn(move || {
            if wait.recv_timeout(Duration::from_secs(120)) == Err(mpsc::RecvTimeoutError::Timeout) {
                eprintln!("the lent surface's test: no result in 120 s; aborting");
                std::process::abort();
            }
        });
        let event_loop = winit::event_loop::EventLoop::builder()
            .with_any_thread(true)
            .build()
            .unwrap();
        #[allow(deprecated)] // one window, no run of the loop
        let window = event_loop
            .create_window(
                Window::default_attributes()
                    .with_visible(false)
                    .with_inner_size(winit::dpi::PhysicalSize::new(640, 360)),
            )
            .unwrap();
        let window = Arc::new(window);
        // A picture of another size than the window's, as a Retina
        // display's is.
        let mut frame = Framebuffer::new(320, 180);
        super::super::first(&mut frame);
        let mut device = Hardware::open(Arc::clone(&window), 320, 180).unwrap();
        assert!(device.show(&frame).unwrap());
        let surface = device.lend_surface((320, 180)).unwrap();
        assert!(device.surface_suspended());
        assert!(device.lend_surface((320, 180)).is_none(), "lent once");
        let moving = Moving::start(surface, frame.clone()).unwrap();
        let began = Instant::now();
        let mut fills = 0;
        while began.elapsed() < Duration::from_secs(2) {
            device.resize_frame(320 + fills % 2, 180);
            device.settle().unwrap();
            fills += 1;
        }
        device.resize_frame(320, 180);
        assert!(!device.show(&frame).unwrap(), "nothing without a surface");
        let (surface, account) = moving.finish(RETURN).expect("the surface comes back");
        println!("{account}; {fills} fills of the device meanwhile");
        assert!(account.shown.iter().sum::<u32>() >= 10, "{account}");
        device.take_back(surface);
        assert!(!device.surface_suspended());
        assert!(device.show(&frame).unwrap(), "the device shows again");
    }

    /// A surface that fails is still given back: the flight needs it.
    #[test]
    fn a_picture_that_cannot_be_drawn_still_gives_the_screen_back() {
        let (moving, shown, shut) = moving();
        until(&shown, 1);
        shut.store(true, Ordering::Relaxed);
        thread::sleep(EVERY * 2);
        moving.stage(Stage::Mechs);
        let (_, account) = moving.finish(RETURN).expect("the screen comes back");
        assert_eq!(account.shown[Stage::Mechs as usize], 0);
    }

    /// The line a tester's log is read for.
    #[test]
    fn the_account_says_how_the_load_went() {
        let account = Account {
            shown: [30, 41, 22, 50],
            missed: 1,
            longest: Duration::from_millis(71),
            ran: Duration::from_millis(9_540),
        };
        assert_eq!(
            account.to_string(),
            "loading: the picture was drawn 143 times in 9.5 s (Mission 30, Terrain 41, Mechs 22, Renderer 50), 1 missed, the longest wait between two 71 ms"
        );
    }
}
