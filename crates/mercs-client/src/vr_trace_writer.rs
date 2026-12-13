//! **The VR trace's rows go to their file on a thread of their own** (B11).
//!
//! The owner's headset stutters (his traces of wave 5's stages 4 to 6, 34
//! frames over 100 ms in seven flights) all fell on a frame whose tail wrote
//! the trace's file: `std`'s `BufWriter` of 8 KiB calls the file system
//! about every third row of ~2.2 KB, and every one of the 34 stalls fell on
//! such a frame, where one in three would by chance. Stage 6's tail split
//! (B10) names the phase, `trace_gpu`, the trace writing the rows its GPU
//! timers completed, with the window's thread off the processor for all of
//! it (128 and 259 ms): a `WriteFile` that the file system held. The
//! phase's own time follows the writes (its median 0.038 ms on a frame that
//! wrote, 0.014 on one that did not, in both flights); it makes no call on
//! the GPU.
//!
//! So the window's thread now formats a row and hands it to a writer thread
//! over a bounded queue ([`QUEUE_ROWS`]) with `try_send`: it never waits on
//! the file system. A row the queue has no room for (the file held for
//! longer than the queue's ~45 s at 90 Hz) is dropped and counted, never
//! waited for. The writer keeps the trace's flush every second's rows, into
//! a buffer of [`BUFFER_BYTES`], so a flight that ends badly keeps most of
//! its trace.
//!
//! [`WRITER_ENV`]`=inline` writes on the window's thread as before (the
//! control, and a way back); the trace's opening line says which.

use std::io::{BufWriter, Write};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::JoinHandle;

/// The lever: `inline` writes the rows on the window's thread (the trace's
/// writer before B11, the control); unset, empty or `thread` on a thread of
/// their own.
pub const WRITER_ENV: &str = "MERCS_VR_TRACE_WRITER";

/// **Rows the queue holds** for the writer: about 45 s of rows at 90 Hz
/// (some 10 MB of ~2.2 KB rows) before a row is dropped rather than waited
/// for.
pub const QUEUE_ROWS: usize = 4096;

/// The writer thread's buffer, bytes: the file system is called about
/// twice a second's rows rather than every third row.
pub const BUFFER_BYTES: usize = 1 << 20;

/// **Where the rows are written.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// On a thread of their own, never waited for (B11, the default).
    Thread,
    /// On the window's thread, through an 8 KiB buffer, as before B11.
    Inline,
}

impl Mode {
    /// **The mode from the lever's word**: unset, empty or `thread` the
    /// thread; `inline` the window's thread; `Err` says why a word does not
    /// read (the thread then stands).
    pub fn of(word: Option<&str>) -> Result<Self, String> {
        match word.map(str::trim) {
            None | Some("") => Ok(Self::Thread),
            Some(w) if w.eq_ignore_ascii_case("thread") => Ok(Self::Thread),
            Some(w) if w.eq_ignore_ascii_case("inline") => Ok(Self::Inline),
            Some(w) => Err(format!(
                "vr: {WRITER_ENV}={w} is neither thread nor inline; the trace's rows are written on a thread of their own"
            )),
        }
    }

    /// This flight's mode, from [`WRITER_ENV`] (a word that does not read
    /// is said).
    #[must_use]
    pub fn from_env() -> Self {
        let word = std::env::var(WRITER_ENV).ok();
        Self::of(word.as_deref()).unwrap_or_else(|warning| {
            println!("{warning}");
            Self::Thread
        })
    }

    /// Its words, for the trace's opening line.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Thread => "on a thread of their own, never waited for",
            Self::Inline => "on the window's thread",
        }
    }
}

/// What the writer thread did: the rows it wrote, and why it stopped
/// early, if it did.
struct Outcome {
    written: u64,
    error: Option<String>,
}

enum Sink {
    Inline {
        out: BufWriter<Box<dyn Write + Send>>,
        written: u64,
    },
    Thread {
        rows: Option<SyncSender<String>>,
        thread: Option<JoinHandle<Outcome>>,
    },
    Stopped,
}

/// **What the writer did over the trace**, when it is finished.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Finished {
    /// Rows written to the file.
    pub written: u64,
    /// Rows the queue had no room for.
    pub dropped: u64,
    /// Why the writing stopped early, if it did.
    pub error: Option<String>,
}

/// **The trace's writer**: its rows, one line each, after its header.
pub struct Writer {
    sink: Sink,
    flush_every: u64,
    dropped: u64,
}

impl Writer {
    /// **A writer of `out`**, `header` written first, in `mode`; flushed
    /// every `flush_every` rows; a thread's queue of `queue_rows`. `Err`
    /// where the header does not write or the thread does not start.
    pub fn start(
        out: Box<dyn Write + Send>,
        header: &str,
        mode: Mode,
        flush_every: u64,
        queue_rows: usize,
    ) -> std::io::Result<Self> {
        let flush_every = flush_every.max(1);
        let sink = match mode {
            Mode::Inline => {
                let mut out = BufWriter::new(out);
                writeln!(out, "{header}")?;
                Sink::Inline { out, written: 0 }
            }
            Mode::Thread => {
                let mut out = BufWriter::with_capacity(BUFFER_BYTES, out);
                writeln!(out, "{header}")?;
                let (rows, queue) = mpsc::sync_channel::<String>(queue_rows.max(1));
                let thread = std::thread::Builder::new()
                    .name("vr-trace-writer".into())
                    .spawn(move || write_rows(out, &queue, flush_every))?;
                Sink::Thread {
                    rows: Some(rows),
                    thread: Some(thread),
                }
            }
        };
        Ok(Self {
            sink,
            flush_every,
            dropped: 0,
        })
    }

    /// **One row**, `line` without its newline. On the thread it is queued
    /// and never waited for (a full queue drops it, counted); inline it is
    /// written here. `Err` says why the writing stopped; nothing more is
    /// written after it.
    pub fn row(&mut self, line: String) -> Result<(), String> {
        let stopped = match &mut self.sink {
            Sink::Inline { out, written } => {
                let result = writeln!(out, "{line}").and_then(|()| {
                    if (*written + 1) % self.flush_every == 0 {
                        out.flush()
                    } else {
                        Ok(())
                    }
                });
                match result {
                    Ok(()) => {
                        *written += 1;
                        return Ok(());
                    }
                    Err(error) => error.to_string(),
                }
            }
            Sink::Thread { rows, thread } => {
                let Some(sender) = rows.as_ref() else {
                    return Err("the writer is finished".into());
                };
                match sender.try_send(line) {
                    Ok(()) => return Ok(()),
                    Err(TrySendError::Full(_)) => {
                        self.dropped += 1;
                        return Ok(());
                    }
                    Err(TrySendError::Disconnected(_)) => {
                        rows.take();
                        thread
                            .take()
                            .and_then(|t| t.join().ok())
                            .and_then(|o| o.error)
                            .unwrap_or_else(|| "the writer thread ended".into())
                    }
                }
            }
            Sink::Stopped => return Err("the writer stopped".into()),
        };
        self.sink = Sink::Stopped;
        Err(stopped)
    }

    /// **The rows written, flushed**: the thread's queue drained and the
    /// thread joined (the flight is over, so this one wait is the trace's
    /// last). Once; later calls find nothing more.
    pub fn finish(&mut self) -> Finished {
        let dropped = self.dropped;
        match std::mem::replace(&mut self.sink, Sink::Stopped) {
            Sink::Inline { mut out, written } => Finished {
                written,
                dropped,
                error: out.flush().err().map(|e| e.to_string()),
            },
            Sink::Thread { rows, thread } => {
                drop(rows);
                let outcome = thread.map(|t| {
                    t.join().unwrap_or_else(|_| Outcome {
                        written: 0,
                        error: Some("the writer thread panicked".into()),
                    })
                });
                let outcome = outcome.unwrap_or(Outcome {
                    written: 0,
                    error: None,
                });
                Finished {
                    written: outcome.written,
                    dropped,
                    error: outcome.error,
                }
            }
            Sink::Stopped => Finished {
                dropped,
                ..Finished::default()
            },
        }
    }

    /// Rows dropped so far for want of room in the queue.
    #[cfg(test)]
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

/// **The writer thread**: each row as it comes, a flush every
/// `flush_every`, and a last flush when the queue closes.
fn write_rows(
    mut out: BufWriter<Box<dyn Write + Send>>,
    queue: &Receiver<String>,
    flush_every: u64,
) -> Outcome {
    let mut written = 0_u64;
    for line in queue {
        let result = writeln!(out, "{line}").and_then(|()| {
            if (written + 1) % flush_every == 0 {
                out.flush()
            } else {
                Ok(())
            }
        });
        if let Err(error) = result {
            return Outcome {
                written,
                error: Some(error.to_string()),
            };
        }
        written += 1;
    }
    Outcome {
        written,
        error: out.flush().err().map(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// A file system that holds every call `hold`, keeping what it was given.
    #[derive(Clone)]
    struct Held(Duration, Arc<Mutex<Vec<u8>>>);

    impl Write for Held {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            std::thread::sleep(self.0);
            self.1.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A file system that refuses every call.
    struct Refused;

    impl Write for Refused {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("refused"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::other("refused"))
        }
    }

    /// **A queue with no room drops the row, counted, and never waits**: a
    /// file system holding each call 300 ms behind a writer that flushes
    /// every row, a queue of two, twenty rows handed on at once. None of
    /// the calls waits; the rows the file takes plus those dropped are the
    /// twenty, and those written are the first ones, in order.
    #[test]
    fn a_full_queue_drops_rows_and_never_waits() {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let held = Held(Duration::from_millis(300), Arc::clone(&bytes));
        let mut writer =
            Writer::start(Box::new(held), "head", Mode::Thread, 1, 2).expect("it starts");
        let mut longest = Duration::ZERO;
        for k in 0..20 {
            let at = Instant::now();
            writer.row(format!("row {k}")).expect("it takes the row");
            longest = longest.max(at.elapsed());
        }
        let dropped = writer.dropped();
        let finished = writer.finish();
        assert!(
            longest < Duration::from_millis(100),
            "no row waits: {longest:?}"
        );
        assert!(dropped > 0, "the queue filled");
        assert_eq!(finished.written + finished.dropped, 20);
        assert_eq!(finished.error, None);
        let text = String::from_utf8(bytes.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "head");
        assert_eq!(lines.len() as u64, finished.written + 1);
        for (k, line) in lines[1..].iter().enumerate() {
            assert!(line.starts_with("row "), "{line}");
            if k > 0 {
                let n = |l: &str| l[4..].parse::<u32>().unwrap();
                assert!(n(line) > n(lines[k]), "in order: {lines:?}");
            }
        }
        println!(
            "b11 trace writer: a queue of 2 behind a 300 ms file system: 20 rows, {} written, {} dropped, the longest hand-over {:.3} ms",
            finished.written,
            finished.dropped,
            longest.as_secs_f64() * 1e3
        );
    }

    /// **A writer the file refuses stops and says so**, on its thread and
    /// inline, and takes nothing more.
    #[test]
    fn a_refused_file_stops_the_writer() {
        // Inline: the header goes into the buffer; the refusal comes at the
        // first flush.
        let mut inline = Writer::start(Box::new(Refused), "head", Mode::Inline, 1, 4)
            .expect("the header is buffered");
        assert!(inline.row("a".into()).is_err());
        assert!(inline.row("b".into()).is_err());
        // The thread: its first flush fails, it ends, and a later row
        // hands the error back.
        let mut thread = Writer::start(Box::new(Refused), "head", Mode::Thread, 1, 4)
            .expect("the thread starts");
        let mut stopped = None;
        for k in 0..200 {
            if let Err(error) = thread.row(format!("{k}")) {
                stopped = Some(error);
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(stopped.as_deref(), Some("refused"));
        assert!(thread.row("later".into()).is_err());
    }

    /// **The lever's words**: unset, empty or `thread` the thread; `inline`
    /// the window's thread; anything else said, the thread standing.
    #[test]
    fn the_writer_lever_reads_thread_and_inline() {
        assert_eq!(Mode::of(None), Ok(Mode::Thread));
        assert_eq!(Mode::of(Some(" ")), Ok(Mode::Thread));
        assert_eq!(Mode::of(Some("Thread")), Ok(Mode::Thread));
        assert_eq!(Mode::of(Some(" inline ")), Ok(Mode::Inline));
        assert!(Mode::of(Some("later")).is_err());
    }
}
