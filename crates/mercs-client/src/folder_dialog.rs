//! **A folder chosen in the system's own dialog**, for the first-run
//! setup's BROWSE (the owner, checklist 17, 2026-11-12: "we should add a
//! file browser for this function rather than expecting the user to just
//! copy and paste the path here").
//!
//! The dialog runs on a thread of its own ([`choose`]), so the window that
//! asked keeps drawing and its event loop never waits inside the dialog's;
//! the answer comes back on a channel. On Windows it is Explorer's folder
//! picker (`IFileOpenDialog` with `FOS_PICKFOLDERS`), owned by the asking
//! window, through COM calls written here as the client's other Windows
//! calls are (no new dependency). On a Mac it is the Finder's `choose
//! folder`; elsewhere `zenity` or `kdialog`, whichever is installed.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// What the dialog came back with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    Folder(PathBuf),
    /// The player closed it without choosing.
    Cancelled,
    /// No dialog could be shown, and why.
    Unavailable(String),
}

/// **Open the dialog on a thread of its own**: `owner` the asking window's
/// handle where the system has one (the dialog stays over it and the window
/// takes no input while it is open), `start` a folder to open in where it
/// exists. The answer arrives on the channel once.
#[must_use]
pub fn choose(owner: Option<isize>, title: &str, start: Option<&Path>) -> Receiver<Chosen> {
    pick(owner, title, start, Kind::Folder)
}

/// ZIP selection uses the same owned native dialog and cancellation channel.
#[must_use]
#[allow(dead_code)] // shared with the game, which only asks for folders
pub fn choose_zip(owner: Option<isize>, start: Option<&Path>) -> Receiver<Chosen> {
    pick(owner, "Choose an ADDONS ZIP", start, Kind::Zip)
}

#[allow(dead_code)] // shared by the shell and launcher
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Folder,
    Zip,
    Disc,
    /// A saved Mech design (`.omd`), for the working copy's IMPORT.
    Design,
}

impl Kind {
    /// The file type's name in the dialog's filter.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn named(self) -> &'static str {
        match self {
            Self::Disc => "Disc image",
            Self::Design => "OpenMercs design",
            _ => "ADDONS ZIP",
        }
    }
    /// The filter's pattern, as Explorer's dialog takes it.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn pattern(self) -> &'static str {
        match self {
            Self::Disc => "*.iso;*.mdf",
            Self::Design => "*.omd",
            _ => "*.zip",
        }
    }
    /// The same in both cases, for a dialog that matches case.
    #[cfg_attr(windows, allow(dead_code))]
    fn globs(self) -> &'static str {
        match self {
            Self::Disc => "*.iso *.ISO *.mdf *.MDF",
            Self::Design => "*.omd *.OMD",
            _ => "*.zip *.ZIP",
        }
    }
}

/// **A design file chosen** (the working copy's IMPORT DESIGN): the answer
/// is [`Chosen::Folder`] with the file's path.
#[allow(dead_code)]
pub fn choose_design(owner: Option<isize>, start: Option<&Path>) -> Receiver<Chosen> {
    pick(owner, "Import a design", start, Kind::Design)
}

#[allow(dead_code)]
pub fn choose_disc(owner: Option<isize>) -> Receiver<Chosen> {
    pick(owner, "Choose a Mercenaries ISO or MDF", None, Kind::Disc)
}

fn pick(owner: Option<isize>, title: &str, start: Option<&Path>, kind: Kind) -> Receiver<Chosen> {
    let (send, receive) = channel();
    let title = title.to_owned();
    let start = start.filter(|p| p.is_dir()).map(Path::to_path_buf);
    let spawned = std::thread::Builder::new()
        .name("folder dialog".to_owned())
        .spawn({
            let send = send.clone();
            move || {
                let _ = send.send(imp::choose(owner, &title, start.as_deref(), kind));
            }
        });
    if let Err(error) = spawned {
        let _ = send.send(Chosen::Unavailable(format!(
            "the dialog's thread did not start: {error}"
        )));
    }
    receive
}

#[cfg(windows)]
mod imp {
    use super::{Chosen, Kind};
    use std::ffi::c_void;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    /// `CLSID_FileOpenDialog`.
    const FILE_OPEN_DIALOG: Guid = Guid(
        0xDC1C_5A9C,
        0xE88A,
        0x4DDE,
        [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
    );
    /// `IID_IFileOpenDialog`.
    const I_FILE_OPEN_DIALOG: Guid = Guid(
        0xD57C_7288,
        0xD4AD,
        0x4768,
        [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
    );
    /// `IID_IShellItem`.
    const I_SHELL_ITEM: Guid = Guid(
        0x43826D1E,
        0xE718,
        0x42EE,
        [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE],
    );

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const FOS_PICKFOLDERS: u32 = 0x20;
    const FOS_FORCEFILESYSTEM: u32 = 0x40;
    const FOS_PATHMUSTEXIST: u32 = 0x800;
    const SIGDN_FILESYSPATH: u32 = 0x8005_8000;
    /// `HRESULT_FROM_WIN32(ERROR_CANCELLED)`, what `Show` says when the
    /// player closes the dialog.
    const CANCELLED: i32 = 0x8007_04C7_u32 as i32;

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            class: *const Guid,
            outer: *mut c_void,
            context: u32,
            interface: *const Guid,
            out: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(memory: *mut c_void);
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(
            path: *const u16,
            context: *mut c_void,
            interface: *const Guid,
            out: *mut *mut c_void,
        ) -> i32;
    }

    // The interfaces' tables, by slot: IUnknown's three, IModalWindow's
    // Show, then IFileDialog's in order (`shobjidl_core.h`).
    const RELEASE: usize = 2;
    const SHOW: usize = 3;
    const SET_OPTIONS: usize = 9;
    const GET_OPTIONS: usize = 10;
    const SET_FOLDER: usize = 12;
    const SET_TITLE: usize = 17;
    const GET_RESULT: usize = 20;
    /// IShellItem's GetDisplayName: IUnknown's three, BindToHandler,
    /// GetParent, then this.
    const GET_DISPLAY_NAME: usize = 5;

    /// One COM object, released when dropped.
    struct Object(*mut c_void);

    impl Object {
        /// The function in this slot of the object's table.
        ///
        /// # Safety
        /// The slot must hold a function of the type asked for.
        unsafe fn slot<F: Copy>(&self, slot: usize) -> F {
            // SAFETY: a COM object starts with a pointer to its table of
            // function pointers; the caller names the slot's type.
            unsafe {
                let table = *self.0.cast::<*const *const c_void>();
                std::mem::transmute_copy(&*table.add(slot))
            }
        }
    }

    impl Drop for Object {
        fn drop(&mut self) {
            // SAFETY: every COM object's slot 2 is Release.
            unsafe {
                let release: unsafe extern "system" fn(*mut c_void) -> u32 = self.slot(RELEASE);
                release(self.0);
            }
        }
    }

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn failed(what: &str, result: i32) -> Chosen {
        Chosen::Unavailable(format!("{what} failed (0x{:08X})", result as u32))
    }

    pub(super) fn choose(
        owner: Option<isize>,
        title: &str,
        start: Option<&Path>,
        kind: Kind,
    ) -> Chosen {
        // SAFETY: this thread's own apartment, ended below.
        let started = unsafe {
            CoInitializeEx(
                std::ptr::null_mut(),
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            )
        };
        if started < 0 {
            return failed("starting COM", started);
        }
        let chosen = dialog(owner, title, start, kind);
        // SAFETY: matched with the CoInitializeEx above; every object was
        // released inside `dialog`.
        unsafe { CoUninitialize() };
        chosen
    }

    fn dialog(owner: Option<isize>, title: &str, start: Option<&Path>, kind: Kind) -> Chosen {
        type Show = unsafe extern "system" fn(*mut c_void, isize) -> i32;
        type Options = unsafe extern "system" fn(*mut c_void, u32) -> i32;
        type GetOptions = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
        type SetFolder = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
        type SetTitle = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
        type GetResult = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
        type DisplayName = unsafe extern "system" fn(*mut c_void, u32, *mut *mut u16) -> i32;

        let mut made = std::ptr::null_mut();
        // SAFETY: the class and interface are the system's file dialog's;
        // the out pointer is written only on success.
        let result = unsafe {
            CoCreateInstance(
                &FILE_OPEN_DIALOG,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &I_FILE_OPEN_DIALOG,
                &mut made,
            )
        };
        if result < 0 || made.is_null() {
            return failed("making the folder dialog", result);
        }
        let dialog = Object(made);
        // SAFETY: each slot is IFileDialog's as `shobjidl_core.h` orders
        // them, called on the object it came from with live arguments.
        unsafe {
            let mut options = 0;
            let get_options: GetOptions = dialog.slot(GET_OPTIONS);
            get_options(dialog.0, &mut options);
            let set_options: Options = dialog.slot(SET_OPTIONS);
            let result = set_options(
                dialog.0,
                options
                    | FOS_FORCEFILESYSTEM
                    | FOS_PATHMUSTEXIST
                    | if kind != Kind::Folder {
                        0x1000 /* FOS_FILEMUSTEXIST */
                    } else {
                        FOS_PICKFOLDERS
                    },
            );
            if result < 0 {
                return failed("asking the dialog for folders", result);
            }
            // Keep both strings and the filter alive through Show.
            #[repr(C)]
            struct Filter {
                name: *const u16,
                spec: *const u16,
            }
            let name = wide(std::ffi::OsStr::new(kind.named()));
            let spec = wide(std::ffi::OsStr::new(kind.pattern()));
            let filter = Filter {
                name: name.as_ptr(),
                spec: spec.as_ptr(),
            };
            if kind != Kind::Folder {
                // IFileDialog::SetFileTypes follows IModalWindow::Show.
                let types: unsafe extern "system" fn(*mut c_void, u32, *const Filter) -> i32 =
                    dialog.slot(4);
                let result = types(dialog.0, 1, &filter);
                if result < 0 {
                    return failed("setting file filter", result);
                }
            }
            let title = wide(std::ffi::OsStr::new(title));
            let set_title: SetTitle = dialog.slot(SET_TITLE);
            set_title(dialog.0, title.as_ptr());
            if let Some(start) = start {
                let path = wide(start.as_os_str());
                let mut item = std::ptr::null_mut();
                if SHCreateItemFromParsingName(
                    path.as_ptr(),
                    std::ptr::null_mut(),
                    &I_SHELL_ITEM,
                    &mut item,
                ) >= 0
                    && !item.is_null()
                {
                    let item = Object(item);
                    let set_folder: SetFolder = dialog.slot(SET_FOLDER);
                    set_folder(dialog.0, item.0);
                }
            }
            let show: Show = dialog.slot(SHOW);
            let shown = show(dialog.0, owner.unwrap_or(0));
            if shown == CANCELLED {
                return Chosen::Cancelled;
            }
            if shown < 0 {
                return failed("showing the folder dialog", shown);
            }
            let mut item = std::ptr::null_mut();
            let get_result: GetResult = dialog.slot(GET_RESULT);
            let result = get_result(dialog.0, &mut item);
            if result < 0 || item.is_null() {
                return failed("reading the folder chosen", result);
            }
            let item = Object(item);
            let mut name = std::ptr::null_mut();
            let display_name: DisplayName = item.slot(GET_DISPLAY_NAME);
            let result = display_name(item.0, SIGDN_FILESYSPATH, &mut name);
            if result < 0 || name.is_null() {
                return failed("reading the folder's path", result);
            }
            let length = (0..).take_while(|&i| *name.add(i) != 0).count();
            let path = std::ffi::OsString::from_wide(std::slice::from_raw_parts(name, length));
            CoTaskMemFree(name.cast());
            Chosen::Folder(PathBuf::from(path))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Chosen, Kind};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    pub(super) fn choose(
        _owner: Option<isize>,
        title: &str,
        start: Option<&Path>,
        kind: Kind,
    ) -> Chosen {
        let mut tried = Vec::new();
        for mut command in commands(title, start, kind) {
            let program = command.get_program().to_string_lossy().into_owned();
            match command.stderr(Stdio::null()).output() {
                Ok(output) if output.status.success() => {
                    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                    return if path.is_empty() {
                        Chosen::Cancelled
                    } else {
                        Chosen::Folder(PathBuf::from(path))
                    };
                }
                // Ran, and the player closed it.
                Ok(_) => return Chosen::Cancelled,
                Err(_) => tried.push(program),
            }
        }
        Chosen::Unavailable(format!(
            "no folder dialog here ({} not found): type the path or drop the folder on the window",
            tried.join(", ")
        ))
    }

    fn commands(title: &str, start: Option<&Path>, kind: Kind) -> Vec<Command> {
        if cfg!(target_os = "macos") {
            let quoted = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
            let mut script = format!(
                "POSIX path of (choose folder with prompt \"{}\"",
                quoted(title)
            );
            if kind != Kind::Folder {
                script = script.replacen(
                    "choose folder",
                    if kind == Kind::Zip {
                        "choose file of type {\"public.zip-archive\"}"
                    } else {
                        "choose file"
                    },
                    1,
                );
            }
            if let Some(start) = start {
                script.push_str(&format!(
                    " default location (POSIX file \"{}\")",
                    quoted(&start.display().to_string())
                ));
            }
            script.push(')');
            let mut command = Command::new("osascript");
            command.arg("-e").arg(script);
            return vec![command];
        }
        let mut zenity = Command::new("zenity");
        zenity
            .arg("--file-selection")
            .arg(if kind != Kind::Folder {
                format!("--file-filter={}", kind.globs())
            } else {
                "--directory".to_owned()
            })
            .arg(format!("--title={title}"));
        if let Some(start) = start {
            zenity.arg(format!("--filename={}/", start.display()));
        }
        let mut kdialog = Command::new("kdialog");
        kdialog
            .arg("--title")
            .arg(title)
            .arg(if kind != Kind::Folder {
                "--getopenfilename"
            } else {
                "--getexistingdirectory"
            })
            .arg(start.map_or_else(|| ".".to_owned(), |s| s.display().to_string()));
        if kind != Kind::Folder {
            kdialog.arg(kind.globs());
        }
        vec![zenity, kdialog]
    }
}
