//! OpenMercs: the compositor's "are you alive" answered while the event
//! loop's thread is busy loading.
//!
//! A compositor pings a window's client (`xdg_wm_base.ping`) and offers to
//! end it as "not responding" when no pong comes back within a few seconds.
//! Unpatched, the pong is sent by the event loop's thread, so a program that
//! spends ten seconds on that thread loading is taken for dead.
//!
//! Here the shell global sits on an event queue of its own. The event
//! loop's thread dispatches that queue as it turns, which is the unpatched
//! behaviour. While the program has said it is busy ([`busy_for`]) a second
//! thread reads the connection and answers instead. A program that has
//! stopped without saying so is still found out: outside a lease nothing but
//! the event loop's thread answers.

use std::os::unix::io::AsFd;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use calloop::ping::Ping;
use rustix::event::{PollFd, PollFlags};
use sctk::globals::GlobalData;
use sctk::reexports::client::{Connection, Dispatch, EventQueue, QueueHandle};
use sctk::reexports::protocols::xdg::decoration::zv1::client::zxdg_decoration_manager_v1::{
    self, ZxdgDecorationManagerV1,
};
use sctk::reexports::protocols::xdg::shell::client::xdg_wm_base::{self, XdgWmBase};
use tracing::warn;

/// What the shell global's queue is dispatched with: by the event loop's
/// thread, which answers, or by the second thread, which answers only
/// during a lease and otherwise leaves the ping to the event loop.
pub struct Alive {
    /// `None` on the event loop's thread; the second thread's way to wake it.
    awakener: Option<Ping>,
}

struct Watch {
    queue: Mutex<EventQueue<Alive>>,
    shell: XdgWmBase,
    connection: Connection,
}

static WATCH: OnceLock<Watch> = OnceLock::new();
static EPOCH: OnceLock<Instant> = OnceLock::new();
/// Milliseconds after [`EPOCH`] at which the lease runs out; 0 for none.
static BUSY_UNTIL: AtomicU64 = AtomicU64::new(0);
/// Pings answered by the second thread since the lease began.
static ANSWERED: AtomicU32 = AtomicU32::new(0);
/// Pings that arrived outside a lease on the second thread, left for the
/// event loop's thread. The lock also orders a ping against a lease's start.
static HELD: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// Where the second thread sleeps outside a lease.
static LEASED: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

fn now() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn busy() -> bool {
    now() < BUSY_UNTIL.load(Ordering::Acquire)
}

/// The program will not turn its event loop for a while, up to `lease`:
/// answer the compositor's pings for it until then, or until [`busy_done`].
/// Calling it again moves the end. Does nothing off Wayland.
pub fn busy_for(lease: Duration) {
    let held = {
        let mut held = HELD.lock().unwrap();
        let _sleeping = LEASED.0.lock().unwrap();
        BUSY_UNTIL.store(now() + lease.as_millis() as u64, Ordering::Release);
        LEASED.1.notify_all();
        std::mem::take(&mut *held)
    };
    pong(held);
}

/// The event loop turns again. Returns how many pings were answered for it.
pub fn busy_done() -> u32 {
    BUSY_UNTIL.store(0, Ordering::Release);
    ANSWERED.swap(0, Ordering::AcqRel)
}

fn pong(serials: Vec<u32>) {
    if let (false, Some(watch)) = (serials.is_empty(), WATCH.get()) {
        for serial in serials {
            watch.shell.pong(serial);
        }
        let _ = watch.connection.flush();
    }
}

/// On the event loop's thread, each time it has read the connection and at
/// the end of each turn: answer what has arrived.
pub fn on_loop() {
    let Some(watch) = WATCH.get() else { return };
    // The second thread holds the queue only during a lease, and answers.
    if let Ok(mut queue) = watch.queue.try_lock() {
        let _ = queue.dispatch_pending(&mut Alive { awakener: None });
    }
    let held = std::mem::take(&mut *HELD.lock().unwrap());
    pong(held);
}

impl Dispatch<XdgWmBase, GlobalData> for Alive {
    fn event(
        state: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &GlobalData,
        connection: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let xdg_wm_base::Event::Ping { serial } = event else { return };
        let Some(awakener) = &state.awakener else {
            shell.pong(serial);
            return;
        };
        let mut held = HELD.lock().unwrap();
        if busy() {
            drop(held);
            shell.pong(serial);
            let _ = connection.flush();
            ANSWERED.fetch_add(1, Ordering::AcqRel);
        } else {
            held.push(serial);
            drop(held);
            awakener.ping();
        }
    }
}

impl Dispatch<ZxdgDecorationManagerV1, GlobalData> for Alive {
    fn event(
        _: &mut Self,
        _: &ZxdgDecorationManagerV1,
        _: zxdg_decoration_manager_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The manager sends nothing; its decorations report to the windows' queue.
    }
}

/// Keep the shell global's queue and start the second thread. `awakener`
/// wakes the event loop, whose turn calls [`on_loop`].
pub fn watch(connection: Connection, queue: EventQueue<Alive>, shell: XdgWmBase, awakener: Ping) {
    let watch = Watch { queue: Mutex::new(queue), shell, connection };
    if WATCH.set(watch).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new().name(String::from("winit alive")).spawn(move || {
        let watch = WATCH.get().unwrap();
        let mut state = Alive { awakener: Some(awakener) };
        loop {
            {
                let mut sleeping = LEASED.0.lock().unwrap();
                while !busy() {
                    sleeping = LEASED.1.wait(sleeping).unwrap();
                }
            }
            while busy() {
                let mut queue = watch.queue.lock().unwrap();
                if queue.dispatch_pending(&mut state).is_err() {
                    return;
                }
                let _ = watch.connection.flush();
                // None when events wait to be dispatched: go round again.
                let Some(guard) = queue.prepare_read() else { continue };
                let mut fds = [PollFd::from_borrowed_fd(watch.connection.as_fd(), PollFlags::IN)];
                // A short wait, so the lease's end is seen and the queue let go.
                let readable = matches!(rustix::event::poll(&mut fds, 100), Ok(n) if n > 0);
                if readable {
                    let _ = guard.read();
                }
            }
            // What was read as the lease ended goes to the event loop's thread.
            let _ = watch.queue.lock().unwrap().dispatch_pending(&mut state);
        }
    });
    if let Err(err) = spawned {
        warn!("failed to spawn the thread that answers pings during a load: {err}");
    }
}
