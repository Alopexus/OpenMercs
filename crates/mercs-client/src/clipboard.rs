//! **The system clipboard's text**, for the toolkit's text fields.
//!
//! The owner, checklist 17 (2026-11-12), at the first-run setup's window:
//! "Pasting into the field doesn't work." The toolkit's text field inserts
//! what an `egui::Event::Paste` carries and copies into
//! `egui::OutputCommand::CopyText`, but neither reaches the system on its
//! own: an integration reads and writes the clipboard, and the client's
//! (`ui::UiHost`) did neither, so Ctrl+V typed nothing in any field. The
//! host now asks here on Ctrl+V or Shift+Insert while a field has the
//! focus, and writes here what Ctrl+C or Ctrl+X copied.
//!
//! On Windows through `user32`'s clipboard as Unicode text (no new
//! dependency, as the client's other Windows calls); on a Mac through
//! `pbpaste` and `pbcopy`; elsewhere through `wl-paste`/`wl-copy`, `xclip`
//! or `xsel`, whichever is installed.

/// **The clipboard's text**, `None` where it holds none or cannot be read.
#[must_use]
pub fn text() -> Option<String> {
    let text = imp::text()?;
    (!text.is_empty()).then_some(text)
}

/// **Put this text on the clipboard.** Whether it was put.
pub fn set_text(text: &str) -> bool {
    imp::set_text(text)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::time::Duration;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalFree(memory: *mut c_void) -> *mut c_void;
        fn GlobalLock(memory: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalSize(memory: *mut c_void) -> usize;
    }

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    /// The clipboard, open until dropped. Another program may hold it for a
    /// moment, so opening tries a few times.
    struct Open;

    impl Open {
        fn new() -> Option<Self> {
            for _ in 0..10 {
                // SAFETY: no owner window; closed by the guard's drop.
                if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                    return Some(Self);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            None
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: opened by `Open::new`.
            unsafe {
                CloseClipboard();
            }
        }
    }

    pub(super) fn text() -> Option<String> {
        let _open = Open::new()?;
        // SAFETY: the clipboard is open; the handle belongs to it and is
        // read only between its lock and unlock, no further than its size.
        unsafe {
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle.is_null() {
                return None;
            }
            let units = GlobalSize(handle) / 2;
            let at = GlobalLock(handle).cast::<u16>();
            if at.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(at, units);
            let end = all.iter().position(|&u| u == 0).unwrap_or(units);
            let text = String::from_utf16_lossy(&all[..end]);
            GlobalUnlock(handle);
            Some(text)
        }
    }

    pub(super) fn set_text(text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let Some(_open) = Open::new() else {
            return false;
        };
        // SAFETY: the memory is allocated at the text's size and written
        // within it; once `SetClipboardData` takes it the system owns it,
        // and it is freed here only where it was not taken.
        unsafe {
            if EmptyClipboard() == 0 {
                return false;
            }
            let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if memory.is_null() {
                return false;
            }
            let at = GlobalLock(memory).cast::<u16>();
            if at.is_null() {
                GlobalFree(memory);
                return false;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), at, wide.len());
            GlobalUnlock(memory);
            if SetClipboardData(CF_UNICODETEXT, memory).is_null() {
                GlobalFree(memory);
                return false;
            }
            true
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io::Write;
    use std::process::{Command, Stdio};

    /// The programs that read the clipboard, in the order tried.
    const READERS: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbpaste", &[])]
    } else {
        &[
            ("wl-paste", &["--no-newline"]),
            ("xclip", &["-selection", "clipboard", "-o"]),
            ("xsel", &["--clipboard", "--output"]),
        ]
    };
    /// The programs that write it.
    const WRITERS: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard", "-i"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };

    pub(super) fn text() -> Option<String> {
        READERS.iter().find_map(|(program, arguments)| {
            let output = Command::new(program)
                .args(*arguments)
                .stderr(Stdio::null())
                .output()
                .ok()?;
            output
                .status
                .success()
                .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
        })
    }

    pub(super) fn set_text(text: &str) -> bool {
        WRITERS.iter().any(|(program, arguments)| {
            let Ok(mut child) = Command::new(program)
                .args(*arguments)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            else {
                return false;
            };
            let written = child
                .stdin
                .take()
                .is_some_and(|mut input| input.write_all(text.as_bytes()).is_ok());
            child.wait().is_ok_and(|status| status.success()) && written
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **What is put is read back**, the desk's own clipboard put back
    /// afterwards. It runs only with `MERCS_TEST_CLIPBOARD` set, since it
    /// borrows the desktop's clipboard, which the person at the desk may be
    /// using; not `#[ignore]`d, since the archive suites run every ignored
    /// test.
    #[test]
    fn text_put_on_the_clipboard_is_read_back() {
        if std::env::var_os("MERCS_TEST_CLIPBOARD").is_none() {
            return;
        }
        let kept = text();
        let path = r"C:\Games\Mercenaries Titanium — the game's folder";
        assert!(set_text(path), "the clipboard took the text");
        assert_eq!(text().as_deref(), Some(path));
        if let Some(kept) = kept {
            set_text(&kept);
        }
    }
}
