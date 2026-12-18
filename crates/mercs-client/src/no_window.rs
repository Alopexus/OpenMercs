//! **When no window can open.** winit's error wraps what went wrong in the
//! line of its own source that noticed; a player needs the sentence alone.
//! On a Linux desktop a program started from the menu has no terminal to
//! print it on, so there it is also put up with whichever of the desktop's
//! message tools is installed.
//!
//! Shared with the launcher, which includes this file by path.

use winit::error::EventLoopError;

/// What a player is told when `error` kept the event loop from starting.
#[must_use]
pub fn reason(error: &EventLoopError) -> String {
    format!("no window can open: {}", plain(&error.to_string()))
}

/// `text` without winit's `os error at <file>:<line>: ` in front.
fn plain(text: &str) -> &str {
    match text.split_once(": ") {
        Some((head, rest)) if head.starts_with("os error at ") => rest,
        _ => text,
    }
}

/// **Put `text` in front of a player who has no terminal**: on Linux, in a
/// message box from `zenity`, `kdialog` or `xmessage`, the first that
/// starts. The caller prints the line to standard error as well, which is
/// all there is with none of the three, and all that is wanted in a terminal.
pub fn show(text: &str) {
    #[cfg(not(target_os = "linux"))]
    let _ = text;
    #[cfg(target_os = "linux")]
    {
        use std::io::IsTerminal;
        use std::process::Command;
        if std::io::stderr().is_terminal() {
            return;
        }
        let boxes: [(&str, Vec<String>); 3] = [
            (
                "zenity",
                vec![
                    "--error".to_owned(),
                    "--title=OpenMercs".to_owned(),
                    format!("--text=OpenMercs: {text}"),
                ],
            ),
            (
                "kdialog",
                vec![
                    "--title".to_owned(),
                    "OpenMercs".to_owned(),
                    "--error".to_owned(),
                    format!("OpenMercs: {text}"),
                ],
            ),
            (
                "xmessage",
                vec!["-center".to_owned(), format!("OpenMercs: {text}")],
            ),
        ];
        for (program, arguments) in boxes {
            if Command::new(program).args(arguments).status().is_ok() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn the_sentence_is_kept_and_the_source_line_dropped() {
        assert_eq!(
            plain(
                "os error at /source/winit/src/linux/mod.rs:790: no libxkbcommon-x11; X11 needs it"
            ),
            "no libxkbcommon-x11; X11 needs it"
        );
        assert_eq!(
            plain(r"os error at C:\source\winit\src\windows\mod.rs:12: no display"),
            "no display"
        );
    }

    #[test]
    fn any_other_error_is_shown_whole() {
        assert_eq!(
            plain("the requested operation is not supported"),
            "the requested operation is not supported"
        );
        assert_eq!(plain("exit code: 3"), "exit code: 3");
    }
}
