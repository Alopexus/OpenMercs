//! **The report form behind REPORT A PROBLEM** (go-live plan, section 16;
//! ADR 0195's amendment): when the owner has configured a relay's address,
//! the problem report the button makes is offered to the relay too, after the
//! player has read exactly what would go and said yes.
//!
//! **Off unless an address is configured.** There is no default address in
//! this build. The relay is [`RELAY_LEVER`]'s value, or the `relay` of
//! `report-relay.json` beside `install.json`; with neither, REPORT A PROBLEM
//! does what it always did (the zip on the player's disk, its folder opened)
//! and no form, no request and no address exists. The game holds no token:
//! the relay holds the tracker's (`tools/master-server`, *Reports*).
//!
//! The form: a title and the player's text (typed), the **consent line** that
//! says what is sent and where, a **preview** of the issue's text, and SEND or
//! CANCEL. SEND posts on a thread of its own and the form says what came of
//! it. Nothing is sent before SEND, and a cancelled form leaves the zip where
//! it was.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mercs_master::report::{self, Report};

/// The relay's base address (`https://...`); unset means no relay.
pub const RELAY_LEVER: &str = "MERCS_REPORT_RELAY";
/// The same, kept in a file beside `install.json`: `{"relay": "https://..."}`.
pub const RELAY_FILE: &str = "report-relay.json";
/// The scene a report from the menus names.
const MENU_SCENE: &str = "title";

/// **The relay's address** from the lever's word and the file's text: the
/// lever when it is set and an `http` or `https` address, else the file's
/// `relay` where it is one. None configures nothing.
#[must_use]
pub fn relay_from(lever: Option<&str>, file: Option<&str>) -> Option<String> {
    let address = |text: &str| {
        let text = text.trim();
        let ok = (text.starts_with("http://") || text.starts_with("https://"))
            && mercs_master::http::Url::parse(text).is_ok();
        ok.then(|| text.to_owned())
    };
    lever.and_then(address).or_else(|| {
        let value: serde_json::Value = serde_json::from_str(file?).ok()?;
        address(value.get("relay")?.as_str()?)
    })
}

/// The relay this start is configured with, if any.
#[must_use]
pub fn relay() -> Option<String> {
    let file = crate::campaign::data_dir()
        .map(|dir| dir.join("Mercs").join(RELAY_FILE))
        .and_then(|path| std::fs::read_to_string(path).ok());
    relay_from(std::env::var(RELAY_LEVER).ok().as_deref(), file.as_deref())
}

/// Where the form stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Editing,
    Sending,
    Sent { issue: u64, url: String },
    Failed(String),
}

/// **The form** the player fills in.
#[derive(Debug)]
pub struct Form {
    pub relay: String,
    pub zip: PathBuf,
    pub zip_bytes: usize,
    pub title: String,
    pub text: String,
    pub build: String,
    pub scene: String,
    stage: Arc<Mutex<Stage>>,
}

static FORM: Mutex<Option<Form>> = Mutex::new(None);

/// **The form opened** over the zip just made, for the relay at `relay`.
pub fn open(zip: &Path, relay: String) {
    let zip_bytes =
        std::fs::metadata(zip).map_or(0, |m| usize::try_from(m.len()).unwrap_or(usize::MAX));
    if let Ok(mut form) = FORM.lock() {
        *form = Some(Form {
            relay,
            zip: zip.to_owned(),
            zip_bytes,
            title: String::new(),
            text: String::new(),
            build: mercs_master::listing_version(),
            scene: MENU_SCENE.to_owned(),
            stage: Arc::new(Mutex::new(Stage::Editing)),
        });
    }
}

/// Whether a form is open.
#[must_use]
pub fn is_open() -> bool {
    FORM.lock().is_ok_and(|f| f.is_some())
}

/// The form, for a moment, when one is open.
pub fn with<R>(f: impl FnOnce(&mut Form) -> R) -> Option<R> {
    FORM.lock().ok().and_then(|mut form| form.as_mut().map(f))
}

/// The form put away (CANCEL, or DONE after a send).
pub fn close() {
    if let Ok(mut form) = FORM.lock() {
        *form = None;
    }
}

/// The relay as the consent line names it: its host, without the scheme.
fn host_of(relay: &str) -> &str {
    let rest = relay.split_once("://").map_or(relay, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

impl Form {
    /// **What SEND does, said exactly** (the owner's brief: a consent line
    /// that says exactly what is sent).
    #[must_use]
    pub fn consent(&self) -> String {
        format!(
            "SEND posts this title, this text, the build ({}), the scene ({}) and the file {} \
             ({} KB: your logs, crash reports and settings files, with your user name and your \
             computer's name replaced) to {}, which opens an issue for the developers. Nothing \
             else is sent, and no account is needed. Nothing is sent before you press SEND.",
            self.build,
            self.scene,
            self.zip
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            self.zip_bytes.div_ceil(1024),
            host_of(&self.relay),
        )
    }

    /// **The text the issue will carry**, as the player will be read.
    #[must_use]
    pub fn preview(&self) -> String {
        format!(
            "{}\n\nBuild: {}\nScene: {}\nScrubbed zip: {} KB, linked from the issue (the link needs the project's access)\n\nThe player wrote:\n{}",
            self.title.trim(),
            self.build,
            self.scene,
            self.zip_bytes.div_ceil(1024),
            if self.text.trim().is_empty() {
                "(nothing)"
            } else {
                self.text.trim()
            }
        )
    }

    /// The report as it would be posted, the zip read from the disk now.
    pub fn report(&self) -> Result<Report, String> {
        let zip = std::fs::read(&self.zip)
            .map_err(|e| format!("{} could not be read: {e}", self.zip.display()))?;
        Ok(Report {
            title: self.title.clone(),
            text: self.text.clone(),
            build: self.build.clone(),
            scene: self.scene.clone(),
            zip,
        })
    }

    /// Where the send stands.
    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
            .lock()
            .map_or(Stage::Editing, |stage| stage.clone())
    }

    /// Whether SEND may be pressed now, and if not, why not.
    pub fn ready(&self) -> Result<(), String> {
        match self.stage() {
            Stage::Sending => return Err("Sending".to_owned()),
            Stage::Sent { .. } => return Err("Sent".to_owned()),
            Stage::Editing | Stage::Failed(_) => {}
        }
        self.report().and_then(|r| r.problem().map_or(Ok(()), Err))
    }

    /// **SEND**: the report posted on a thread of its own; the form says
    /// what came of it.
    pub fn send(&mut self) {
        let report = match self.report() {
            Ok(report) => report,
            Err(why) => {
                self.set(Stage::Failed(why));
                return;
            }
        };
        if let Some(why) = report.problem() {
            self.set(Stage::Failed(why));
            return;
        }
        self.set(Stage::Sending);
        let (relay, stage) = (self.relay.clone(), self.stage.clone());
        let spawned = std::thread::Builder::new()
            .name("report relay".into())
            .spawn(move || {
                let outcome = match report::post(&relay, &report, report::post_options()) {
                    Ok(sent) => {
                        println!(
                            "report: sent to {} as issue {}",
                            host_of(&relay),
                            sent.issue
                        );
                        Stage::Sent {
                            issue: sent.issue,
                            url: sent.url,
                        }
                    }
                    Err(error) => {
                        println!("report: not sent: {error}");
                        Stage::Failed(report::plain(&error))
                    }
                };
                if let Ok(mut stage) = stage.lock() {
                    *stage = outcome;
                }
            });
        if let Err(e) = spawned {
            self.set(Stage::Failed(format!("The send could not start: {e}")));
        }
    }

    fn set(&self, stage: Stage) {
        if let Ok(mut now) = self.stage.lock() {
            *now = stage;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Off unless a relay is configured, and the form says what is sent**:
    /// no lever and no file configure nothing (no default address exists);
    /// a lever or a file with an `http(s)` address does; the consent line
    /// names the build, the scene, the zip's file and size and the relay's
    /// host; the preview is the title, the build, the scene and the text.
    #[test]
    fn a_relay_must_be_configured_and_the_consent_line_says_what_is_sent() {
        assert_eq!(relay_from(None, None), None);
        for junk in [
            "",
            "  ",
            "master.openmercs.com",
            "ftp://x.test",
            "not a url",
            "https://",
        ] {
            assert_eq!(relay_from(Some(junk), None), None, "{junk:?}");
        }
        assert_eq!(relay_from(None, Some("{}")), None);
        assert_eq!(relay_from(None, Some(r#"{"relay": 3}"#)), None);
        assert_eq!(relay_from(None, Some("nonsense")), None);
        assert_eq!(
            relay_from(Some(" http://127.0.0.1:8791 "), None).as_deref(),
            Some("http://127.0.0.1:8791")
        );
        let file = r#"{"relay": "https://reports.example.test"}"#;
        assert_eq!(
            relay_from(None, Some(file)).as_deref(),
            Some("https://reports.example.test")
        );
        // The lever wins over the file; a bad lever falls back to the file.
        assert_eq!(
            relay_from(Some("http://127.0.0.1:1"), Some(file)).as_deref(),
            Some("http://127.0.0.1:1")
        );
        assert_eq!(
            relay_from(Some("junk"), Some(file)).as_deref(),
            Some("https://reports.example.test")
        );

        let form = Form {
            relay: "https://reports.example.test/base".into(),
            zip: PathBuf::from("logs/report-20261208-120000.zip"),
            zip_bytes: 5000,
            title: " It froze ".into(),
            text: "On landing.".into(),
            build: "0.1.0-p27-785c7d49".into(),
            scene: "title".into(),
            stage: Arc::new(Mutex::new(Stage::Editing)),
        };
        let consent = form.consent();
        for part in [
            "the build (0.1.0-p27-785c7d49)",
            "the scene (title)",
            "report-20261208-120000.zip (5 KB",
            "to reports.example.test,",
            "Nothing is sent before you press SEND",
        ] {
            assert!(consent.contains(part), "{part}: {consent}");
        }
        let preview = form.preview();
        assert!(
            preview.starts_with("It froze\n\nBuild: 0.1.0-p27-785c7d49\nScene: title\n"),
            "{preview}"
        );
        assert!(preview.ends_with("The player wrote:\nOn landing."));
        // The zip is missing: SEND is not ready and says why; nothing is sent.
        assert!(form.ready().unwrap_err().contains("could not be read"));
    }
}
