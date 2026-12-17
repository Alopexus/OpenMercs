//! **The first-run setup's window** (item 1 of the next ten; ADR 0194):
//! where a start with no game to play asks for one.
//!
//! `mercs-client --install-setup` opens a small window that says OpenMercs
//! needs the player's own copy of the game, takes the game's folder (typed,
//! pasted, chosen with BROWSE in the system's own folder dialog, or dropped
//! on the window), checks it (`install::check`) and shows
//! each file found or missing with what is lost without it. CONTINUE, lit
//! once the archive is usable, remembers the path (`install::remember`)
//! and leaves with exit code 0; QUIT or closing the window leaves with 1.
//!
//! It is a process of its own, as the dedicated server's window is
//! (`server_window`): a process opens one event loop, and the game's own
//! window is the one a start opens. A start that finds no game runs this
//! as its child and reads what it remembered ([`ask`]).
//!
//! [`Setup`] is the model, with no toolkit in it; `install_page` draws it.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_render::raster::Framebuffer;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Window, WindowId};

use crate::folder_dialog::{self, Chosen};
use crate::install::{self, Report};
use crate::ui;

/// The option that opens the window.
pub const OPTION: &str = "--install-setup";
/// With [`OPTION`]: the path a lever named that was not there, to start
/// the field with.
pub const OPTION_NAMED: &str = "--install-named";

/// How the window was left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// With a usable install, remembered.
    Continue,
    Quit,
}

/// **The setup's state**: what is typed, what the last check found, and
/// where the search looked.
#[derive(Debug, Clone, Default)]
pub struct Setup {
    /// The game's folder or its archive, as typed, pasted or dropped.
    pub field: String,
    /// What the last check of [`Setup::field`] found.
    pub report: Option<Report>,
    /// The folders the search looked in and found nothing.
    pub looked: Vec<PathBuf>,
    /// A line about the last thing done that did not work.
    pub trouble: Option<String>,
    pub outcome: Option<Outcome>,
    /// BROWSE was pressed: the window opens the folder dialog.
    pub browse_wanted: bool,
    /// The folder dialog is open.
    pub browsing: bool,
}

impl Setup {
    /// A setup that has searched `looked` and found nothing, its field
    /// holding `named` where a lever named a path that is not there.
    #[must_use]
    pub fn new(named: Option<&Path>, looked: Vec<PathBuf>) -> Self {
        let mut setup = Self {
            field: named.map(|p| p.display().to_string()).unwrap_or_default(),
            looked,
            ..Self::default()
        };
        if named.is_some() {
            setup.check();
        }
        setup
    }

    /// **Check what the field names**: a folder means the archive in it.
    pub fn check(&mut self) {
        self.trouble = None;
        let typed = self.field.trim().trim_matches('"');
        if typed.is_empty() {
            self.report = None;
            return;
        }
        self.report = Some(install::check(&install::archive_in(Path::new(typed))).verify_import());
    }

    /// A folder or a file dropped on the window: it fills the field and
    /// is checked.
    pub fn dropped(&mut self, path: &Path) {
        self.field = path.display().to_string();
        self.check();
    }

    /// **BROWSE** (the owner, checklist 17: "we should add a file browser
    /// for this function"): the window opens the system's folder dialog,
    /// once at a time.
    pub fn browse(&mut self) {
        if !self.browsing {
            self.browse_wanted = true;
        }
    }

    /// **What the folder dialog came back with**: a folder fills the field
    /// and is checked, as a dropped one is; a dialog that could not open
    /// says why.
    pub fn chosen(&mut self, chosen: Chosen) {
        self.browsing = false;
        match chosen {
            Chosen::Folder(folder) => self.dropped(&folder),
            Chosen::Cancelled => {}
            Chosen::Unavailable(why) => {
                self.trouble = Some(format!("The folder dialog could not open: {why}."));
            }
        }
    }

    /// Where the folder dialog opens: the folder the field names, or the
    /// nearest folder above it that is there; none for an empty field.
    #[must_use]
    pub fn browse_from(&self) -> Option<PathBuf> {
        let typed = self.field.trim().trim_matches('"');
        if typed.is_empty() {
            return None;
        }
        Path::new(typed)
            .ancestors()
            .find(|folder| folder.is_dir())
            .map(Path::to_path_buf)
    }

    /// Whether CONTINUE can be taken: the last check found a usable
    /// install.
    #[must_use]
    pub fn can_continue(&self) -> bool {
        self.report.as_ref().is_some_and(Report::usable)
    }

    /// **CONTINUE**: the path remembered, and the window left. A path
    /// that cannot be remembered stays up and says why.
    pub fn take_continue(&mut self, remember: impl FnOnce(&Path) -> Result<(), String>) {
        let Some(report) = self.report.as_ref().filter(|r| r.usable()) else {
            return;
        };
        match remember(&report.archive) {
            Ok(()) => self.outcome = Some(Outcome::Continue),
            Err(error) => self.trouble = Some(format!("The path could not be kept: {error}")),
        }
    }

    pub fn quit(&mut self) {
        self.outcome = Some(Outcome::Quit);
    }
}

/// **Ask the player where the game is**, from a start that found none:
/// this client run again with [`OPTION`], waited for, and the path it
/// remembered read back. `None` where the player quit or the window could
/// not open.
#[must_use]
pub fn ask(named: Option<&Path>) -> Option<PathBuf> {
    // **No child process on Android** (phase C): an app cannot start a copy
    // of itself (its executable is the system's `app_process64`). Until the
    // player's import lands (phase F, Android's file picker), the install
    // tree is copied in by hand.
    if cfg!(target_os = "android") {
        let _ = named;
        println!(
            "install: no setup's window on Android: copy the install tree into the app \
             (tools/android/push-game-data.sh)"
        );
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let mut command = std::process::Command::new(exe);
    command.arg(OPTION);
    if let Some(named) = named {
        command.arg(OPTION_NAMED).arg(named);
    }
    // The lever named nothing usable, so the child must not trust it.
    command.env_remove(install::LEVER);
    match command.status() {
        Ok(status) if status.success() => {
            let archive = install::remembered();
            if archive.is_none() {
                eprintln!("install: the setup's window left no path behind");
            }
            archive
        }
        Ok(_) => {
            println!("install: the setup's window was closed without a game to play");
            None
        }
        Err(error) => {
            eprintln!(
                "install: the setup's window could not be opened ({error}); set {} to the original {}",
                install::LEVER,
                install::ARCHIVE
            );
            None
        }
    }
}

/// Whether the arguments ask for the window.
#[must_use]
pub fn wanted(arguments: &[String]) -> bool {
    arguments.iter().any(|a| a == OPTION)
}

/// The window's frame height at which one point is one pixel.
const REFERENCE_HEIGHT: f32 = 820.0;
/// How often the window looks for input from its test's file.
const POLL: Duration = Duration::from_millis(100);

/// **Open the setup's window.** Returns the process's exit code: 0 with a
/// game remembered, 1 otherwise.
pub(crate) fn run(arguments: &[String]) -> i32 {
    let named = arguments
        .iter()
        .position(|a| a == OPTION_NAMED)
        .and_then(|at| arguments.get(at + 1))
        .map(PathBuf::from);
    let setup = Setup::new(named.as_deref(), install::candidates());
    let event_loop = match crate::new_event_loop() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("mercs-client {OPTION}: no event loop: {error}");
            return 1;
        }
    };
    let mut app = App::new(setup);
    if let Err(error) = event_loop.run_app(&mut app) {
        eprintln!("mercs-client {OPTION}: {error}");
        return 1;
    }
    match app.setup.outcome {
        Some(Outcome::Continue) => 0,
        _ => 1,
    }
}

struct App {
    setup: Setup,
    /// The folder dialog's answer, while it is open.
    browse: Option<std::sync::mpsc::Receiver<Chosen>>,
    remote: Option<crate::server_window::Remote>,
    os_window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    ui: ui::UiHost,
    paint: Option<ui::UiPaint>,
    layer: Framebuffer,
    frame: Framebuffer,
    dirty: bool,
}

impl App {
    fn new(setup: Setup) -> Self {
        let mut ui = ui::UiHost::new();
        ui.set_reference_height(REFERENCE_HEIGHT);
        Self {
            setup,
            browse: None,
            remote: crate::server_window::Remote::from_lever("MERCS_INSTALL_WINDOW_INPUT"),
            os_window: None,
            surface: None,
            ui,
            paint: None,
            layer: Framebuffer::new(1, 1),
            frame: Framebuffer::new(1, 1),
            dirty: true,
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == (self.layer.width, self.layer.height) {
            return;
        }
        self.layer = Framebuffer::new(width, height);
        self.frame = Framebuffer::new(width, height);
        self.paint = None;
        self.dirty = true;
    }

    fn draw(&mut self) {
        let size = (self.layer.width, self.layer.height);
        if size.0 <= 1 || size.1 <= 1 {
            return;
        }
        let Self { ui, setup, .. } = self;
        let (paint, run) = ui.run(size, |context| {
            crate::campaign::draw_install_window(context, setup);
        });
        self.dirty = run.repaint_now;
        let changed = paint.paint_changed(self.paint.as_ref(), &mut self.layer);
        self.paint = Some(paint);
        if changed || self.frame.colour.len() != self.layer.colour.len() {
            self.present();
        }
    }

    /// The layer over the field's black, through the surface.
    fn present(&mut self) {
        let black = mercs_shell::theme::palette::FIELD_BLACK.array();
        for texel in &mut self.frame.colour {
            *texel = black;
        }
        mercs_render::mesh2d::composite(&mut self.frame, &self.layer);
        let Some(surface) = &mut self.surface else {
            return;
        };
        let (Some(width), Some(height)) = (
            NonZeroU32::new(self.frame.width),
            NonZeroU32::new(self.frame.height),
        ) else {
            return;
        };
        let shown: Result<(), String> = 'show: {
            if let Err(e) = surface.resize(width, height) {
                break 'show Err(format!("the surface would not resize: {e}"));
            }
            let mut buffer = match surface.buffer_mut() {
                Ok(buffer) => buffer,
                Err(e) => break 'show Err(format!("the surface would not lend a buffer: {e}")),
            };
            for (word, texel) in buffer.iter_mut().zip(&self.frame.colour) {
                *word =
                    (u32::from(texel[0]) << 16) | (u32::from(texel[1]) << 8) | u32::from(texel[2]);
            }
            buffer
                .present()
                .map_err(|e| format!("the buffer would not present: {e}"))
        };
        if let Err(e) = shown {
            eprintln!("install window: {e}");
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.os_window.is_some() {
            return;
        }
        let attributes = crate::branding::named(
            Window::default_attributes()
                .with_title("OpenMercs: where is the game?")
                .with_window_icon(crate::branding::window_icon())
                .with_inner_size(winit::dpi::LogicalSize::new(980.0, 820.0))
                .with_min_inner_size(winit::dpi::LogicalSize::new(760.0, 560.0)),
        );
        let os_window = match event_loop.create_window(attributes) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("install window: no window: {e}");
                event_loop.exit();
                return;
            }
        };
        let context = match softbuffer::Context::new(os_window.clone()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("install window: no drawing context: {e}");
                event_loop.exit();
                return;
            }
        };
        match softbuffer::Surface::new(&context, os_window.clone()) {
            Ok(surface) => self.surface = Some(surface),
            Err(e) => {
                eprintln!("install window: no drawing surface: {e}");
                event_loop.exit();
                return;
            }
        }
        let size = os_window.inner_size();
        self.resize(size.width, size.height);
        os_window.request_redraw();
        self.os_window = Some(os_window);
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + POLL));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                self.draw();
                if self.setup.outcome.is_some() {
                    event_loop.exit();
                }
                return;
            }
            // A folder or the archive dropped on the window fills the
            // field: the toolkit hands the game no dropped paths.
            WindowEvent::DroppedFile(path) => self.setup.dropped(path),
            _ => {}
        }
        self.ui.window_event(&event);
        if let Some(w) = &self.os_window {
            w.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let mut changed = false;
        if let Some(remote) = &mut self.remote {
            remote.read(self.ui.scale());
            for event in remote.take_due() {
                self.ui.push_event(event);
                changed = true;
            }
        }
        if self.setup.outcome.is_some() {
            event_loop.exit();
            return;
        }
        // BROWSE: the folder dialog on a thread of its own, over this
        // window, so this loop goes on drawing while it is open.
        if self.setup.browse_wanted {
            self.setup.browse_wanted = false;
            let owner = self.os_window.as_deref().and_then(owner_handle);
            self.browse = Some(folder_dialog::choose(
                owner,
                "Where is MechWarrior 2: Mercenaries installed?",
                self.setup.browse_from().as_deref(),
            ));
            self.setup.browsing = true;
            changed = true;
        }
        if let Some(answer) = &self.browse {
            let chosen = match answer.try_recv() {
                Ok(chosen) => Some(chosen),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Chosen::Unavailable(
                    "the dialog's thread ended without an answer".to_owned(),
                )),
            };
            if let Some(chosen) = chosen {
                self.browse = None;
                self.setup.chosen(chosen);
                changed = true;
            }
        }
        if let Some(w) = &self.os_window
            && (changed || self.dirty || self.ui.has_input() || self.paint.is_none())
        {
            w.request_redraw();
        }
        let wait = if self
            .remote
            .as_ref()
            .is_some_and(crate::server_window::Remote::waiting)
        {
            Duration::from_millis(20)
        } else {
            POLL
        };
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + wait));
    }
}

/// The window's own handle for the dialog to stand over, where the system
/// has one (a Win32 window's).
fn owner_handle(window: &Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mercs-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// **Nothing typed is nothing checked, and CONTINUE waits for a usable
    /// install**: a folder with no archive, or with a file that is none,
    /// keeps it dark and says what is missing.
    #[test]
    fn continue_waits_for_a_usable_install() {
        let dir = scratch("continue");
        let mut setup = Setup::new(None, vec![dir.clone()]);
        assert!(setup.report.is_none() && !setup.can_continue());
        setup.check();
        assert!(setup.report.is_none(), "an empty field checks nothing");
        setup.field = format!("  \"{}\"  ", dir.display());
        setup.check();
        let report = setup.report.clone().expect("checked");
        assert_eq!(
            report.archive,
            dir.join(install::ARCHIVE),
            "quotes and spaces off"
        );
        assert!(!setup.can_continue());
        std::fs::write(dir.join(install::ARCHIVE), b"no archive").unwrap();
        setup.dropped(&dir);
        assert_eq!(setup.field, dir.display().to_string());
        assert!(!setup.can_continue());
        let mut kept = None;
        setup.take_continue(|path| {
            kept = Some(path.to_path_buf());
            Ok(())
        });
        assert_eq!(
            (kept, setup.outcome),
            (None, None),
            "nothing usable, nothing kept"
        );
        setup.quit();
        assert_eq!(setup.outcome, Some(Outcome::Quit));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **A path a lever named starts the field and is checked at once**,
    /// so the window opens on what is wrong with it.
    #[test]
    fn a_named_path_is_checked_as_the_window_opens() {
        let named = Path::new(r"Q:\nowhere\MW2.PRJ");
        let setup = Setup::new(Some(named), Vec::new());
        assert_eq!(setup.field, named.display().to_string());
        let report = setup.report.expect("checked");
        assert_eq!(report.items[0].state, install::State::Missing);
        assert!(wanted(&[OPTION.to_owned()]));
        assert!(!wanted(&["--selftest".to_owned()]));
    }

    /// **CONTINUE remembers the archive and leaves; a path that cannot be
    /// kept stays up and says why** (the suite's environment names a real
    /// archive).
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn continue_remembers_the_archive() {
        let real = PathBuf::from(std::env::var_os(install::LEVER).expect("MERCS_PRJ"));
        let folder = real.parent().unwrap();
        let mut setup = Setup::new(None, Vec::new());
        setup.dropped(folder);
        assert!(
            setup.can_continue(),
            "{:?}",
            setup.report.map(|r| r.lines())
        );
        setup.take_continue(|_| Err("the disk is full".to_owned()));
        assert_eq!(setup.outcome, None);
        assert!(
            setup
                .trouble
                .as_deref()
                .is_some_and(|t| t.contains("the disk is full"))
        );
        let mut kept = None;
        setup.take_continue(|path| {
            kept = Some(path.to_path_buf());
            Ok(())
        });
        assert_eq!(setup.outcome, Some(Outcome::Continue));
        assert!(kept.is_some_and(|p| p.is_file()));
    }

    /// **BROWSE asks once, and the folder the dialog chose is checked as a
    /// dropped one is** (the owner, checklist 17: "we should add a file
    /// browser"); a dialog closed changes nothing, and one that could not
    /// open says why. It opens in the folder the field names, or the
    /// nearest above it that is there.
    #[test]
    fn browse_fills_the_field_from_the_dialog() {
        let dir = scratch("browse");
        let mut setup = Setup::new(None, Vec::new());
        assert_eq!(setup.browse_from(), None, "an empty field names no folder");
        setup.browse();
        assert!(setup.browse_wanted);
        // As the window takes it: the dialog open.
        setup.browse_wanted = false;
        setup.browsing = true;
        setup.browse();
        assert!(!setup.browse_wanted, "one dialog at a time");
        setup.chosen(Chosen::Cancelled);
        assert!(!setup.browsing);
        assert!(setup.field.is_empty() && setup.report.is_none() && setup.trouble.is_none());
        setup.chosen(Chosen::Unavailable("no dialog here".to_owned()));
        assert!(
            setup
                .trouble
                .as_deref()
                .is_some_and(|t| t.contains("no dialog here"))
        );
        setup.chosen(Chosen::Folder(dir.clone()));
        assert_eq!(setup.field, dir.display().to_string());
        assert_eq!(
            setup.report.as_ref().map(|r| r.archive.clone()),
            Some(dir.join(install::ARCHIVE))
        );
        assert!(setup.trouble.is_none(), "a check clears the last trouble");
        setup.field = format!("\"{}\"", dir.join(install::ARCHIVE).join("x").display());
        assert_eq!(
            setup.browse_from(),
            Some(dir.clone()),
            "the nearest folder there"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
