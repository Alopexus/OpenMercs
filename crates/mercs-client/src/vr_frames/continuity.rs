//! The shell and a mission have separate event-loop runs. Keep the same
//! session, controller set, reference and frame clock between them.
use super::loading_panel::LoadingPanel;
use super::*;
use crate::flight_loading::Stage;
use mercs_render::raster::Framebuffer;
use mercs_xr::input::{ActionReader, ActionSnapshot};
use mercs_xr::session::controllers::Ray;
use std::{cell::RefCell, rc::Rc, sync::mpsc, thread};

type Reader = mercs_xr::session::controllers::SessionReader<mercs_xr::session::xr::Vulkan>;

/// **What is read of the hands**: their actions (the pad's and the shell's
/// buttons) and where each points (the shell's lasers). The session's
/// reader, or a test's stand-in.
pub(super) trait HandReader {
    fn read(&mut self) -> ActionSnapshot;
    fn aim(&self, nanos: i64) -> [Option<Ray>; 2];
}
impl HandReader for Reader {
    fn read(&mut self) -> ActionSnapshot {
        ActionReader::read(self)
    }
    fn aim(&self, nanos: i64) -> [Option<Ray>; 2] {
        Reader::aim(self, nanos)
    }
}

#[derive(Clone)]
pub(super) struct Hands(pub Rc<RefCell<dyn HandReader>>);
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
    commands: mpsc::Sender<Option<Stage>>,
    #[cfg(test)]
    pub(super) presented: mpsc::Receiver<()>,
    worker: thread::JoinHandle<Box<dyn Pacer>>,
    pub(super) extent: (u32, u32),
}

/// Stage updates come from mission assembly on the campaign thread. The
/// worker alone draws them. No GPU resources cross back through this channel.
pub(crate) fn loading_stage(stage: Stage) {
    SAVED.with_borrow(|saved| {
        if let Some(loading) = saved.as_ref().and_then(|vr| vr.loading.as_ref()) {
            let _ = loading.commands.send(Some(stage));
        }
    });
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
        vr.head.another_flight();
        if let Some(hands) = vr.hands.clone() {
            crate::pad::set_second_source(Some(Box::new(crate::pad::XrPad::new(hands))));
        }
        *vr
    }

    /// **The shell's frames**, on every route into the shell: started fresh
    /// (no session yet; `start` installs the hands as the session opens) or
    /// back from a VR flight (`resume` installs them again). Either way the
    /// hands are the pad's second source while the shell runs, so they walk
    /// its focus ring as a gamepad does, beside the lasers
    /// (`vr_shell::Pointers`). The way back took them away until 2026-12-20,
    /// so the hands drove the ring on a fresh start alone.
    pub fn for_shell() -> Self {
        Self::shell(Mode::from_env())
    }

    pub(super) fn shell(mode: Mode) -> Self {
        Self::resume(mode)
    }

    pub fn active(&self) -> bool {
        self.pacer.is_some() || self.loading.is_some()
    }

    pub fn park(&mut self, card: Option<Framebuffer>) {
        if !CAMPAIGN.get() || !self.active() {
            return;
        }
        if self.hands.is_some() {
            crate::pad::set_second_source(None);
        }
        SESSION_FOCUSED.set(false);
        LAST_HANDED.set(None);
        self.loading_screen(card);
        SAVED.set(Some(Box::new(std::mem::replace(
            self,
            Self::new(Mode::Off),
        ))));
    }

    // Only the worker owns the pacer while a mission assembles. No polling
    // controls, changing the reference, or advancing the simulation here.
    pub fn loading_screen(&mut self, card: Option<Framebuffer>) {
        let Some(mut pacer) = self.pacer.take() else {
            return;
        };
        let extent = pacer.eye_extent();
        let (commands, rx) = mpsc::channel();
        let card = card.zip(self.head.reference().copied());
        #[cfg(test)]
        let (notify, presented) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            let mut horizon: Option<Horizon> = None;
            let device = pacer.device().device.clone();
            let queue = pacer.device().queue.clone();
            let mut pending = card;
            let mut panel: Option<LoadingPanel> = None;
            let mut stage = Stage::Mission;
            'frames: loop {
                loop {
                    match rx.try_recv() {
                        Ok(Some(next)) => stage = next,
                        Ok(None) | Err(mpsc::TryRecvError::Disconnected) => break 'frames,
                        Err(mpsc::TryRecvError::Empty) => break,
                    }
                }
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
                if eyes.is_some() {
                    let format = pacer.eye_format();
                    if let Some((art, reference)) = pending.take() {
                        panel = Some(LoadingPanel::new(&device, &queue, format, art, reference));
                        println!("vr: loading panel at the shell's reference");
                    }
                    if let Some(panel) = &mut panel {
                        panel.update(&queue, stage);
                    } else if horizon.as_ref().is_none_or(|h| h.format() != format) {
                        horizon = Some(Horizon::new(&device, format));
                    }
                }
                if let Err(e) = pacer.end(begun, eyes.as_ref(), &mut |encoder, images, views| {
                    if let Some(panel) = &panel {
                        panel.draw((&device, &queue), encoder, images, views);
                    } else if let Some(h) = &horizon {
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
            commands,
            #[cfg(test)]
            presented,
            worker,
            extent,
        });
    }

    pub(crate) fn finish_loading(&mut self) {
        if let Some(loading) = self.loading.take() {
            let _ = loading.commands.send(None);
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
        // While the loading worker owns the pacer it also owns the Vulkan
        // queue. Never lend a second handle to the next renderer in that gap.
        let p = self.pacer.as_ref()?;
        Some((adopted(p.as_ref()), p.eye_extent()))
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
