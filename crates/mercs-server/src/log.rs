//! **The server's log file** (`mercs-server --log <file>`; ADR 0143, the
//! gaps' group 9): every line the server prints, each with its time.
//!
//! [`say!`](crate::say) prints a line on standard output, as `println!`
//! does, and appends it to the log file when one is open, prefixed with
//! the time in UTC (`2026-11-03 21:04:17.250Z`). The file is appended to,
//! never truncated, so a server started again keeps the last run's lines
//! above its own; each line is written whole as it is said.
//!
//! **Under the full-screen console** (ADR 0154) a said line goes to the
//! screen's log pane instead of standard output ([`capture`]); the figures
//! said every second ([`say_stats!`](crate::say_stats)) go to the file
//! alone there, the status pane showing them. The last [`RECENT`] lines said
//! are kept ([`capture`] hands them over), so the lines said while the
//! match assembled open the screen's log.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

static SINK: Mutex<Option<File>> = Mutex::new(None);

/// How many said lines are kept for a screen that opens later.
pub const RECENT: usize = 2_000;

/// Where said lines go besides the file: standard output, or a screen.
struct Route {
    recent: VecDeque<String>,
    screen: Option<mpsc::Sender<String>>,
}

static ROUTE: Mutex<Route> = Mutex::new(Route {
    recent: VecDeque::new(),
    screen: None,
});

fn route() -> std::sync::MutexGuard<'static, Route> {
    ROUTE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// **Take the said lines for a screen**: the last [`RECENT`] said so far,
/// and every one said from now on, no longer printed, until [`release`].
#[must_use]
pub fn capture() -> (Vec<String>, mpsc::Receiver<String>) {
    let (tx, rx) = mpsc::channel();
    let mut route = route();
    route.screen = Some(tx);
    (route.recent.iter().cloned().collect(), rx)
}

/// Print said lines on standard output again ([`capture`]'s end).
pub fn release() {
    route().screen = None;
}

/// Whether a screen takes the said lines ([`capture`]).
#[must_use]
pub fn captured() -> bool {
    route().screen.is_some()
}

/// **Open the log file**, appending; every line said from now on is also
/// written there.
pub fn open(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    *SINK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(file);
    Ok(())
}

/// Stop writing the log file.
pub fn close() {
    *SINK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// **Say `text`**: printed (or to the screen that [`capture`]d the lines),
/// and written to the log file with its time.
pub fn line(text: &str) {
    {
        let mut route = route();
        if route.recent.len() == RECENT {
            route.recent.pop_front();
        }
        route.recent.push_back(text.to_owned());
        let sent = route
            .screen
            .as_ref()
            .is_some_and(|tx| tx.send(text.to_owned()).is_ok());
        if !sent {
            route.screen = None;
            println!("{text}");
        }
    }
    to_file(text);
}

/// **Say a line of the figures said every second**: printed and written to
/// the file as [`line`] does, but under a screen to the file alone (its
/// status pane shows the figures), and not kept among the recent lines.
pub fn stats_line(text: &str) {
    if !captured() {
        println!("{text}");
    }
    to_file(text);
}

/// Write `text` to the log file alone (a line typed at the console, which
/// the console's window shows already).
pub fn to_file(text: &str) {
    let mut sink = SINK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(file) = sink.as_mut() {
        let mut out = String::with_capacity(text.len() + 32);
        out.push_str(&stamp(SystemTime::now()));
        out.push(' ');
        out.push_str(text);
        out.push('\n');
        let _ = file.write_all(out.as_bytes());
    }
}

/// `time` as `YYYY-MM-DD HH:MM:SS.mmmZ` (UTC).
#[must_use]
pub fn stamp(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs();
    let (days, of_day) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(i64::try_from(days).unwrap_or(0));
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{:03}Z",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60,
        since.subsec_millis()
    )
}

/// The proleptic Gregorian date of a count of days since 1970-01-01
/// (Howard Hinnant's `civil_from_days`).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// **Say a line** (`format!`'s arguments): printed, and written to the log
/// file with its time ([`line`]).
#[macro_export]
macro_rules! say {
    ($($arg:tt)*) => {
        $crate::log::line(&format!($($arg)*))
    };
}

/// **Say a line of the figures said every second** ([`stats_line`]): as
/// [`say!`](crate::say), but kept out of the full-screen console's log
/// pane (ADR 0154).
#[macro_export]
macro_rules! say_stats {
    ($($arg:tt)*) => {
        $crate::log::stats_line(&format!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_time_reads_as_its_date_in_utc() {
        assert_eq!(stamp(UNIX_EPOCH), "1970-01-01 00:00:00.000Z");
        // 2026-11-03 21:04:17.250 UTC.
        let t = UNIX_EPOCH + Duration::from_millis(1_793_739_857_250);
        assert_eq!(stamp(t), "2026-11-03 21:04:17.250Z");
        // A leap day.
        let t = UNIX_EPOCH + Duration::from_secs(951_782_400);
        assert_eq!(stamp(t), "2000-02-29 00:00:00.000Z");
    }

    #[test]
    fn a_screen_takes_the_said_lines_and_gives_them_back() {
        crate::say!("before the screen 7f3a");
        let (recent, said) = capture();
        assert!(captured());
        assert!(recent.iter().any(|l| l == "before the screen 7f3a"));
        crate::say!("under the screen 7f3a");
        // The figures of every second: the file's alone under a screen.
        crate::say_stats!("server: figures 7f3a");
        release();
        crate::say!("after the screen 7f3a");
        let got: Vec<String> = said.try_iter().filter(|l| l.contains("7f3a")).collect();
        assert_eq!(got, ["under the screen 7f3a"]);
        assert!(!captured());
        let (recent, _said) = capture();
        release();
        assert!(!recent.iter().any(|l| l.contains("figures 7f3a")));
    }

    #[test]
    fn said_lines_reach_the_file_with_their_times() {
        let path = std::env::temp_dir().join(format!("mercs-log-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        open(&path).unwrap();
        crate::say!("server: {} ticks", 182);
        to_file("console: status");
        close();
        crate::say!("not in the file");
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].ends_with("Z server: 182 ticks"), "{}", lines[0]);
        assert!(lines[1].ends_with("Z console: status"), "{}", lines[1]);
        assert_eq!(
            lines[0].len(),
            "2026-11-03 21:04:17.250Z server: 182 ticks".len()
        );
        let _ = std::fs::remove_file(&path);
    }
}
