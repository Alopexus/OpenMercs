//! **Android** (the android lane, 2026-11-26): the activity's entry into the
//! client, built only for `target_os = "android"`.
//!
//! The APK's native library is this crate's code built as a cdylib by
//! `crates/mercs-client-android` (outside the workspace, so the desktop build
//! never compiles it). NativeActivity calls [`android_main`], which:
//!
//! - sends stdout and stderr, which Android throws away, to logcat a line at
//!   a time (tag `mercs-client`), so every `println!` the client already
//!   prints is read with `adb logcat -s mercs-client`;
//! - keeps the activity's [`AndroidApp`] for [`app`] (winit's event loop is
//!   built from it: `crate::new_event_loop`);
//! - gives the client the paths a desktop has: the working folder, `HOME`,
//!   `XDG_DATA_HOME` (the saves and settings) and `TMPDIR` in the app's
//!   internal storage; `MERCS_PRJ` found under the app's external files
//!   folder, where `adb push` puts the player's install tree;
//! - reads `env.txt` from the external files folder, `NAME=value` a line,
//!   for the levers a desktop run takes from its environment;
//! - names `files/bundled` in the internal storage as the folder a copied
//!   build carries beside its executable (`crate::bundled`, phase C:
//!   `tools/android/push-bundled.sh` fills it), and the Smacker helper
//!   `MERCS_SMACKER_HELPER` as `libmercs_smacker.so` in the app's native
//!   library folder (ADR 0026's separate process; Android lets an app run a
//!   program only from there);
//! - keeps the screen on while the activity's window is in front;
//! - hides the system bars, the navigation bar with the status bar, in
//!   immersive sticky mode ([`hide_system_bars`]), at the start and again
//!   whenever the window regains its focus;
//! - gives the client Android's back ([`back_key`], [`back_as_escape`]):
//!   the game's own back, never the activity's;
//! - ends the process when the activity is destroyed under the client
//!   ([`mercs_activity_on_create`]), so a later launch starts afresh;
//!
//! then runs the client's own `main`.

use std::ffi::{CString, c_char, c_void};
use std::io::{BufRead, BufReader};
use std::os::fd::FromRawFd;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use winit::platform::android::activity::{AndroidApp, WindowManagerFlags};

static APP: OnceLock<AndroidApp> = OnceLock::new();

/// The activity, for winit's event loop. Set before the client's `main`.
pub fn app() -> AndroidApp {
    APP.get()
        .expect("android_main keeps the activity before the client starts")
        .clone()
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: i32, tag: *const c_char, text: *const c_char) -> i32;
}

unsafe extern "C" {
    fn pipe(fds: *mut i32) -> i32;
    fn dup2(old: i32, new: i32) -> i32;
}

/// `ANDROID_LOG_INFO`.
const LOG_INFO: i32 = 4;

/// The longest piece of a console line one logcat entry is given: logcat
/// keeps about 4 KB of an entry and drops the rest (the lit split's line,
/// the sky's, the census's), so a longer line goes as several entries.
const LOGCAT_PIECE: usize = 3800;

/// A console line into logcat: whole where it fits, else in pieces of at
/// most [`LOGCAT_PIECE`] bytes, each cut after a `", "` where one falls in
/// it, every piece after the first beginning `"+ "`.
fn log_line(line: &str) {
    let mut rest = line;
    let mut first = true;
    loop {
        let (piece, more) = if rest.len() <= LOGCAT_PIECE {
            (rest, "")
        } else {
            let mut cut = LOGCAT_PIECE;
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            let cut = rest[..cut].rfind(", ").map_or(cut, |at| at + 2);
            rest.split_at(cut)
        };
        if first {
            log_entry(piece);
        } else {
            log_entry(&format!("+ {piece}"));
        }
        first = false;
        if more.is_empty() {
            break;
        }
        rest = more;
    }
}

fn log_entry(entry: &str) {
    let text = CString::new(entry.replace('\0', " ")).unwrap_or_default();
    // SAFETY: both pointers are NUL-terminated strings that outlive the call.
    unsafe {
        __android_log_write(LOG_INFO, c"mercs-client".as_ptr(), text.as_ptr());
    }
}

/// stdout and stderr into logcat: a pipe over both, read by a thread that
/// writes each line (Rust's stdout is line-buffered, so lines arrive whole).
fn console_to_logcat() {
    let mut fds = [0i32; 2];
    // SAFETY: `fds` has room for the two descriptors pipe(2) writes.
    if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
        log_line("android: no pipe for the console; stdout and stderr are lost");
        return;
    }
    // SAFETY: 1 and 2 are this process's stdout and stderr; dup2 replaces
    // them with the pipe's write end.
    unsafe {
        dup2(fds[1], 1);
        dup2(fds[1], 2);
    }
    // SAFETY: the read end is ours alone from here.
    let reader = unsafe { std::fs::File::from_raw_fd(fds[0]) };
    let spawned = std::thread::Builder::new()
        .name("console-to-logcat".into())
        .spawn(move || {
            for line in BufReader::new(reader).lines() {
                match line {
                    Ok(line) => log_line(&line),
                    Err(_) => break,
                }
            }
        });
    if spawned.is_err() {
        log_line("android: no thread for the console");
    }
}

/// Set an environment variable unless the environment already has it.
fn set_default(name: &str, value: &Path) {
    if std::env::var_os(name).is_none() {
        // SAFETY: called before the client starts any thread of its own (the
        // console's thread reads no environment).
        unsafe { std::env::set_var(name, value) };
    }
}

/// The first `MW2.PRJ` (any case) under `dir`, a few folders deep.
fn find_prj(dir: &Path, depth: u32) -> Option<PathBuf> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            // A folder `adb push` made under Android/data belongs to the
            // shell user: the app may not be let in (seen on the owner's
            // LineageOS 23.2). The internal storage has no such question.
            println!("android: cannot read {}: {error}", dir.display());
            return None;
        }
    };
    let mut folders = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            folders.push(path);
        } else if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("MW2.PRJ"))
        {
            return Some(path);
        }
    }
    folders.sort();
    if depth == 0 {
        return None;
    }
    folders
        .iter()
        .find_map(|folder| find_prj(folder, depth - 1))
}

/// `NAME=value` lines from `env.txt` in the external files folder (`#` a
/// comment), set unless already set.
fn read_env_file(external: &Path) {
    let path = external.join("env.txt");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((name, value)) = line.split_once('=') {
            println!(
                "android: {} sets {}={}",
                path.display(),
                name.trim(),
                value.trim()
            );
            set_default(name.trim(), Path::new(value.trim()));
        }
    }
}

fn set_paths(app: &AndroidApp) {
    let internal = app.internal_data_path();
    let external = app.external_data_path();
    println!("android: internal storage {internal:?}, external files {external:?}");
    // A launcher-managed game uses the selected private import. Leave external
    // overrides and the manually pushed folder to standalone developer builds.
    let managed = std::env::var_os("MERCS_ANDROID_MANAGED").is_some();
    if !managed && let Some(external) = &external {
        read_env_file(external);
    }
    if let Some(dir) = &internal {
        if let Err(error) = std::env::set_current_dir(dir) {
            println!("android: could not work in {}: {error}", dir.display());
        }
        for (name, value) in crate::machine::paths::android_defaults(dir) {
            let _ = std::fs::create_dir_all(&value);
            set_default(name, &value);
        }
        let fallback = if managed {
            "no-release-data"
        } else {
            "bundled"
        };
        let bundled = std::env::var_os("MERCS_ANDROID_BUNDLE")
            .map_or_else(|| dir.join(fallback), PathBuf::from);
        if managed && !bundled.is_dir() {
            println!("android: no compatible signed game data selected");
        } else if !bundled.is_dir() {
            println!(
                "android: no {}: the remade data is not here (tools/android/push-bundled.sh)",
                bundled.display()
            );
        }
        crate::bundled::set_android_folder(bundled);
    }
    smacker_helper(app);
    // The install tree: the internal storage first (copied in with
    // `run-as`, the app's own files), then the external files folder.
    if std::env::var_os("MERCS_PRJ").is_none() {
        let found = [internal.as_deref(), external.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|dir| find_prj(dir, 6));
        match found {
            Some(prj) => {
                println!("android: MERCS_PRJ={}", prj.display());
                set_default("MERCS_PRJ", &prj);
            }
            None => println!(
                "android: no MW2.PRJ under {internal:?} or {external:?}: copy the install tree in \
                 (tools/android/push-game-data.sh)"
            ),
        }
    }
}

/// **An app run on the loop, given `resumed` at its run's start** where the
/// activity's window is already there (`crate::RunOnScreen`): winit's
/// Android backend says `resumed` only when the window arrives, which a
/// second run on the loop never sees. A `resumed` winit then sends without
/// a `suspended` between is not passed on twice.
pub struct ResumeAtStart<'a, A> {
    app: &'a mut A,
    /// The app was told `resumed` and not since `suspended`.
    on_screen: bool,
}

impl<'a, A> ResumeAtStart<'a, A> {
    pub fn new(app: &'a mut A) -> Self {
        Self {
            app,
            on_screen: false,
        }
    }
}

impl<A: winit::application::ApplicationHandler> winit::application::ApplicationHandler
    for ResumeAtStart<'_, A>
{
    fn new_events(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        cause: winit::event::StartCause,
    ) {
        self.app.new_events(event_loop, cause);
        if cause == winit::event::StartCause::Init
            && !self.on_screen
            && app().native_window().is_some()
        {
            println!("android: the window is already here: this run starts resumed");
            self.on_screen = true;
            self.app.resumed(event_loop);
        }
    }

    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if !self.on_screen {
            self.on_screen = true;
            hide_system_bars("a new window");
            self.app.resumed(event_loop);
        }
    }

    fn user_event(&mut self, event_loop: &winit::event_loop::ActiveEventLoop, event: ()) {
        self.app.user_event(event_loop, event);
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        if matches!(event, winit::event::WindowEvent::Focused(true)) {
            hide_system_bars("the focus regained");
        }
        self.app.window_event(event_loop, window_id, event);
    }

    fn device_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        self.app.device_event(event_loop, device_id, event);
    }

    fn about_to_wait(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        self.app.about_to_wait(event_loop);
    }

    fn suspended(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        self.on_screen = false;
        self.app.suspended(event_loop);
    }

    fn exiting(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        self.app.exiting(event_loop);
    }

    fn memory_warning(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        self.app.memory_warning(event_loop);
    }
}

/// `KeyEvent.KEYCODE_BACK`, as winit hands it on: no key code of its own,
/// the Android code kept.
const BACK: winit::keyboard::PhysicalKey =
    winit::keyboard::PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Android(4));

/// **Android's back** (the back-pause lane, 2026-12-04, the owner's word:
/// "back on android should open the pause menu"): the key event of the back
/// key, or of the back gesture, pressed or released.
///
/// The gesture arrives as the key because the manifest opts out of
/// predictive back (`android:enableOnBackInvokedCallback="false"`): under
/// targetSdk 36 on Android 16 the gesture otherwise goes to the activity's
/// own `OnBackInvokedCallback`, which a NativeActivity cannot replace without
/// Java of its own, and which finishes the activity. winit marks every key
/// but the volume's handled, so a back the client reads is consumed: the
/// activity never sees it and never finishes on it.
pub fn back_key(event: &winit::event::WindowEvent) -> Option<&winit::event::KeyEvent> {
    match event {
        winit::event::WindowEvent::KeyboardInput { event, .. } if event.physical_key == BACK => {
            Some(event)
        }
        _ => None,
    }
}

/// **Back as `Escape`**, for an app whose back is the keyboard's `Escape`
/// (a flight: the mission menu opens, and back again resumes or goes up a
/// page, as `Escape` does; a notice). Any other event is passed as it is.
pub fn back_as_escape(mut event: winit::event::WindowEvent) -> winit::event::WindowEvent {
    if let winit::event::WindowEvent::KeyboardInput { event: key, .. } = &mut event
        && key.physical_key == BACK
    {
        key.physical_key = winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape);
        key.logical_key = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape);
    }
    event
}

/// **`MERCS_ANDROID_BARS`**: the system bars over the game (plan item 2b,
/// the navbar lane, 2026-12-04).
///
/// - unset or `hide`: **immersive sticky**: the navigation bar and the status
///   bar hidden; a swipe in from an edge shows them for a moment over the
///   game, and they hide again by themselves. On API 30 and later through the
///   window's `WindowInsetsController` (`hide(systemBars())`,
///   `BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE`); on 26 to 29 through the decor
///   view's system UI flags ([`IMMERSIVE_STICKY_FLAGS`]).
/// - `legacy`: the system UI flags whatever the phone's level, to fly the
///   API 26-29 path on a newer phone (Android still honours them).
/// - `off`: the bars as the manifest's theme leaves them (the status bar
///   hidden, the navigation bar shown), as before this lever.
///
/// Read at each setting, so an `env.txt` line takes effect at the launch.
pub const BARS_LEVER: &str = "MERCS_ANDROID_BARS";

/// How [`BARS_LEVER`] asks the bars to be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bars {
    /// Immersive sticky, by the newest way the phone has.
    Hide,
    /// Immersive sticky by the system UI flags (API 26-29's way).
    Legacy,
    /// Left as the theme has them.
    Off,
}

fn bars_lever() -> Bars {
    match std::env::var(BARS_LEVER).as_deref() {
        Ok("off") => Bars::Off,
        Ok("legacy") => Bars::Legacy,
        _ => Bars::Hide,
    }
}

/// `View.SYSTEM_UI_FLAG_*` for immersive sticky on API 26-29: the bars
/// hidden (`HIDE_NAVIGATION` 0x2, `FULLSCREEN` 0x4), shown for a moment by a
/// swipe (`IMMERSIVE_STICKY` 0x1000), and the window laid out as if they
/// were gone (`LAYOUT_STABLE` 0x100, `LAYOUT_HIDE_NAVIGATION` 0x200,
/// `LAYOUT_FULLSCREEN` 0x400), so a swipe's bars cover the game without
/// resizing its surface.
const IMMERSIVE_STICKY_FLAGS: i32 = 0x1000 | 0x2 | 0x4 | 0x100 | 0x200 | 0x400;

/// `WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE` (API 30).
const BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE: i32 = 2;

/// **The system bars hidden, immersive sticky** ([`BARS_LEVER`]), `why`
/// named in the log: at the start, on a new window and whenever the window
/// regains its focus (after the notification shade, another app, the home
/// screen), since a bar shown by the system may stay until then.
///
/// A view must be touched on the activity's UI thread (Android throws
/// `CalledFromWrongThreadException` otherwise), so the calls are handed to
/// it by android-activity's `run_on_java_main_thread` (an eventfd on the
/// Java main thread's looper): plain JNI, no Java of our own in the APK.
/// They run there a moment later; this returns at once.
pub fn hide_system_bars(why: &'static str) {
    let lever = bars_lever();
    if lever == Bars::Off {
        return;
    }
    let Some(app) = APP.get() else {
        return;
    };
    let on_ui_thread = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        match system_bars_on_ui_thread(&on_ui_thread, lever) {
            Ok(how) => println!("android: system bars hidden on {why} ({how})"),
            Err(error) => println!("android: the system bars were not hidden on {why}: {error}"),
        }
    }));
}

/// [`hide_system_bars`]'s JNI calls, on the UI thread (already attached to
/// the VM: the guard detaches nothing), in a local frame of their own since
/// the looper's callback returns to no Java caller that would free them.
fn system_bars_on_ui_thread(app: &AndroidApp, lever: Bars) -> Result<String, String> {
    use jni::objects::{JObject, JValue};
    // SAFETY: the pointers are the activity's JavaVM and its Activity
    // object (android-activity's global reference), valid while it lives.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let answer = env.with_local_frame(16, |env| -> jni::errors::Result<String> {
        let sdk = env
            .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()?;
        let window = env
            .call_method(&activity, "getWindow", "()Landroid/view/Window;", &[])?
            .l()?;
        if sdk >= 30 && lever == Bars::Hide {
            // Laid out under the bars (already so from API 35, where the
            // system makes every window edge to edge), so the bars a swipe
            // shows cover the game rather than resize it.
            env.call_method(
                &window,
                "setDecorFitsSystemWindows",
                "(Z)V",
                &[JValue::Bool(0)],
            )?;
            let controller = env
                .call_method(
                    &window,
                    "getInsetsController",
                    "()Landroid/view/WindowInsetsController;",
                    &[],
                )?
                .l()?;
            if !controller.is_null() {
                let bars = env
                    .call_static_method("android/view/WindowInsets$Type", "systemBars", "()I", &[])?
                    .i()?;
                env.call_method(
                    &controller,
                    "setSystemBarsBehavior",
                    "(I)V",
                    &[JValue::Int(BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE)],
                )?;
                env.call_method(&controller, "hide", "(I)V", &[JValue::Int(bars)])?;
                return Ok(format!("the insets controller, API {sdk}"));
            }
        }
        let decor = env
            .call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?
            .l()?;
        env.call_method(
            &decor,
            "setSystemUiVisibility",
            "(I)V",
            &[JValue::Int(IMMERSIVE_STICKY_FLAGS)],
        )?;
        Ok(format!("the system UI flags, API {sdk}"))
    });
    if env.exception_check().unwrap_or(false) {
        // The Java exception's own lines go to logcat (System.err).
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    answer.map_err(|e| e.to_string())
}

/// The name the APK gives ADR 0026's Smacker helper: a program, named as a
/// library so the installer extracts it, executable, into the native
/// library folder (`build-apk.ps1` adds it beside `libmain.so`).
const SMACKER_LIBRARY: &str = "libmercs_smacker.so";

/// **`MERCS_SMACKER_HELPER`**, unless set: the helper in the app's native
/// library folder (`ApplicationInfo.nativeLibraryDir`, asked through JNI),
/// the one place an app built for a recent Android may run a program from.
fn smacker_helper(app: &AndroidApp) {
    if std::env::var_os("MERCS_SMACKER_HELPER").is_some() {
        return;
    }
    match native_library_dir(app).map(|dir| dir.join(SMACKER_LIBRARY)) {
        Some(helper) if helper.is_file() => {
            println!("android: MERCS_SMACKER_HELPER={}", helper.display());
            set_default("MERCS_SMACKER_HELPER", &helper);
        }
        Some(helper) => println!(
            "android: no Smacker helper at {}: the briefings' videos will not play",
            helper.display()
        ),
        None => println!("android: the native library folder is unknown: no Smacker helper"),
    }
}

/// The app's native library folder, from its `ApplicationInfo` (on this
/// thread, which android-activity attached to the VM).
fn native_library_dir(app: &AndroidApp) -> Option<PathBuf> {
    use jni::objects::{JObject, JString};
    // SAFETY: the pointers are the activity's JavaVM and its Activity
    // object, both valid while the activity lives, which it does here.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut ask = || -> jni::errors::Result<String> {
        let info = env
            .call_method(
                &activity,
                "getApplicationInfo",
                "()Landroid/content/pm/ApplicationInfo;",
                &[],
            )?
            .l()?;
        let dir: JString = env
            .get_field(&info, "nativeLibraryDir", "Ljava/lang/String;")?
            .l()?
            .into();
        Ok(env.get_string(&dir)?.into())
    };
    let answer = ask();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    answer.ok().map(PathBuf::from)
}

/// NativeActivity's entry (android-activity calls it on the activity's own
/// thread): the console, the activity, the paths, then the client's `main`.
#[unsafe(no_mangle)]
pub fn android_main(app: AndroidApp) {
    console_to_logcat();
    println!("android: mercs-client starting, pid {}", std::process::id());
    set_paths(&app);
    // **The screen stays on while the client is in front**, as a game's
    // does: a pad's input may not count as the user's activity, and the
    // screen timing out locks the phone, which ends a flight (and a census
    // run) behind the lock screen. Android drops the flag with the window.
    app.set_window_flags(
        WindowManagerFlags::KEEP_SCREEN_ON,
        WindowManagerFlags::empty(),
    );
    let _ = APP.set(app);
    hide_system_bars("the start");
    // The thread that steps and draws, kept to `MERCS_ANDROID_CORES` where
    // it names any (`cpu_hint`).
    crate::cpu_hint::pin_this_thread();
    // The pad from the activity's input (`pad_android`), as the pad layer's
    // second source: gilrs has no Android backend.
    crate::pad_android::install();
    let code = match std::panic::catch_unwind(crate::main) {
        Ok(()) => {
            println!("android: the client's main returned; the process ends");
            0
        }
        Err(_) => {
            println!(
                "android: the client's main panicked (its message is above); the process ends"
            );
            1
        }
    };
    // **Quitting ends the process** (the owner, 2026-11-27: "quitting should
    // close the app's process"). Returning alone finishes the activity, but
    // Android keeps the process cached, and a launch into it would run this
    // again over the first run's statics (the activity kept in `APP`, winit
    // refusing a second event loop). The console's thread is given a moment
    // to hand the last lines to logcat first.
    //
    // **The activity finished first** (phase B, 2026-11-27): android-activity
    // finishes it only after this returns, which `exit` never lets happen,
    // and a process gone with its activity still in front is one Android
    // restarts: a self-test ran five times over from the same `env.txt`.
    QUITTING.store(true, Ordering::SeqCst);
    finish_activity(code == 0);
    std::thread::sleep(std::time::Duration::from_millis(200));
    std::process::exit(code);
}

/// `Activity.finish()` through JNI on this thread (attached by
/// android-activity), so the system lets the activity go with the process.
fn finish_activity(clean_exit: bool) {
    let Some(app) = APP.get() else {
        return;
    };
    // SAFETY: the pointers are the activity's JavaVM and its Activity
    // object, both valid while the activity lives, which it does here.
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
    if clean_exit {
        // Activity.RESULT_OK lets the launcher distinguish a normal return.
        if env
            .call_method(
                &activity,
                "setResult",
                "(I)V",
                &[jni::objects::JValue::Int(-1)],
            )
            .is_err()
        {
            let _ = env.exception_clear();
        }
    }
    match env.call_method(&activity, "finish", "()V", &[]) {
        Ok(_) => println!("android: the activity finished"),
        Err(error) => {
            let _ = env.exception_clear();
            println!("android: the activity could not be finished: {error}");
        }
    }
}

/// The client is quitting by itself ([`android_main`]'s end): it finished
/// the activity and ends the process; the activity's destruction is its own.
static QUITTING: AtomicBool = AtomicBool::new(false);

/// android-activity's `onDestroy` callback, kept when ours replaces it
/// ([`mercs_activity_on_create`]).
static THEIR_ON_DESTROY: OnceLock<unsafe extern "C" fn(*mut NativeActivityHead)> = OnceLock::new();

/// The head of the NDK's `ANativeActivity` (`<android/native_activity.h>`):
/// its first member, the callbacks, is all that is read here.
#[repr(C)]
pub struct NativeActivityHead {
    callbacks: *mut NativeActivityCallbacksHead,
}

/// The head of the NDK's `ANativeActivityCallbacks`, up to `onDestroy`, in
/// the header's order (the members after it are left as they are).
#[repr(C)]
struct NativeActivityCallbacksHead {
    on_start: Option<unsafe extern "C" fn(*mut NativeActivityHead)>,
    on_resume: Option<unsafe extern "C" fn(*mut NativeActivityHead)>,
    on_save_instance_state:
        Option<unsafe extern "C" fn(*mut NativeActivityHead, *mut usize) -> *mut c_void>,
    on_pause: Option<unsafe extern "C" fn(*mut NativeActivityHead)>,
    on_stop: Option<unsafe extern "C" fn(*mut NativeActivityHead)>,
    on_destroy: Option<unsafe extern "C" fn(*mut NativeActivityHead)>,
}

unsafe extern "C" {
    /// android-activity's entry, which NativeActivity calls by default.
    fn ANativeActivity_onCreate(
        activity: *mut NativeActivityHead,
        saved_state: *mut c_void,
        saved_state_size: usize,
    );
    fn _exit(status: i32) -> !;
}

/// **The activity's entry** (the back-pause lane, 2026-12-04), named to
/// NativeActivity by the manifest's `android.app.func_name`:
/// android-activity's own `ANativeActivity_onCreate`, then its `onDestroy`
/// replaced by [`on_destroy`].
///
/// **Why: a launch after the activity was destroyed hung** ("OpenMercs
/// isn't responding"). android-activity's `onDestroy` holds the Java main
/// thread until `android_main` returns, and winit's Android loop passes the
/// destruction on to no app (`MainEvent::Destroy` is a "TODO" there), so the
/// client ran on with no activity and the main thread waited for ever: the
/// process lived on, and the next launch's activity, created on that thread,
/// never started.
///
/// # Safety
///
/// Called by NativeActivity alone, on the Java main thread, with the
/// activity it is creating.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mercs_activity_on_create(
    activity: *mut NativeActivityHead,
    saved_state: *mut c_void,
    saved_state_size: usize,
) {
    // SAFETY: NativeActivity's own arguments, passed on unchanged; the
    // callbacks are the activity's, which android-activity has just set and
    // which only this thread touches.
    unsafe {
        ANativeActivity_onCreate(activity, saved_state, saved_state_size);
        let callbacks = (*activity).callbacks;
        if callbacks.is_null() {
            return;
        }
        if let Some(theirs) = (*callbacks).on_destroy {
            let _ = THEIR_ON_DESTROY.set(theirs);
        }
        (*callbacks).on_destroy = Some(on_destroy);
    }
}

/// **The activity destroyed**: by the client's own quit, android-activity's
/// callback as before (it waits for `android_main`, which ends the process);
/// otherwise (the task swiped away, the system's recreation, a finish from
/// elsewhere) **the process ends here**, as quitting ends it: the client
/// cannot go on without its activity, nor start again in this process (the
/// statics of the first run, winit's one event loop). Ended at once, with no
/// handlers run: the other threads are mid-frame.
unsafe extern "C" fn on_destroy(activity: *mut NativeActivityHead) {
    if QUITTING.load(Ordering::SeqCst) {
        if let Some(theirs) = THEIR_ON_DESTROY.get() {
            // SAFETY: android-activity's own callback, given NativeActivity's
            // own argument.
            unsafe { theirs(activity) };
        }
        return;
    }
    log_line(
        "android: the activity was destroyed under the client (not by its own quit); the process \
         ends, so the next launch starts afresh",
    );
    // SAFETY: `_exit` takes any status and does not return.
    unsafe { _exit(0) }
}

/// SAF has already staged bounded, ordinary files. Run the game's validators
/// in the launcher process without starting the renderer or opening a career.
/// A null result is a failed check. Java receives only a local status report.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_openmercs_review_gl1_Launcher_validate(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    path: jni::objects::JString<'_>,
    music: jni::sys::jboolean,
) -> jni::sys::jstring {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let raw: String = env.get_string(&path).ok()?.into();
        let path = Path::new(&raw);
        let message = if music != 0 {
            let found = crate::music::originals::scan(path);
            if found.tracks.is_empty() || found.refused.is_some() {
                return None;
            }
            for track in found.tracks.values() {
                crate::music::originals::open(&track.path).ok()?;
            }
            format!("Original soundtrack: {} of 21 tracks", found.tracks.len())
        } else {
            let report = crate::install::check(path);
            if !report.usable() {
                return None;
            }
            report.lines().join("\n")
        };
        Some(env.new_string(message).ok()?.into_raw())
    }));
    result.ok().flatten().unwrap_or(std::ptr::null_mut())
}

/// Older Android releases can lack an Ed25519 provider. Reuse the existing
/// ring-backed verifier, with exactly the raw bytes signed by the packer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_openmercs_review_gl1_Trust_verifyNative(
    env: jni::JNIEnv<'_>,
    _class: jni::objects::JClass<'_>,
    key: jni::objects::JByteArray<'_>,
    data: jni::objects::JByteArray<'_>,
    signature: jni::objects::JByteArray<'_>,
) -> jni::sys::jboolean {
    let verify = || -> Option<bool> {
        let key: [u8; 32] = env.convert_byte_array(key).ok()?.try_into().ok()?;
        let signature: [u8; 64] = env.convert_byte_array(signature).ok()?.try_into().ok()?;
        let data = env.convert_byte_array(data).ok()?;
        Some(mercs_net::identity::verify(&key, &data, &signature))
    };
    u8::from(verify().unwrap_or(false))
}

/// Use the current activity to ask Android for a browser on explicit activation.
pub fn open_credits_site() {
    use jni::objects::{JObject, JValue};
    let app = app();
    // SAFETY: AndroidApp owns the VM and activity global reference during the call.
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
        let url = env.new_string(mercs_shell::about::WEBSITE)?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&url)],
            )?
            .l()?;
        let view = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&view), JValue::Object(&uri)],
        )?;
        env.call_method(
            &activity,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
    if result.is_err() {
        // An Android installation need not have a browser.
        let _ = env.exception_clear();
    }
}

/// **`MERCS_ANDROID_KEYBOARD`**: `own` types the touch shell's fields with
/// the game's own keys rather than the phone's keyboard (ADR 0316). The
/// launcher's *Built-in keyboard* sets it; a developer's `env.txt` may.
pub const KEYBOARD_LEVER: &str = "MERCS_ANDROID_KEYBOARD";

/// **The phone's own keyboard** for the touch shell's fields
/// ([`crate::osk_system`]), unless [`KEYBOARD_LEVER`] chose the game's.
pub fn system_entry() -> Option<crate::osk_system::Shared> {
    if std::env::var(KEYBOARD_LEVER).as_deref() == Ok("own") {
        return None;
    }
    APP.get()?;
    Some(crate::osk_system::Shared::new(SystemEntry::default()))
}

/// **The game activity's text entry** (`Game.java`'s `textEntryOpen`,
/// `textEntryTake` and `textEntryClose`, which hand over to
/// `TextEntry.java`), called by name on the activity from the client's own
/// thread. The activity never calls back: in the game's process the library
/// is NativeActivity's, not `System.loadLibrary`'s, so a Java `native`
/// method there would have no binding. An activity without the methods (a
/// developer's APK on plain NativeActivity) refuses the first open, and the
/// game's own keys open from then on.
#[derive(Default)]
struct SystemEntry {
    /// Why the activity cannot give an entry, once it has failed to.
    broken: Option<String>,
}

impl crate::osk_system::Entry for SystemEntry {
    fn open(&mut self, request: &crate::osk_system::Request) -> Result<(), String> {
        use jni::objects::JValue;
        if let Some(why) = &self.broken {
            return Err(why.clone());
        }
        let limit = request
            .limit
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(0);
        let shown = with_activity(|env, activity| {
            let label = env.new_string(&request.label)?;
            let text = env.new_string(&request.text)?;
            env.call_method(
                activity,
                "textEntryOpen",
                "(ILjava/lang/String;Ljava/lang/String;III)Z",
                &[
                    JValue::Int(i32::try_from(request.serial).unwrap_or(i32::MAX)),
                    JValue::Object(&label),
                    JValue::Object(&text),
                    JValue::Int(request.kind.code()),
                    JValue::Int(crate::osk_system::action_code(request.action)),
                    JValue::Int(limit),
                ],
            )?
            .z()
        });
        match shown {
            Ok(true) => Ok(()),
            Ok(false) => Err("the activity's thread did not take the entry".into()),
            Err(why) => {
                self.broken = Some(why.clone());
                Err(why)
            }
        }
    }

    fn take(&mut self) -> Result<Vec<crate::osk_system::Note>, String> {
        use jni::objects::{JObjectArray, JString};
        let words = with_activity(|env, activity| {
            let array: JObjectArray = env
                .call_method(activity, "textEntryTake", "()[Ljava/lang/String;", &[])?
                .l()?
                .into();
            let length = env.get_array_length(&array)?;
            let mut words = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
            for index in 0..length {
                let word = env.get_object_array_element(&array, index)?;
                if word.is_null() {
                    words.push(String::new());
                } else {
                    let word = JString::from(word);
                    words.push(env.get_string(&word)?.into());
                    env.delete_local_ref(word)?;
                }
            }
            Ok(words)
        })?;
        crate::osk_system::notes_from(&words)
    }

    fn close(&mut self, serial: u32) {
        use jni::objects::JValue;
        let _ = with_activity(|env, activity| {
            env.call_method(
                activity,
                "textEntryClose",
                "(I)V",
                &[JValue::Int(i32::try_from(serial).unwrap_or(i32::MAX))],
            )?;
            Ok(())
        });
    }
}

/// `f` with the activity, on this thread (attached to the VM for good: the
/// shell asks every frame while an entry is up), in a local frame of its
/// own; a Java exception is described to logcat (no text of a field's is in
/// one) and cleared, and becomes the error.
fn with_activity<T>(
    f: impl FnOnce(&mut jni::JNIEnv, &jni::objects::JObject) -> jni::errors::Result<T>,
) -> Result<T, String> {
    let app = APP.get().ok_or_else(|| "no activity".to_owned())?;
    // SAFETY: the pointers are the activity's JavaVM and its Activity
    // object (android-activity's global reference), valid while it lives.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm
        .attach_current_thread_permanently()
        .map_err(|e| e.to_string())?;
    let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(16, |env| f(env, &activity));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.map_err(|e| e.to_string())
}

/// A short tick for group changes, cruise and holds. A tablet may have no motor.
pub fn touch_tick() {
    use jni::objects::{JObject, JValue};
    let app = app();
    // SAFETY: AndroidApp owns the VM and activity global for the duration of this call.
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
        let name = env.new_string("vibrator")?;
        let motor = env
            .call_method(
                &activity,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        if !motor.is_null() {
            env.call_method(motor, "vibrate", "(J)V", &[JValue::Long(8)])?;
        }
        Ok(())
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
}
