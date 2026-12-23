//! **A message from the OpenMercs team on Home** (ADR 0338; the owner,
//! 24 December 2026: "it might be nice to add an MOTD to the Launcher").
//!
//! One small JSON file at [`ADDRESS`], read once when the launcher opens and
//! has nothing to do with playing: it is fetched on a thread of its own, within
//! [`DEADLINE`], and whatever goes wrong (no network, no such file, a file that
//! does not read) shows nothing and says nothing.
//!
//! **What it cannot do.** It is text: no pictures, no markup. Its one link goes
//! to the project's own site or its GitHub page and nowhere else ([`allowed`]),
//! so whoever got hold of the address could still send no player to a download
//! of theirs. The request names the program and nothing of the player.
//!
//! The player's part, the switch and the message put away, is a file of its own
//! beside `launcher.json`: that one refuses a field it does not know, and an
//! older launcher must still read it after a rollback.

use mercs_master::http::{HttpClient, HttpOptions, Method, Scheme, Url};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Where the message is.
pub const ADDRESS: &str = "https://motd.openmercs.com/v1.json";
/// The lever that names another place for it: `https://`, or this computer.
pub const LEVER: &str = "MERCS_MOTD_URL";
/// The longest the whole request may take.
const DEADLINE: Duration = Duration::from_secs(8);
const MOST_BYTES: usize = 16 * 1024;
const MOST_MESSAGES: usize = 16;
const MOST_TITLE: usize = 80;
const MOST_TEXT: usize = 600;
const MOST_LINES: usize = 6;
const MOST_LABEL: usize = 32;
/// The only places a link may lead, each alone or followed by `/`.
const PLACES: [&str; 3] = [
    "https://openmercs.com",
    "https://www.openmercs.com",
    "https://github.com/Alopexus/OpenMercs",
];

/// The file. A field this launcher does not know is passed over, so that a
/// later one can be told more by the same file.
#[derive(Deserialize)]
struct Sheet {
    schema: u32,
    #[serde(default)]
    messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Message {
    /// What a player's × remembers: a new message has a new one.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// In amber, for what a player should not miss.
    #[serde(default)]
    pub important: bool,
    #[serde(default)]
    pub link: Option<Link>,
    /// Shown from this moment, and until that one: `2026-12-25` (its
    /// midnight, UTC) or `2026-12-25T18:30:00Z`.
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    until: Option<String>,
    /// The versions it is for, as `<1.0.2` or `>=1.0.0, <1.1.0`; all without.
    #[serde(default)]
    versions: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// The messages of a sheet. One with a fault in it is left out, and the
/// second list says which and why, for whoever wrote it.
pub fn read(bytes: &[u8]) -> Result<(Vec<Message>, Vec<String>), String> {
    if bytes.len() > MOST_BYTES {
        return Err(format!("The file is over {MOST_BYTES} bytes."));
    }
    let sheet: Sheet = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if sheet.schema != 1 {
        return Err(format!("Unknown schema {}", sheet.schema));
    }
    if sheet.messages.len() > MOST_MESSAGES {
        return Err(format!("More than {MOST_MESSAGES} messages."));
    }
    let (mut good, mut faults) = (Vec::new(), Vec::new());
    for (n, message) in sheet.messages.into_iter().enumerate() {
        match message.checked() {
            Ok(message) => good.push(message),
            Err(why) => faults.push(format!("Message {}: {why}", n + 1)),
        }
    }
    Ok((good, faults))
}

/// The message to show: the first in the file that is for this version and
/// this moment, unless the player has put that one away. An older one below it
/// does not come back then.
pub fn choose<'a>(
    messages: &'a [Message],
    version: &str,
    now: i64,
    dismissed: &str,
) -> Option<&'a Message> {
    messages
        .iter()
        .find(|m| m.is_for(version, now))
        .filter(|m| m.id != dismissed)
}

impl Message {
    fn checked(mut self) -> Result<Self, String> {
        self.id = line(&self.id, MOST_TITLE, "id")?;
        self.title = line(&self.title, MOST_TITLE, "title")?;
        let lines: Vec<String> = self
            .text
            .lines()
            .map(|l| plain(l).trim().to_owned())
            .collect();
        self.text = lines.join("\n").trim().to_owned();
        if self.text.chars().count() > MOST_TEXT || self.text.lines().count() > MOST_LINES {
            return Err(format!(
                "the text is over {MOST_TEXT} characters or {MOST_LINES} lines"
            ));
        }
        if let Some(link) = &mut self.link {
            link.label = line(&link.label, MOST_LABEL, "link's label")?;
            if !allowed(&link.url) {
                return Err(format!(
                    "the link may lead only to {}, in letters, digits and / . _ ~ -",
                    PLACES.join(", ")
                ));
            }
        }
        for date in [&self.from, &self.until].into_iter().flatten() {
            moment(date).ok_or_else(|| {
                format!("{date:?} is no date (2026-12-25 or 2026-12-25T18:30:00Z)")
            })?;
        }
        if let Some(versions) = &self.versions {
            VersionReq::parse(versions).map_err(|e| format!("versions {versions:?}: {e}"))?;
        }
        Ok(self)
    }

    fn is_for(&self, version: &str, now: i64) -> bool {
        let at = |date: &Option<String>| date.as_deref().and_then(moment);
        at(&self.from).is_none_or(|from| now >= from)
            && at(&self.until).is_none_or(|until| now < until)
            && self.versions.as_deref().is_none_or(|wanted| {
                // A preview counts as the release it is a preview of.
                VersionReq::parse(wanted).is_ok_and(|wanted| {
                    Version::parse(version)
                        .is_ok_and(|v| wanted.matches(&Version::new(v.major, v.minor, v.patch)))
                })
            })
    }
}

/// One line of plain text, neither empty nor over `most` characters.
fn line(text: &str, most: usize, what: &str) -> Result<String, String> {
    let text = plain(text).trim().to_owned();
    if text.is_empty() || text.chars().count() > most {
        return Err(format!("the {what} is empty or over {most} characters"));
    }
    Ok(text)
}

/// Without control characters, and without the marks that turn the direction
/// of writing, which can make a line read as something else.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
        })
        .collect()
}

/// Whether a link leads to one of [`PLACES`]. Letters, digits and `/._~-`
/// alone, with no `..` and no `//` in the path: nothing that a browser could
/// read as another host or climb out of the project's page with.
pub fn allowed(url: &str) -> bool {
    PLACES.iter().any(|place| {
        url.strip_prefix(place).is_some_and(|path| {
            (path.is_empty() || path.starts_with('/'))
                && !path.contains("..")
                && !path.contains("//")
                && path
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "/._~-".contains(c))
        })
    })
}

/// `2026-12-25` or `2026-12-25T18:30:00Z`, as seconds since 1970.
fn moment(text: &str) -> Option<i64> {
    let (date, time) = match text.split_once('T') {
        Some((date, time)) => (date, time.strip_suffix('Z')?),
        None => (text, "00:00:00"),
    };
    let numbers = |text: &str, mark: char, widths: [usize; 3]| -> Option<[i64; 3]> {
        let mut parts = text.split(mark);
        let mut out = [0; 3];
        for (slot, width) in out.iter_mut().zip(widths) {
            let part = parts.next()?;
            if part.len() != width || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *slot = part.parse().ok()?;
        }
        parts.next().is_none().then_some(out)
    };
    let [year, month, day] = numbers(date, '-', [4, 2, 2])?;
    let [hour, minute, second] = numbers(time, ':', [2, 2, 2])?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=days).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    // Days since 1970, counted in years that begin in March.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let since = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + day - 1 - 719_468;
    Some(since * 86_400 + hour * 3_600 + minute * 60 + second)
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The address in use, or `None` where the lever names one not allowed.
fn address(lever: Option<&str>) -> Option<Url> {
    let text = lever.map(str::trim).filter(|t| !t.is_empty());
    let url = Url::parse(text.unwrap_or(ADDRESS)).ok()?;
    (url.scheme == Scheme::Https || matches!(url.host.as_str(), "127.0.0.1" | "::1")).then_some(url)
}

/// Whether the lever names a place, so that a launcher run from a build folder
/// looks for a message too.
pub fn asked_for() -> bool {
    std::env::var(LEVER).is_ok_and(|v| !v.trim().is_empty())
}

/// Ask for the messages. Blocks, so on a thread; every failure is an empty
/// answer.
pub fn fetch() -> Vec<Message> {
    let url = address(std::env::var(LEVER).ok().as_deref());
    url.map(|url| fetch_from(&url)).unwrap_or_default()
}

fn fetch_from(url: &Url) -> Vec<Message> {
    let client = HttpClient::new(HttpOptions {
        connect_timeout: Duration::from_secs(4),
        io_timeout: Duration::from_secs(4),
        deadline: DEADLINE,
        max_body: MOST_BYTES,
        ..HttpOptions::default()
    });
    // The client asks for `url.path` followed by the path it is given.
    let (folder, file) = url.path.rsplit_once('/').unwrap_or(("", ""));
    let base = Url {
        path: folder.to_owned(),
        ..url.clone()
    };
    match client.request(Method::Get, &base, &format!("/{file}"), &[], None) {
        Ok(answer) if answer.status == 200 => {
            read(&answer.body).map(|(good, _)| good).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// What the player chose, in `launcher-messages.json` beside `launcher.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub off: bool,
    pub dismissed: String,
    /// Where it is kept; one that was not loaded is kept nowhere.
    #[serde(skip)]
    file: Option<PathBuf>,
}

impl Choice {
    fn path() -> Option<PathBuf> {
        Some(
            crate::machine::path()
                .ok()?
                .with_file_name("launcher-messages.json"),
        )
    }
    /// A file that is missing or does not read is a player who chose nothing.
    pub fn load() -> Self {
        let file = Self::path();
        let kept = file.as_deref().map(Self::load_from).unwrap_or_default();
        Self { file, ..kept }
    }
    fn load_from(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        self.file.as_deref().map_or(Ok(()), |p| self.save_to(p))
    }
    fn save_to(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let pending = path.with_extension(format!("{}.pending", std::process::id()));
        std::fs::write(&pending, bytes)
            .and_then(|()| std::fs::rename(&pending, path))
            .map_err(|e| {
                let _ = std::fs::remove_file(&pending);
                format!("Choice not kept: {e}")
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_master::stand_in::{Answer, StandIn};
    use std::time::Instant;

    fn sheet(message: &str) -> String {
        format!(r#"{{"schema":1,"messages":[{message}]}}"#)
    }
    fn one(fields: &str) -> Result<Message, String> {
        let text = sheet(&format!(r#"{{"id":"a","title":"A title"{fields}}}"#));
        let (mut good, faults) = read(text.as_bytes())?;
        good.pop().ok_or_else(|| faults.join(" "))
    }

    #[test]
    fn a_message_is_read_and_what_is_not_known_is_passed_over() {
        let message = one(
            r#","text":" One line \r\nand\tanother ","important":true,"colour":"pink",
            "link":{"label":"READ MORE","url":"https://openmercs.com/news/launch"}"#,
        )
        .unwrap();
        assert_eq!(message.text, "One line\nand another");
        assert!(message.important);
        assert_eq!(message.link.unwrap().label, "READ MORE");
        assert_eq!(one("").unwrap().text, "");
    }

    /// A fault costs the one message it is in, and is told to its writer.
    #[test]
    fn a_faulty_message_is_left_out_and_the_others_stay() {
        let text = r#"{"schema":1,"messages":[
            {"id":"a","title":""},
            {"id":"b","title":"Good"},
            {"id":"c","title":"Bad date","from":"25/12/2026"}]}"#;
        let (good, faults) = read(text.as_bytes()).unwrap();
        assert_eq!(good.len(), 1);
        assert_eq!(good[0].id, "b");
        assert_eq!(faults.len(), 2);
        assert!(faults[1].starts_with("Message 3: ") && faults[1].contains("25/12/2026"));
        for broken in ["", "{", "[]", r#"{"schema":2,"messages":[]}"#, "<html>"] {
            assert!(read(broken.as_bytes()).is_err(), "{broken:?}");
        }
        let long = "x".repeat(MOST_BYTES);
        assert!(read(sheet(&long).as_bytes()).is_err());
        assert!(one(&format!(r#","text":"{}""#, "x".repeat(601))).is_err());
        assert!(one(r#","text":"1\n2\n3\n4\n5\n6\n7""#).is_err());
        assert!(one(r#","versions":"new""#).is_err());
    }

    #[test]
    fn marks_that_hide_or_turn_the_text_are_dropped() {
        let message = one(r#","text":"safe\u202egnp.exe\u200b \u0007end""#).unwrap();
        assert_eq!(message.text, "safegnp.exe end");
    }

    #[test]
    fn a_link_leads_only_to_the_projects_own_pages() {
        for good in [
            "https://openmercs.com",
            "https://openmercs.com/",
            "https://www.openmercs.com/news/1.0.2",
            "https://github.com/Alopexus/OpenMercs",
            "https://github.com/Alopexus/OpenMercs/releases/tag/v1.0.2",
        ] {
            assert!(allowed(good), "{good}");
        }
        for bad in [
            "http://openmercs.com",
            "https://openmercs.com.evil.test/",
            "https://openmercs.com@evil.test/",
            "https://openmercs.com:8443/",
            "https://openmercs.com//evil.test",
            "https://openmercs.com/\\evil.test",
            "https://openmercs.com/go?to=https://evil.test",
            "https://github.com/Alopexus/OpenMercsEvil",
            "https://github.com/Alopexus/OpenMercs/../../evil/tool",
            "https://github.com/Alopexus/OpenMercs/%2e%2e/%2e%2e/evil",
            "https://github.com/evil/OpenMercs",
            "HTTPS://OPENMERCS.COM/",
            "file:///C:/Windows",
            "",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }

    #[test]
    fn moments_are_counted_as_the_calendar_has_them() {
        assert_eq!(moment("1970-01-01"), Some(0));
        assert_eq!(moment("2000-02-29"), Some(951_782_400));
        assert_eq!(moment("2026-12-25"), Some(1_798_156_800));
        assert_eq!(moment("2026-12-25T18:30:05Z"), Some(1_798_223_405));
        for bad in [
            "2026-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-12-25T24:00:00Z",
            "2026-12-25T18:30:00",
            "2026-12-25 18:30",
            "26-12-25",
            "2026-12-2५",
            "+026-12-25",
        ] {
            assert_eq!(moment(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_message_keeps_to_its_time_and_its_versions() {
        let m = one(r#","from":"2026-12-25","until":"2026-12-27","versions":"<1.0.2""#).unwrap();
        let day = |d: &str| moment(d).unwrap();
        assert!(!m.is_for("1.0.1", day("2026-12-25") - 1));
        assert!(m.is_for("1.0.1", day("2026-12-25")));
        assert!(m.is_for("1.0.1", day("2026-12-27") - 1));
        assert!(!m.is_for("1.0.1", day("2026-12-27")));
        assert!(!m.is_for("1.0.2", day("2026-12-26")));
        assert!(!m.is_for("1.0.2-preview.1", day("2026-12-26")));
        assert!(!m.is_for("a build folder", day("2026-12-26")));
        assert!(one("").unwrap().is_for("a build folder", 0));
    }

    /// Players on an old version are told to update, the others the news; and
    /// a message put away does not bring up the one below it.
    #[test]
    fn the_first_that_applies_is_shown_until_it_is_put_away() {
        let text = r#"{"schema":1,"messages":[
            {"id":"old","title":"Please update","versions":"<1.0.2"},
            {"id":"new","title":"Welcome"},
            {"id":"older","title":"Last week"}]}"#;
        let (all, _) = read(text.as_bytes()).unwrap();
        let shown = |version, dismissed| choose(&all, version, 0, dismissed).map(|m| m.id.as_str());
        assert_eq!(shown("1.0.1", ""), Some("old"));
        assert_eq!(shown("1.0.2", ""), Some("new"));
        assert_eq!(shown("1.0.2", "older"), Some("new"));
        assert_eq!(shown("1.0.2", "new"), None);
        assert_eq!(shown("1.0.1", "new"), Some("old"));
    }

    #[test]
    fn the_lever_takes_a_secure_address_or_this_computer() {
        assert_eq!(address(None).unwrap().to_string(), ADDRESS);
        assert_eq!(address(Some("  ")).unwrap().to_string(), ADDRESS);
        assert!(address(Some("http://127.0.0.1:8787/v1.json")).is_some());
        assert!(address(Some("http://motd.openmercs.com/v1.json")).is_none());
        assert!(address(Some("junk")).is_none());
    }

    /// The request goes where it should and carries nothing of the player.
    #[test]
    fn a_message_is_fetched_and_nothing_is_told_of_the_player() {
        let stand_in =
            StandIn::start(|_| Answer::json(200, sheet(r#"{"id":"a","title":"Hello"}"#))).unwrap();
        let url = Url::parse(&format!("{}/v1.json", stand_in.url())).unwrap();
        let got = fetch_from(&url);
        assert_eq!(got.len(), 1);
        let seen = stand_in.requests();
        assert_eq!(seen.len(), 1);
        let asked = &seen[0];
        assert_eq!(
            (
                asked.method.as_str(),
                asked.path.as_str(),
                asked.query.as_str()
            ),
            ("GET", "/v1.json", "")
        );
        assert!(asked.body.is_empty());
        let mut names: Vec<_> = asked.headers.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["accept", "connection", "host", "user-agent"]);
    }

    /// Whatever comes back, there is an answer in time, and it is no message.
    #[test]
    fn every_failure_is_silence_within_the_deadline() {
        let gone = {
            let stand_in = StandIn::start(|_| Answer::default()).unwrap();
            format!("{}/v1.json", stand_in.url())
        };
        let begun = Instant::now();
        assert!(fetch_from(&Url::parse(&gone).unwrap()).is_empty());
        let answers: [fn() -> Answer; 5] = [
            || Answer::json(404, sheet(r#"{"id":"a","title":"Not there"}"#)),
            || Answer::json(301, sheet(r#"{"id":"a","title":"Moved"}"#)),
            || Answer::json(200, "<html>A page</html>".into()),
            || Answer::json(200, "x".repeat(MOST_BYTES + 1)),
            || Answer {
                raw: Some(b"not HTTP at all\r\n\r\n".to_vec()),
                ..Answer::default()
            },
        ];
        for answer in answers {
            let stand_in = StandIn::start(move |_| answer()).unwrap();
            let url = Url::parse(&format!("{}/v1.json", stand_in.url())).unwrap();
            assert!(fetch_from(&url).is_empty());
        }
        assert!(begun.elapsed() < DEADLINE, "{:?}", begun.elapsed());
        // One byte now and then, so that no single read is ever late.
        let slow = StandIn::start(|_| Answer {
            drip: Some(Duration::from_millis(200)),
            ..Answer::json(200, sheet(r#"{"id":"a","title":"Slow"}"#))
        })
        .unwrap();
        let begun = Instant::now();
        let url = Url::parse(&format!("{}/v1.json", slow.url())).unwrap();
        assert!(fetch_from(&url).is_empty());
        assert!(
            begun.elapsed() < DEADLINE + Duration::from_secs(2),
            "{:?}",
            begun.elapsed()
        );
    }

    #[test]
    fn the_choice_is_kept_and_a_broken_file_is_no_choice() {
        let dir = std::env::temp_dir().join(format!("mercs-messages-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("launcher-messages.json");
        assert_eq!(Choice::load_from(&path), Choice::default());
        let choice = Choice {
            off: true,
            dismissed: "a".into(),
            file: None,
        };
        choice.save_to(&path).unwrap();
        assert_eq!(Choice::load_from(&path), choice);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Choice::load_from(&path), Choice::default());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
