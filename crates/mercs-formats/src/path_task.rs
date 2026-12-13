//! **Path tables and the tasks that move an object along one**: `PTBL`, and
//! `TSK\0` of type 5.
//!
//! Read from `mercsw.dll`, SHA-256
//! `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`.
//! See `docs/formats/bwd-path-tasks.md`.
//!
//! A `PTBL` is a named list of points, each a position, three angles and a
//! duration. The loader `0x1006FD5B` appends it to one global table of at most
//! 64 paths (`0x102675E0`, `0x744` bytes an entry, count at `0x100A62E4`) and
//! converts every point field to a float with `fild`. A type 5 task names an
//! object and a path, `"<object>;<mode>,<rotate>,<path>"`, and its handler
//! (`0x1000EB08` onward) sets that object's **local** position and rotation
//! each tick to a smoothed interpolation along the path.
//!
//! What this module decides is only what the chunks say. What a task does with
//! them is `mercs_sim::path_motion`.

/// The bytes before a `PTBL`'s first point: the eight-byte chunk header the
/// loader measures from (`len − 0x48`) and the 64-byte name.
const PATH_POINTS_OFFSET: usize = 0x40;
/// One point: seven `i32`.
const PATH_POINT_SIZE: usize = 0x1C;
/// The loader refuses a path of more points than this (`0x1006FD8D`).
pub const MAX_PATH_POINTS: usize = 0x40;
/// And holds no more paths than this (`0x1006FD84`).
pub const MAX_PATHS: usize = 0x40;
/// The task type that moves an object along a path.
pub const PATH_TASK_TYPE: i16 = 5;

/// One point of a path, as the loader converts it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    /// World units.
    pub position: [f32; 3],
    /// Degrees, in the placement rotation's component order: the three the
    /// handler passes to `0x1005AACC`.
    pub angles: [f32; 3],
    /// The time from this point to the next, in the task's clock units; an
    /// integer the handler divides by (`0x1000F1CC`).
    pub duration: i32,
}

/// A named path.
#[derive(Debug, Clone, PartialEq)]
pub struct PathTable {
    pub name: String,
    pub points: Vec<PathPoint>,
}

impl PathTable {
    /// Whether every point stands in the same place, so the task never moves
    /// its object anywhere but the first point.
    #[must_use]
    pub fn is_stationary(&self) -> bool {
        self.points
            .windows(2)
            .all(|pair| pair[0].position == pair[1].position)
    }
}

/// Read a `PTBL` payload, the bytes after the chunk header. `None` for a
/// payload too short to name a path, or one the loader would refuse for having
/// more than [`MAX_PATH_POINTS`] points.
#[must_use]
pub fn parse_path_table(payload: &[u8]) -> Option<PathTable> {
    let name_bytes = payload.get(..PATH_POINTS_OFFSET)?;
    let name = name_bytes
        .split(|&byte| byte == 0)
        .next()
        .unwrap_or_default();
    let count = (payload.len() - PATH_POINTS_OFFSET) / PATH_POINT_SIZE;
    if count > MAX_PATH_POINTS {
        return None;
    }
    let points = (0..count)
        .map(|index| {
            let at = PATH_POINTS_OFFSET + index * PATH_POINT_SIZE;
            let field = |slot: usize| {
                let start = at + slot * 4;
                i32::from_le_bytes([
                    payload[start],
                    payload[start + 1],
                    payload[start + 2],
                    payload[start + 3],
                ])
            };
            PathPoint {
                position: [field(0) as f32, field(1) as f32, field(2) as f32],
                angles: [field(3) as f32, field(4) as f32, field(5) as f32],
                duration: field(6),
            }
        })
        .collect();
    Some(PathTable {
        name: String::from_utf8_lossy(name).into_owned(),
        points,
    })
}

/// How a task repeats, from its first keyword (`0x1000EBB0`–`0x1000EBFD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathMode {
    /// `loop`: `+0x18 = 0`.
    Loop,
    /// `repeat`: `+0x18 = 1`.
    Repeat,
    /// Anything else, which the shipped tasks spell `oneshot`: `+0x18 = 2`, and
    /// the task ends when the path does.
    OneShot,
}

/// A type 5 task's text, parsed as its handler parses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathTask {
    /// The object, `atoi` of the text before `;`: an **authored** instance key
    /// in the resource the task is read from, which the loader rebases by the
    /// namespace in force (`0x1007076A`) before finding the node.
    pub object_key: i32,
    pub mode: PathMode,
    /// `rotate` exactly, compared with `_stricmp` (`0x1000EC04`).
    pub rotate: bool,
    /// The path's name, matched with `_stricmp` against the table in load order.
    pub path: String,
}

/// Parse a type 5 task's text. `None` for text with no `;`, which the handler
/// leaves without a path and therefore without a task.
#[must_use]
pub fn parse_path_task(text: &str) -> Option<PathTask> {
    let (object, rest) = text.split_once(';')?;
    // `sscanf("%[^,],%[^,],%[^,]")`: three fields up to each comma. A `%[` that
    // matches nothing stops the scan, so a missing field stays empty.
    let mut fields = rest.splitn(3, ',');
    let mode = fields.next().unwrap_or_default();
    let rotate = fields.next().unwrap_or_default();
    let path = fields.next().unwrap_or_default();
    let mode = if mode.eq_ignore_ascii_case("loop") {
        PathMode::Loop
    } else if mode.eq_ignore_ascii_case("repeat") {
        PathMode::Repeat
    } else {
        PathMode::OneShot
    };
    Some(PathTask {
        object_key: atoi(object),
        mode,
        rotate: rotate.eq_ignore_ascii_case("rotate"),
        path: path.to_owned(),
    })
}

/// `atoi`: leading whitespace, an optional sign, then digits until the first
/// non-digit; zero when there are none.
fn atoi(text: &str) -> i32 {
    let trimmed = text.trim_start();
    let (negative, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let value = digits
        .bytes()
        .take_while(u8::is_ascii_digit)
        .fold(0i64, |acc, digit| acc * 10 + i64::from(digit - b'0'));
    let value = if negative { -value } else { value };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(name: &str, points: &[[i32; 7]]) -> Vec<u8> {
        let mut out = vec![0u8; PATH_POINTS_OFFSET];
        out[..name.len()].copy_from_slice(name.as_bytes());
        for point in points {
            for value in point {
                out.extend(value.to_le_bytes());
            }
        }
        out
    }

    /// `tra2are3`'s path and task, verbatim.
    #[test]
    fn a_parked_fighters_path_and_task_read_as_authored() {
        let bytes = table(
            "aero1",
            &[
                [41800, 0, 190700, 0, 90, 0, 27300],
                [41800, 0, 190700, 0, 90, 0, 364],
            ],
        );
        let path = parse_path_table(&bytes).expect("a path");
        assert_eq!(path.name, "aero1");
        assert_eq!(path.points.len(), 2);
        assert!(path.is_stationary());
        let task = parse_path_task("2;oneshot,rotate,aero1").expect("a task");
        assert_eq!(
            task,
            PathTask {
                object_key: 2,
                mode: PathMode::OneShot,
                rotate: true,
                path: "aero1".into(),
            }
        );
        assert_eq!(path.points[0].position, [41800.0, 0.0, 190700.0]);
        assert_eq!(path.points[0].angles, [0.0, 90.0, 0.0]);
        assert_eq!(path.points[0].duration, 27300);
    }

    #[test]
    fn a_moving_path_is_not_stationary_and_the_keywords_are_read_as_the_handler_reads_them() {
        let bytes = table(
            "car1",
            &[[0, 0, 0, 0, 0, 0, 100], [1000, 0, 0, 0, 0, 0, 100]],
        );
        let path = parse_path_table(&bytes).expect("a path");
        let task = parse_path_task(" 4;LOOP,norotate,car1").expect("a task");
        assert_eq!(task.object_key, 4);
        assert_eq!(task.mode, PathMode::Loop);
        assert!(!task.rotate);
        assert!(!path.is_stationary());
        assert_eq!(parse_path_task("no separator"), None);
        assert_eq!(
            parse_path_task("7;repeat,rotate,x").map(|t| t.mode),
            Some(PathMode::Repeat)
        );
    }
}
