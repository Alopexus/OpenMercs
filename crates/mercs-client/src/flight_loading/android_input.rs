//! While loading, only the game thread may finish NativeActivity input.
//! A scope covers assembly or the device fill, never normal play.
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

struct Reader {
    read: Box<dyn FnMut() -> usize>,
    last: Instant,
    longest: Duration,
    events: usize,
    turns: usize,
}

thread_local! {
    static ACTIVE: RefCell<Option<Reader>> = const { RefCell::new(None) };
}

// Tie the guard to this thread. Dropping it restores normal input even
// if a mission fails to assemble.
pub(crate) struct LoadingInput(std::marker::PhantomData<std::rc::Rc<()>>);

impl LoadingInput {
    #[cfg(target_os = "android")]
    pub(crate) fn new() -> Self {
        use winit::platform::android::activity::{InputStatus, input::InputEvent};

        // On this thread winit calls new_events/resumed *before* acquiring
        // the input iterator. Leave lifecycle and surface events to winit.
        // Each next() finishes its event before returning. Keep no iterator
        // across load steps or across a return to the event loop.
        let app = crate::android::app();
        Self::with_reader(move || {
            let mut input = match app.input_events_iter() {
                Ok(input) => input,
                Err(err) => {
                    eprintln!("loading: Android input unavailable ({err:?})");
                    return 0;
                }
            };
            let mut count = 0;
            while input.next(|event| match event {
                InputEvent::MotionEvent(_) => InputStatus::Handled,
                _ => InputStatus::Unhandled,
            }) {
                count += 1;
            }
            count
        })
    }

    fn with_reader(read: impl FnMut() -> usize + 'static) -> Self {
        let old = ACTIVE.replace(Some(Reader {
            read: Box::new(read),
            last: Instant::now(),
            longest: Duration::ZERO,
            events: 0,
            turns: 0,
        }));
        assert!(old.is_none(), "overlapping input readers during loading");
        breathe();
        Self(std::marker::PhantomData)
    }
}

pub(crate) fn breathe() {
    ACTIVE.with_borrow_mut(|active| {
        if let Some(reader) = active {
            let now = Instant::now();
            reader.longest = reader.longest.max(now - reader.last);
            reader.last = now;
            reader.events += (reader.read)();
            reader.turns += 1;
        }
    });
}

impl Drop for LoadingInput {
    fn drop(&mut self) {
        breathe();
        if let Some(reader) = ACTIVE.take() {
            println!(
                "loading: Android input checked {} times, {} events drained, longest gap {} ms",
                reader.turns,
                reader.events,
                reader.longest.as_millis()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn loading_finishes_a_touch_before_the_device_is_ready() {
        let pending = Rc::new(Cell::new(0));
        let input = pending.clone();
        let load = LoadingInput::with_reader(move || input.replace(0));
        pending.set(19);
        breathe();
        assert_eq!(pending.get(), 0, "the loading touch is still waiting");
        pending.set(1);
        drop(load);
        assert_eq!(pending.get(), 0, "the last tap would reach the flight");
        pending.set(2);
        breathe();
        assert_eq!(pending.get(), 2, "flight input belongs to winit");
    }

    #[test]
    fn only_the_loading_thread_can_finish_input_even_on_an_early_return() {
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        {
            let _load = LoadingInput::with_reader(move || {
                count.set(count.get() + 1);
                0
            });
            std::thread::spawn(breathe).join().unwrap();
            assert_eq!(calls.get(), 1, "drain at entry, never on workers");
        }
        breathe();
        assert_eq!(calls.get(), 2, "drain on scope exit and then stop");
    }
}
