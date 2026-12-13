//! The shell and a mission have separate event-loop runs. Keep the same
//! session, controller set, reference and frame clock between them.
use super::*;
use mercs_xr::input::{ActionReader, ActionSnapshot};
use std::{cell::RefCell, rc::Rc, sync::mpsc, thread};

type Reader = mercs_xr::session::controllers::SessionReader<mercs_xr::session::xr::Vulkan>;
#[derive(Clone)]
pub(super) struct Hands(pub Rc<RefCell<Reader>>);
impl ActionReader for Hands {
    fn read(&mut self) -> ActionSnapshot {
        self.0.borrow_mut().read()
    }
}

thread_local! {
    static CAMPAIGN: Cell<bool> = const { Cell::new(false) };
    static SAVED: RefCell<Option<Box<VrFrames>>> = const { RefCell::new(None) };
}

pub struct Campaign;
pub fn campaign() -> Campaign {
    CAMPAIGN.set(true);
    Campaign
}
impl Drop for Campaign {
    fn drop(&mut self) {
        CAMPAIGN.set(false);
        if let Some(mut frames) = SAVED.take() {
            crate::hardware::gpu_wait::release(
                frames.take_devices(),
                "closing the campaign headset",
            );
        }
    }
}

pub(super) struct Loading {
    stop: mpsc::Sender<()>,
    #[cfg(test)]
    pub(super) presented: mpsc::Receiver<()>,
    worker: thread::JoinHandle<Box<dyn Pacer>>,
    device: Adopted,
    pub(super) extent: (u32, u32),
}

fn adopted(pacer: &dyn Pacer) -> Adopted {
    let shared = pacer.device();
    Adopted {
        instance: shared.instance.clone(),
        adapter: shared.adapter.clone(),
        device: shared.device.clone(),
        queue: shared.queue.clone(),
    }
}

impl VrFrames {
    pub(super) fn resume(mode: Mode) -> Self {
        let Some(mut vr) = SAVED.take() else {
            return Self::new(mode);
        };
        vr.last_display = None;
        vr.report = Report::default();
        if let Some(hands) = vr.hands.clone() {
            crate::pad::set_second_source(Some(Box::new(crate::pad::XrPad::new(hands))));
        }
        *vr
    }

    pub fn for_shell() -> Self {
        let vr = Self::from_env();
        if vr.hands.is_some() {
            crate::pad::set_second_source(None);
        }
        vr
    }

    pub fn active(&self) -> bool {
        self.pacer.is_some() || self.loading.is_some()
    }

    pub fn park(&mut self) {
        if !CAMPAIGN.get() || !self.active() {
            return;
        }
        if self.hands.is_some() {
            crate::pad::set_second_source(None);
        }
        SESSION_FOCUSED.set(false);
        LAST_HANDED.set(None);
        self.loading_screen();
        SAVED.set(Some(Box::new(std::mem::replace(
            self,
            Self::new(Mode::Off),
        ))));
    }

    // Only the worker owns the pacer while a mission assembles. No polling
    // controls, changing the reference, or advancing the simulation here.
    pub fn loading_screen(&mut self) {
        let Some(mut pacer) = self.pacer.take() else {
            return;
        };
        let device = adopted(pacer.as_ref());
        let extent = pacer.eye_extent();
        let (stop, rx) = mpsc::channel();
        #[cfg(test)]
        let (notify, presented) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            let mut horizon: Option<Horizon> = None;
            let queue = pacer.device().queue.clone();
            while matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                match pacer.pump() {
                    Ok(Pump::Running) => {}
                    Ok(Pump::Idle) => {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    Ok(Pump::Exited) => break,
                    Err(e) => {
                        eprintln!("vr: loading events: {e}");
                        break;
                    }
                }
                let begun = match pacer.begin() {
                    Ok(f) => f,
                    Err(e) => {
                        eprintln!("vr: loading wait: {e}");
                        break;
                    }
                };
                let eyes = begun
                    .timing
                    .should_render
                    .then(|| pacer.locate(&begun).ok())
                    .flatten()
                    .filter(|_| valid_views(pacer.as_ref()));
                // Only begin() learns the runtime's actual swapchain format.
                if eyes.is_some()
                    && horizon
                        .as_ref()
                        .is_none_or(|h| h.format() != pacer.eye_format())
                {
                    horizon = Some(Horizon::new(&pacer.device().device, pacer.eye_format()));
                }
                if let Err(e) = pacer.end(begun, eyes.as_ref(), &mut |encoder, images, views| {
                    if let Some(h) = &horizon {
                        h.draw(&queue, encoder, images, views);
                    }
                }) {
                    eprintln!("vr: loading frame: {e}");
                    break;
                }
                #[cfg(test)]
                if eyes.is_some() {
                    let _ = notify.try_send(());
                }
            }
            pacer
        });
        self.loading = Some(Loading {
            stop,
            #[cfg(test)]
            presented,
            worker,
            device,
            extent,
        });
    }

    pub(super) fn finish_loading(&mut self) {
        if let Some(loading) = self.loading.take() {
            let _ = loading.stop.send(());
            use mercs_xr::gpu_wait;
            match gpu_wait::bounded(
                "returning the XR session after loading",
                gpu_wait::deadline(),
                || loading.worker.join(),
            ) {
                Ok(pacer) => self.pacer = Some(pacer),
                Err(_) => {
                    self.uninstall();
                    self.adopted = false;
                    eprintln!("vr: loading stopped, continuing on desktop");
                }
            }
        }
    }

    pub(super) fn shared_device(&self) -> Option<(Adopted, (u32, u32))> {
        if let Some(l) = &self.loading {
            let d = &l.device;
            Some((
                Adopted {
                    instance: d.instance.clone(),
                    adapter: d.adapter.clone(),
                    device: d.device.clone(),
                    queue: d.queue.clone(),
                },
                l.extent,
            ))
        } else {
            let p = self.pacer.as_ref()?;
            Some((adopted(p.as_ref()), p.eye_extent()))
        }
    }

    pub fn panel(
        &self,
        frame: Option<&VrFrame>,
        size: (u32, u32),
    ) -> (Option<crate::vr_shell::Panel>, ActionSnapshot) {
        let mut actions = ActionSnapshot::default();
        let mut rays = [None; 2];
        if self.eye_frame().is_none() || frame.is_none_or(|f| f.views.is_none()) {
            return (None, actions);
        }
        if let Some(hands) = &self.hands
            && session_focused()
            && let Some(frame) = frame
        {
            let mut reader = hands.0.borrow_mut();
            actions = reader.read();
            if actions.connected {
                rays = reader.aim(frame.begun.timing.display_time_nanos);
            }
        }
        (
            self.head
                .reference()
                .map(|r| crate::vr_shell::Panel::new(*r, size, rays)),
            actions,
        )
    }
}
