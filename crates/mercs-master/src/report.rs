//! **The game's side of the bug-report relay** (`tools/master-server/
//! PROTOCOL.md`, *Reports*; go-live plan, section 16): the title, the
//! player's text, the build, the scene and the scrubbed zip, posted as one
//! `multipart/form-data` request. The game holds no token. [`form`] is the
//! form the game and its launcher share, [`names`] what takes a player's and
//! a computer's name out of it.

pub mod form;
pub mod names;

use std::time::Duration;

use crate::http::{HttpClient, HttpOptions, Method, Url};
use crate::master::{MasterError, answer};
use crate::protocol::ErrorCode;

/// The zip's largest size the relay takes (PROTOCOL.md, *Limits*).
pub const ZIP_MAX_BYTES: usize = 4 * 1024 * 1024;
/// The title's longest, in characters.
pub const TITLE_MAX_CHARS: usize = 120;
/// The text's longest, in characters.
pub const TEXT_MAX_CHARS: usize = 4000;

/// **A report** as the relay takes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub title: String,
    pub text: String,
    /// [`crate::listing_version`]'s form: letters, digits and `._+-`.
    pub build: String,
    /// The scene the player was in; empty from the menus.
    pub scene: String,
    pub zip: Vec<u8>,
}

/// **What the relay answered**: the issue it opened.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Sent {
    pub id: String,
    pub issue: u64,
    pub url: String,
}

impl Report {
    /// Why this report would be refused before it is sent, in the
    /// player's words; none when it may go.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        let title = self.title.trim();
        if title.is_empty() {
            return Some("Give the report a title.".to_owned());
        }
        if title.chars().count() > TITLE_MAX_CHARS || title.chars().any(char::is_control) {
            return Some(format!(
                "The title must be one line of at most {TITLE_MAX_CHARS} characters."
            ));
        }
        if self.text.chars().count() > TEXT_MAX_CHARS {
            return Some(format!(
                "The text may be at most {TEXT_MAX_CHARS} characters."
            ));
        }
        zip_problem(self.zip.len())
    }

    /// The request's body, the parts in the order the relay documents.
    #[must_use]
    pub fn multipart(&self, boundary: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.zip.len() + 1024);
        let mut text_part = |name: &str, value: &str| {
            out.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
                )
                .as_bytes(),
            );
        };
        text_part("title", self.title.trim());
        text_part("text", &self.text);
        text_part("build", &self.build);
        text_part("scene", &self.scene);
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"zip\"; filename=\"report.zip\"\r\nContent-Type: application/zip\r\n\r\n"
            )
            .as_bytes(),
        );
        out.extend_from_slice(&self.zip);
        out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        out
    }
}

/// Why a zip of `bytes` would be refused; none when it may go.
fn zip_problem(bytes: usize) -> Option<String> {
    (bytes > ZIP_MAX_BYTES).then(|| {
        format!(
            "The report's zip is over the relay's {} MB; it stays on this computer.",
            ZIP_MAX_BYTES / (1024 * 1024)
        )
    })
}

/// **Post a report** to the relay at `relay` (its base address, as the
/// master's: `https://...`): `POST /v1/reports`. The deadline is the
/// options' own; a zip of a few megabytes wants more than a list's.
pub fn post(relay: &str, report: &Report, options: HttpOptions) -> Result<Sent, MasterError> {
    let base = Url::parse(relay)?;
    let boundary = format!(
        "OpenMercsReport{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    let content_type = format!("multipart/form-data; boundary={boundary}");
    let body = report.multipart(&boundary);
    let r = HttpClient::new(options).request(
        Method::Post,
        &base,
        "/v1/reports",
        &[("Content-Type", content_type.as_str())],
        Some(&body),
    )?;
    answer(&r, 201)
}

/// A post's limits: a megabyte or two of zip over a slow line.
#[must_use]
pub fn post_options() -> HttpOptions {
    HttpOptions {
        connect_timeout: Duration::from_secs(10),
        io_timeout: Duration::from_secs(30),
        deadline: Duration::from_secs(120),
        ..HttpOptions::default()
    }
}

/// **What came of a post, in the player's words.**
#[must_use]
pub fn plain(error: &MasterError) -> String {
    match error.code() {
        Some(ErrorCode::NotFound) => {
            "Reports are not being taken at the moment. Nothing was sent; the zip stays on this computer.".to_owned()
        }
        Some(ErrorCode::RateLimited) => {
            let wait = error
                .retry_after()
                .map_or(String::new(), |d| format!(" Try again in {} minutes.", d.as_secs().div_ceil(60)));
            format!("Too many reports from this address.{wait}")
        }
        Some(ErrorCode::BodyTooLarge) => "The report is too large for the relay.".to_owned(),
        Some(ErrorCode::IssueFailed) => {
            "The developers have your report, though its public issue could not be opened. There is no need to send it again."
                .to_owned()
        }
        Some(ErrorCode::ReportsFull) => {
            "No more reports are being taken today. Nothing was sent; try again tomorrow.".to_owned()
        }
        None if matches!(error, MasterError::Http(_)) => {
            format!("The report was not sent. Check your connection and press SEND again. ({error})")
        }
        _ => format!("The report was not sent: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stand_in::{Answer, StandIn};

    fn report() -> Report {
        Report {
            title: " It froze ".into(),
            text: "On landing.\nTwice.".into(),
            build: "0.1.0-p27-785c7d49".into(),
            scene: "sig2scn1".into(),
            zip: vec![0x50, 0x4b, 3, 4, 0, 255, 13, 10, 9],
        }
    }

    /// **The post, against a stand-in relay on the loopback**: one
    /// multipart request to `/v1/reports` carrying exactly the five parts
    /// (the zip's bytes untouched) and no credential; the answer read; a
    /// refusal said in the player's words; and a report that would be
    /// refused is never sent.
    #[test]
    fn a_report_is_posted_as_the_relay_documents_it() {
        let relay = StandIn::start(|_| {
            Answer::json(
                201,
                r#"{"id":"0123456789abcdef0123456789abcdef","issue":42,"url":"https://tracker.example/issues/42"}"#
                    .into(),
            )
        })
        .unwrap();
        let sent = post(&relay.url(), &report(), post_options()).unwrap();
        assert_eq!(
            (sent.issue, sent.url.as_str()),
            (42, "https://tracker.example/issues/42")
        );
        let seen = relay.requests();
        assert_eq!(seen.len(), 1);
        let req = &seen[0];
        assert_eq!(
            (req.method.as_str(), req.path.as_str()),
            ("POST", "/v1/reports")
        );
        let boundary = req
            .header("content-type")
            .and_then(|t| t.strip_prefix("multipart/form-data; boundary="))
            .expect("a multipart post");
        assert!(
            req.header("authorization").is_none(),
            "the game holds no token"
        );
        let body = &req.body;
        let text = String::from_utf8_lossy(body);
        let names: Vec<&str> = text
            .split("form-data; name=\"")
            .skip(1)
            .filter_map(|p| p.split('"').next())
            .collect();
        assert_eq!(names, ["title", "text", "build", "scene", "zip"]);
        assert!(text.contains("\r\n\r\nIt froze\r\n"), "the title trimmed");
        assert!(text.contains("\r\n\r\nOn landing.\nTwice.\r\n"));
        assert!(text.contains(&format!("\r\n\r\n{}\r\n", report().build)));
        let zip = report().zip;
        let at = body
            .windows(zip.len())
            .position(|w| w == zip.as_slice())
            .expect("the zip's bytes are in the body, as they were");
        assert!(body[at + zip.len()..].starts_with(format!("\r\n--{boundary}--\r\n").as_bytes()));

        // A refusal is said plainly; one the game would make itself is not sent.
        let limited = StandIn::start(|_| Answer {
            headers: vec![("Retry-After".into(), "1800".into())],
            ..Answer::json(
                429,
                r#"{"error":{"code":"rate_limited","message":"slow down"}}"#.into(),
            )
        })
        .unwrap();
        let e = post(&limited.url(), &report(), post_options()).unwrap_err();
        assert_eq!(
            plain(&e),
            "Too many reports from this address. Try again in 30 minutes."
        );
        let mut big = report();
        big.zip = vec![0; ZIP_MAX_BYTES + 1];
        assert!(big.problem().unwrap().contains("over the relay's 4 MB"));
        let mut untitled = report();
        untitled.title = "  ".into();
        assert_eq!(
            untitled.problem().as_deref(),
            Some("Give the report a title.")
        );
        assert_eq!(report().problem(), None);
    }
}
