//! A software-only host. No graphics adapter, original media or network
//! access is needed to open the launcher.
use crate::{pages::Pages, runtime::Install, ui};
use mercs_render::raster::Framebuffer;
use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

pub fn open(install: Install) -> Result<(), String> {
    let events = EventLoop::new().map_err(|error| {
        // Started from a desktop's menu there is no terminal: say it there.
        let reason = crate::no_window::reason(&error);
        crate::no_window::show(&reason);
        reason
    })?;
    let host = ui::UiHost::new();
    let mut pages = Pages::new(install, host.context());
    pages.init();
    let mut app = WindowApp {
        host,
        pages,
        window: None,
        surface: None,
        layer: Framebuffer::new(1, 1),
        previous: None,
        started: false,
        error: None,
    };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(error) = app.error {
        return Err(error);
    }
    if app.pages.restart {
        // Let the new launcher acquire this profile before it starts.
        app.pages.lease = None;
        app.pages.install.restart()?;
    }
    Ok(())
}

struct WindowApp {
    host: ui::UiHost,
    pages: Pages,
    window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    layer: Framebuffer,
    previous: Option<ui::UiPaint>,
    started: bool,
    error: Option<String>,
}

impl WindowApp {
    fn create(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let icon = image::load_from_memory(include_bytes!("../../../assets/OpenMercs_Icon_64.png"))
            .ok()
            .and_then(|i| {
                winit::window::Icon::from_rgba(i.to_rgba8().into_raw(), i.width(), i.height()).ok()
            });
        let attr = Window::default_attributes()
            .with_title("OpenMercs")
            .with_inner_size(LogicalSize::new(1280., 720.))
            .with_min_inner_size(LogicalSize::new(960., 600.))
            .with_window_icon(icon);
        // The Linux setup's menu entry is `openmercs.desktop`: the same name
        // as Wayland's application id and X11's class ties this window to
        // its icon in the dock, which a window's own icon does on X11 alone.
        #[cfg(target_os = "linux")]
        let attr = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attr.with_name("openmercs", "openmercs")
        };
        let window = Arc::new(events.create_window(attr).map_err(|e| e.to_string())?);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| e.to_string())?;
        self.surface =
            Some(softbuffer::Surface::new(&context, window.clone()).map_err(|e| e.to_string())?);
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(win) = handle.as_raw()
        {
            self.pages.owner = Some(win.hwnd.get());
        }
        window.request_redraw();
        self.window = Some(window);
        Ok(())
    }
    fn draw(&mut self) -> Result<(), String> {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else {
            return Ok(());
        };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        if (size.width, size.height) != (self.layer.width, self.layer.height) {
            self.layer = Framebuffer::new(size.width, size.height);
            self.previous = None;
            surface.resize(w, h).map_err(|e| e.to_string())?;
        }
        self.host
            .set_reference_height(size.height as f32 / window.scale_factor() as f32);
        let running = self.pages.running();
        let (paint, run) = self
            .host
            .run((size.width, size.height), |ctx| self.pages.draw(ctx));
        if !running && self.pages.running() {
            window.set_minimized(true);
        }
        if run.repaint_now {
            window.request_redraw()
        }
        if paint.paint_changed(self.previous.as_ref(), &mut self.layer) {
            let mut buffer = surface.buffer_mut().map_err(|e| e.to_string())?;
            for (word, [r, g, b, _]) in buffer.iter_mut().zip(&self.layer.colour) {
                *word = u32::from_be_bytes([0, *r, *g, *b]);
            }
            buffer.present().map_err(|e| e.to_string())?;
            if !self.started {
                self.started = true;
                self.pages.on_presented();
                window.request_redraw();
            }
        }
        self.previous = Some(paint);
        Ok(())
    }
}

impl ApplicationHandler for WindowApp {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(e) = self.create(events)
        {
            self.error = Some(e);
            events.exit();
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested if self.pages.may_close() => events.exit(),
            WindowEvent::CloseRequested => {
                if let Some(w) = &self.window {
                    w.set_minimized(true)
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.error = Some(e);
                    events.exit();
                }
            }
            WindowEvent::DroppedFile(ref path) => self.pages.dropped(path.clone()),
            _ => {
                if !self.pages.capture_binding(&event) {
                    self.host.window_event(&event);
                }
            }
        }
        if !matches!(&event, WindowEvent::RedrawRequested)
            && let Some(w) = &self.window
        {
            w.request_redraw();
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let running = self.pages.running();
        if self.pages.poll()
            && let Some(w) = &self.window
        {
            // Direct joins can launch from polling the profile check.
            if !running && self.pages.running() {
                w.set_minimized(true);
            } else if running && !self.pages.running() {
                w.set_minimized(false);
                w.focus_window();
            }
            w.request_redraw();
        }
        if self.pages.quit && !self.pages.occupied() {
            events.exit();
        }
        events.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(100),
        ));
    }
}
