//! **The face tasks a mission's resources carry**: `TSK\0` of type 1, which
//! rewrites a node's face surface words on a period. spa2's cages are turned
//! black with it, the star clusters of seven maps twinkle with it, and a few
//! lights blink.
//!
//! Read from both Titanium simulation builds (G8, 2026-10-19): the 16-bit
//! `mercsw.dll`'s handler is the task table `0x100A1130`'s entry 1,
//! `0x1000DF2A`; the unpacked 8-bit `MERCSW.DLL`'s is entry 1 of its table
//! `0x10083190`, `0x10009850`. The two have the same shape. See
//! `docs/behavior/face-tasks.md`.
//!
//! - **Create** (message 0) splits the text at `;` (`strchr`, `0x3B`),
//!   reads at most [`MAX_FRAMES`] frames with `strtok` on `,` and stores
//!   each as `strtol(frame, 0, 0) << 4` (`shl eax, 4` at `0x1000E021`; 8-bit
//!   `0x1000997F`), and finds the node by `atoi` of the text before the `;`.
//! - **Tick** (message 1) takes `k = (clock / interval) mod frames` and, for
//!   every face `i` of the node's own model, writes frame `(k + i) mod
//!   frames` as face `i`'s whole surface word (`0x10004631`, stride `0x24`;
//!   8-bit `0x10002D20`). An interval of 0 is taken as 1 (`0x1000DF36`).
//!
//! What this module decides is only what the chunk says and which word a
//! face carries at a clock. What the word draws is the client's.

/// The task type of a face task: the dispatch table `0x100A1130`'s index 1.
pub const FACE_TASK_TYPE: i16 = 1;

/// The most frames the create arm reads (`cmp [edx + 0xc], 0x10` at
/// `0x1000E00A`); the rest of the text is ignored.
pub const MAX_FRAMES: usize = 16;

/// A type 1 task's text, parsed as `0x1000DF2A`'s create arm parses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceTask {
    /// The node whose faces it rewrites: an **authored** instance key in the
    /// resource the task is read from, rebased by the namespace in force
    /// (`0x1007076A`) before the object is found (`0x1005E7FB`).
    pub node_key: i32,
    /// The surface words it writes, each `strtol(frame) << 4`, in order.
    /// Never empty for a parsed task.
    pub frames: Vec<u16>,
}

impl FaceTask {
    /// **The surface word face `face` carries at `clock`**, with the task's
    /// `interval` (0 is taken as 1): frame `(clock / interval + face) mod
    /// frames`, the tick's own arithmetic (`idiv` twice at
    /// `0x1000E113`–`0x1000E11A`, then `0x1000E147`).
    #[must_use]
    pub fn word_at(&self, clock: i32, interval: i32, face: usize) -> u16 {
        let count = self.frames.len().max(1) as i64;
        let interval = if interval == 0 {
            1
        } else {
            i64::from(interval)
        };
        // `idiv` truncates toward zero, and so does `/`; a negative clock
        // never reaches a mission, and `rem_euclid` keeps the index in range
        // if one did.
        let k = (i64::from(clock) / interval) % count;
        let index = (k + face as i64).rem_euclid(count) as usize;
        self.frames.get(index).copied().unwrap_or(0)
    }
}

/// Parse a type 1 task's text. `None` without the `;` or with no frame: a
/// task the handler would build with no frames, which writes nothing (the
/// tick's `idiv` by a zero count is never reached by shipped data).
#[must_use]
pub fn parse_face_task(text: &str) -> Option<FaceTask> {
    let (node, rest) = text.split_once(';')?;
    let frames: Vec<u16> = rest
        .split(',')
        .filter(|token| !token.is_empty())
        .take(MAX_FRAMES)
        .map(|token| (strtol(token) << 4) as u16)
        .collect();
    if frames.is_empty() {
        return None;
    }
    Some(FaceTask {
        node_key: atoi(node),
        frames,
    })
}

/// `strtol(text, NULL, 0)`: leading whitespace, a sign, then a base read off
/// the prefix (`0x` hexadecimal, a leading `0` octal, decimal otherwise),
/// and zero where no digit follows. Only the low 32 bits survive, as in the
/// handler's `eax`.
fn strtol(text: &str) -> i32 {
    let trimmed = text.trim_start();
    let (negative, body) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let (radix, digits) = if let Some(hex) = body
        .strip_prefix("0x")
        .or_else(|| body.strip_prefix("0X"))
        .filter(|rest| rest.as_bytes().first().is_some_and(u8::is_ascii_hexdigit))
    {
        (16, hex)
    } else if body.starts_with('0') {
        (8, body)
    } else {
        (10, body)
    };
    let mut value: i64 = 0;
    for byte in digits.bytes() {
        let Some(digit) = char::from(byte).to_digit(radix) else {
            break;
        };
        value = (value * i64::from(radix) + i64::from(digit)).min(i64::from(i32::MAX) + 1);
    }
    let value = if negative { -value } else { value };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// `atoi`: zero where no number leads the text.
fn atoi(text: &str) -> i32 {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    let sign_len = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    let digits = bytes[sign_len..]
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .count();
    trimmed[..sign_len + digits].parse::<i64>().map_or(0, |v| {
        v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    })
}

/// **The palette index a class 0 surface word draws** (every shipped frame
/// is under 256, so every word a face task writes is class 0). The
/// primary surface filter `0x1001AFB0` rebuilds a class 0 word as
/// `((word & 0xF00) >> 4) | ((word & 0xFF) >> 4)` (`0x1001B33C`–
/// `0x1001B37A`; the alternative that forces `0xF0` is gated on
/// `[0x1009E950]`, which nothing writes), and the dispatcher's class 0 arm
/// (`0x10053153`) colours every corner from the device palette at the
/// result's low byte. So a face task's frame `n` (stored as `n << 4`) draws
/// palette entry `n` for `n` under 256: `0` black on spa2's cages, `88` to
/// `95` on the twinkling stars.
#[must_use]
pub fn class0_palette_index(word: u16) -> u8 {
    (((word & 0x0F00) >> 4) | ((word & 0x00FF) >> 4)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    /// spa2's cage tasks, a star's twinkle and a blinker, verbatim.
    fn the_shipped_texts_read_as_the_handler_reads_them() {
        let cage = parse_face_task("3;0").expect("a task");
        assert_eq!(cage.node_key, 3);
        assert_eq!(cage.frames, vec![0]);
        let star = parse_face_task("12;88,92,93,94,95").expect("a task");
        assert_eq!(star.node_key, 12);
        assert_eq!(star.frames, vec![0x580, 0x5C0, 0x5D0, 0x5E0, 0x5F0]);
        let blinker = parse_face_task("2;8,9,10").expect("a task");
        assert_eq!(blinker.frames, vec![0x80, 0x90, 0xA0]);
    }

    /// The handler reads sixteen frames at most, `strtol` with base 0.
    fn at_most_sixteen_frames_with_strtol_s_bases() {
        let long = (0..20).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        let task = parse_face_task(&format!("1;{long}")).expect("a task");
        assert_eq!(task.frames.len(), MAX_FRAMES);
        assert_eq!(task.frames[15], 15 << 4);
        let bases = parse_face_task("1;0x10,010,08,-1").expect("a task");
        assert_eq!(bases.frames, vec![0x100, 0x80, 0, 0xFFF0]);
        assert_eq!(parse_face_task("7"), None);
        assert_eq!(parse_face_task("7;"), None);
    }

    /// Face `i` carries frame `(clock / interval + i) mod n`; an interval of
    /// 0 is 1.
    fn each_face_steps_through_the_frames_from_its_own_offset() {
        let star = parse_face_task("1;88,92,93,94,95").expect("a task");
        assert_eq!(star.word_at(0, 10, 0), 0x580);
        assert_eq!(star.word_at(9, 10, 0), 0x580);
        assert_eq!(star.word_at(10, 10, 0), 0x5C0);
        assert_eq!(star.word_at(10, 10, 4), 0x580);
        assert_eq!(star.word_at(49, 10, 0), 0x5F0);
        assert_eq!(star.word_at(50, 10, 0), 0x580);
        assert_eq!(star.word_at(3, 0, 0), 0x5E0);
        let cage = parse_face_task("3;0").expect("a task");
        assert!((0..6).all(|face| cage.word_at(12_345, 10, face) == 0));
    }

    /// Frame `n` draws palette entry `n`: the filter folds the mid nibble
    /// back under the low byte's high nibble.
    fn a_frame_draws_its_own_palette_entry() {
        for n in [0u16, 8, 9, 10, 63, 88, 92, 95] {
            assert_eq!(class0_palette_index(n << 4), n as u8, "{n}");
        }
        // The stars' authored word draws entry 16.
        assert_eq!(class0_palette_index(0x0100), 16);
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the facts of `parse_face_task` and the palette index). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_face_task_reads_as_these_rows_say() {
        run_rows(&[
            (
                "the_shipped_texts_read_as_the_handler_reads_them",
                the_shipped_texts_read_as_the_handler_reads_them,
            ),
            (
                "at_most_sixteen_frames_with_strtol_s_bases",
                at_most_sixteen_frames_with_strtol_s_bases,
            ),
            (
                "each_face_steps_through_the_frames_from_its_own_offset",
                each_face_steps_through_the_frames_from_its_own_offset,
            ),
            (
                "a_frame_draws_its_own_palette_entry",
                a_frame_draws_its_own_palette_entry,
            ),
        ]);
    }
}
