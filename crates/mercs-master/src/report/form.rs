//! **The report form behind REPORT A PROBLEM** (ADR 0195's amendments), the
//! same for the game and its launcher: a title and the player's text, the
//! **consent line** that says what becomes public and what does not, a
//! **preview** of the issue, and SEND or CANCEL. Each draws it in its own
//! look; what it says, checks and sends is here.
//!
//! **Nothing is sent before SEND**, and the zip stays on the player's disk
//! whatever becomes of the send. The relay is [`DEFAULT_RELAY`] unless
//! [`RELAY_LEVER`] or `report-relay.json` beside the settings names another
//! or says `off`; then REPORT A PROBLEM only makes the zip. The game holds no
//! token: the relay holds the tracker's (`tools/master-server`, *Reports*).
//!
//! **The issue is public.** The title and the text go through
//! [`Names::public`] before they are shown in the preview, and what the
//! preview shows is what is sent. The place is one of the program's own
//! words, never something read from the machine.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::names::Names;
use super::{Report, plain, post, post_options};
use crate::protocol::ErrorCode;

/// The relay's base address (`https://...`), or `off`.
pub const RELAY_LEVER: &str = "MERCS_REPORT_RELAY";
/// The same, kept in a file beside the settings: `{"relay": "https://..."}`.
pub const RELAY_FILE: &str = "report-relay.json";
/// Where reports go unless told otherwise: the project's own master. Another
/// master (`MERCS_MASTER_URL`) lists games and is not sent reports.
pub const DEFAULT_RELAY: &str = crate::DEFAULT_MASTER_URL;
/// Where the relay opens its issues, as the player reads it.
pub const PUBLIC_TRACKER: &str = "github.com/Alopexus/OpenMercs";

/// **The relay's address** from the lever's word and the file's text: the
/// first of them that is an `http` or `https` address or says `off`, else
/// [`DEFAULT_RELAY`]. None is off.
#[must_use]
pub fn relay_from(lever: Option<&str>, file: Option<&str>) -> Option<String> {
    let read = |text: &str| {
        let text = text.trim();
        if text.eq_ignore_ascii_case("off") {
            return Some(None);
        }
        let ok = (text.starts_with("http://") || text.starts_with("https://"))
            && crate::http::Url::parse(text).is_ok();
        ok.then(|| Some(text.to_owned()))
    };
    lever
        .and_then(read)
        .or_else(|| {
            let value: serde_json::Value = serde_json::from_str(file?).ok()?;
            read(value.get("relay")?.as_str()?)
        })
        .unwrap_or_else(|| Some(DEFAULT_RELAY.to_owned()))
}

/// The relay for this start, `settings` being the folder of its settings.
#[must_use]
pub fn relay(settings: Option<&Path>) -> Option<String> {
    let file = settings.and_then(|dir| std::fs::read_to_string(dir.join(RELAY_FILE)).ok());
    relay_from(std::env::var(RELAY_LEVER).ok().as_deref(), file.as_deref())
}

/// Where the form stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Editing,
    Sending,
    Sent {
        issue: u64,
        url: String,
    },
    /// The relay has the report but could not open its issue.
    Kept(String),
    Failed(String),
}

/// **The form** the player fills in.
#[derive(Debug)]
pub struct Form {
    pub relay: String,
    pub zip: PathBuf,
    zip_bytes: usize,
    pub title: String,
    pub text: String,
    build: String,
    place: &'static str,
    names: Names,
    stage: Arc<Mutex<Stage>>,
}

/// The relay as the consent line names it: its host, without the scheme.
fn host_of(relay: &str) -> &str {
    let rest = relay.split_once("://").map_or(relay, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

impl Form {
    /// **A form over the zip just made**, for the relay at `relay`. `place`
    /// is where the player is, in the program's own word (`title`,
    /// `launcher`).
    #[must_use]
    pub fn new(zip: &Path, relay: String, place: &'static str, names: Names) -> Self {
        Self {
            relay,
            zip: zip.to_owned(),
            zip_bytes: std::fs::metadata(zip)
                .map_or(0, |m| usize::try_from(m.len()).unwrap_or(usize::MAX)),
            title: String::new(),
            text: String::new(),
            build: crate::listing_version(),
            place,
            names,
            stage: Arc::new(Mutex::new(Stage::Editing)),
        }
    }

    /// The title as it will stand in public: one line, cleaned.
    #[must_use]
    pub fn public_title(&self) -> String {
        let line: String = self
            .title
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .filter(|c| !invisible(*c))
            .collect();
        self.names.public(line.trim())
    }

    /// The player's text as it will stand in public.
    #[must_use]
    pub fn public_text(&self) -> String {
        let text: String = self
            .text
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
        self.names.public(text.trim())
    }

    /// **What becomes public**, the first thing the form says.
    #[must_use]
    pub fn public_notice(&self) -> String {
        format!("YOUR TITLE AND TEXT WILL BE PUBLIC. Anyone can read them at {PUBLIC_TRACKER}.")
    }

    /// **What SEND does, said exactly.**
    #[must_use]
    pub fn consent(&self) -> String {
        format!(
            "SEND opens a public issue with this title, this text, the build ({}) and the scene ({}). \
             Your user name, your computer's name, home folders, e-mail and IP addresses are taken \
             out. Check the preview and leave out anything else you want kept private. The file {} \
             ({} KB: your logs, crash reports and settings files, with your user name and your \
             computer's name replaced) is not public: it goes to {} for the developers alone. No \
             account is needed. Nothing is sent before you press SEND.",
            self.build,
            self.place,
            self.zip
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            self.zip_bytes.div_ceil(1024),
            host_of(&self.relay),
        )
    }

    /// **The issue as anyone will read it**: the words the relay writes
    /// (`tools/master-server/src/reports.ts`, `issueBody`) round the
    /// player's own.
    #[must_use]
    pub fn preview(&self) -> String {
        let text = self.public_text();
        format!(
            "{}\n\nBuild: {}\nScene: {}\nScrubbed zip: a link only the developers can open\n\nThe player wrote:\n{}",
            self.public_title(),
            self.build,
            self.place,
            if text.is_empty() { "(nothing)" } else { &text }
        )
    }

    /// The report as it would be posted, but for the zip.
    fn written(&self) -> Report {
        Report {
            title: self.public_title(),
            text: self.public_text(),
            build: self.build.clone(),
            scene: self.place.to_owned(),
            zip: Vec::new(),
        }
    }

    /// The report as it would be posted, the zip read from the disk now.
    pub fn report(&self) -> Result<Report, String> {
        let zip = std::fs::read(&self.zip)
            .map_err(|e| format!("{} could not be read: {e}", self.zip.display()))?;
        Ok(Report {
            zip,
            ..self.written()
        })
    }

    /// Where the send stands.
    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
            .lock()
            .map_or(Stage::Editing, |stage| stage.clone())
    }

    /// Whether the relay has the report, so there is no more to send.
    #[must_use]
    pub fn done(&self) -> bool {
        matches!(self.stage(), Stage::Sent { .. } | Stage::Kept(_))
    }

    /// Whether SEND may be pressed now, and if not, why not. Asked every
    /// frame, so the zip is looked at and not read.
    pub fn ready(&self) -> Result<(), String> {
        match self.stage() {
            Stage::Sending => return Err("Sending".to_owned()),
            Stage::Sent { .. } | Stage::Kept(_) => return Err("Sent".to_owned()),
            Stage::Editing | Stage::Failed(_) => {}
        }
        if let Some(why) = self.written().problem() {
            return Err(why);
        }
        let bytes = std::fs::metadata(&self.zip)
            .map_err(|e| format!("{} could not be read: {e}", self.zip.display()))?
            .len();
        super::zip_problem(usize::try_from(bytes).unwrap_or(usize::MAX)).map_or(Ok(()), Err)
    }

    /// **SEND**: the report posted on a thread of its own; the form says
    /// what came of it. A second press while one is under way does nothing.
    pub fn send(&mut self) {
        if self.done() || self.stage() == Stage::Sending {
            return;
        }
        let report = match self.report().and_then(|r| r.problem().map_or(Ok(r), Err)) {
            Ok(report) => report,
            Err(why) => {
                self.set(Stage::Failed(why));
                return;
            }
        };
        self.set(Stage::Sending);
        let (relay, stage) = (self.relay.clone(), self.stage.clone());
        let spawned = std::thread::Builder::new()
            .name("report relay".into())
            .spawn(move || {
                let outcome = match post(&relay, &report, post_options()) {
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
                        if error.code() == Some(&ErrorCode::IssueFailed) {
                            Stage::Kept(plain(&error))
                        } else {
                            Stage::Failed(plain(&error))
                        }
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

/// Characters with no picture of their own, some of which turn the text after
/// them round. The relay refuses them in a title.
fn invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stand_in::{Answer, StandIn};
    use std::time::{Duration, Instant};

    fn names() -> Names {
        Names::new(&["Ann".to_owned()], &["ANN-PC".to_owned()])
    }

    /// A zip of its own for each test.
    fn form(name: &str, relay: String) -> Form {
        let zip =
            std::env::temp_dir().join(format!("report-form-{name}-{}.zip", std::process::id()));
        std::fs::write(&zip, vec![0x50; 5000]).unwrap();
        let mut form = Form::new(&zip, relay, "title", names());
        form.title = " It froze ".into();
        form.text = "On landing.".into();
        form
    }

    fn settled(form: &Form) -> Stage {
        let start = Instant::now();
        while form.stage() == Stage::Sending {
            assert!(start.elapsed() < Duration::from_secs(30), "still sending");
            std::thread::sleep(Duration::from_millis(5));
        }
        form.stage()
    }

    #[test]
    fn the_relay_is_the_projects_unless_told_otherwise_and_can_be_off() {
        let default = Some(DEFAULT_RELAY.to_owned());
        assert_eq!(relay_from(None, None), default);
        for junk in ["", "  ", "master.openmercs.com", "ftp://x.test", "https://"] {
            assert_eq!(relay_from(Some(junk), None), default, "{junk:?}");
        }
        for junk in ["{}", r#"{"relay": 3}"#, "nonsense"] {
            assert_eq!(relay_from(None, Some(junk)), default, "{junk:?}");
        }
        assert_eq!(relay_from(Some(" OFF "), None), None);
        assert_eq!(relay_from(None, Some(r#"{"relay": "off"}"#)), None);
        let file = r#"{"relay": "https://reports.example.test"}"#;
        let own = Some("https://reports.example.test".to_owned());
        assert_eq!(relay_from(None, Some(file)), own);
        // The lever wins over the file; a bad lever falls back to the file.
        assert_eq!(
            relay_from(Some("http://127.0.0.1:1"), Some(file)).as_deref(),
            Some("http://127.0.0.1:1")
        );
        assert_eq!(relay_from(Some("junk"), Some(file)), own);
        assert_eq!(relay_from(Some("off"), Some(file)), None);
    }

    #[test]
    fn the_form_says_what_is_public_and_what_is_not() {
        let form = form("words", "https://reports.example.test/base".into());
        assert!(form.public_notice().contains("WILL BE PUBLIC"));
        assert!(form.public_notice().contains(PUBLIC_TRACKER));
        let consent = form.consent();
        for part in [
            &*format!("the build ({})", crate::listing_version()),
            "the scene (title)",
            "(5 KB",
            "is not public: it goes to reports.example.test for the developers",
            "Nothing is sent before you press SEND",
        ] {
            assert!(consent.contains(part), "{part}: {consent}");
        }
        let preview = form.preview();
        assert!(preview.starts_with("It froze\n\nBuild: "), "{preview}");
        assert!(preview.ends_with("The player wrote:\nOn landing."));
        assert_eq!(form.ready(), Ok(()));
        std::fs::remove_file(&form.zip).unwrap();
        assert!(form.ready().unwrap_err().contains("could not be read"));
    }

    /// **Nothing of the machine or its owner reaches the issue's parts**, and
    /// the preview is what is posted.
    #[test]
    fn what_is_posted_is_what_the_preview_shows_with_nothing_personal() {
        let relay = StandIn::start(|_| {
            Answer::json(
                201,
                r#"{"id":"0123456789abcdef0123456789abcdef","issue":42,"url":"https://tracker.example/issues/42"}"#
                    .into(),
            )
        })
        .unwrap();
        let mut form = form("public", relay.url());
        form.title = "Ann\u{202e}'s game\ton ANN-PC froze".into();
        form.text = "See C:\\Users\\Ann\\x.log and /home/bob/y.\r\nMail ann@example.com, \
                     host 192.168.1.20:47100."
            .into();
        assert_eq!(form.public_title(), "<user>'s game on <computer> froze");
        let text =
            "See C:\\Users\\<user>\\x.log and /home/<user>/y.\nMail <email>, host <address>:47100.";
        assert!(form.preview().ends_with(text), "{}", form.preview());
        form.send();
        form.send();
        assert_eq!(
            settled(&form),
            Stage::Sent {
                issue: 42,
                url: "https://tracker.example/issues/42".into()
            }
        );
        assert!(form.done());
        form.send();
        let seen = relay.requests();
        assert_eq!(seen.len(), 1, "one press, one report");
        let body = String::from_utf8_lossy(&seen[0].body);
        assert!(body.contains(&format!("\r\n\r\n{}\r\n", form.public_title())));
        assert!(body.contains(&format!("\r\n\r\n{text}\r\n")));
        assert!(body.contains("\r\n\r\ntitle\r\n"), "the scene");
        for private in ["ann", "bob", "192.168", "example.com", "report-form"] {
            assert!(!body.to_lowercase().contains(private), "{private}: {body}");
        }
        let _ = std::fs::remove_file(&form.zip);
    }

    /// **A relay that is off, one that kept the report and one that is not
    /// there**: each said plainly, the text kept, and SEND offered again only
    /// where the developers do not have it.
    #[test]
    fn a_report_that_did_not_go_can_be_sent_again() {
        let refusing = |status, code: &'static str| {
            StandIn::start(move |_| Answer::error(status, code)).unwrap()
        };
        let off = refusing(404, "not_found");
        let mut form = form("refused", off.url());
        form.send();
        let Stage::Failed(why) = settled(&form) else {
            panic!("{:?}", form.stage());
        };
        assert!(why.contains("not being taken"), "{why}");
        assert_eq!((form.ready(), &*form.text), (Ok(()), "On landing."));

        let kept = refusing(502, "issue_failed");
        form.relay = kept.url();
        form.send();
        assert!(matches!(settled(&form), Stage::Kept(_)));
        assert!(form.done() && form.ready().is_err());

        let gone = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        let mut form = self::form("gone", gone);
        form.send();
        let Stage::Failed(why) = settled(&form) else {
            panic!("{:?}", form.stage());
        };
        assert!(why.contains("Check your connection"), "{why}");
        let _ = std::fs::remove_file(&form.zip);
    }
}
