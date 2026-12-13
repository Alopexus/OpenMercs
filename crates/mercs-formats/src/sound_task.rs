//! **The sound tasks a mission's resources carry**: `TSK\0` of type 4 (a
//! looping sound at a node), type 2 (a node turning on a circle), and the
//! `SCRG` chunk that makes a scripted block follow the listener.
//!
//! Read from both Titanium simulation builds: the 16-bit `mercsw.dll`
//! (SHA-256 `0E3D7CCC...2376`) and the unpacked 8-bit `MERCSW.DLL`. Addresses
//! below are the 16-bit build's; the 8-bit build's counterparts are given
//! where they were read. See `docs/behavior/sound-tasks.md`.
//!
//! What this module decides is only what the chunks say, parsed as the
//! handlers parse them. What a runner does with them is
//! `mercs_audio::emitter` and the client's `sound_tasks`.

/// The task type of a looping sound: the dispatch table `0x100A1130`'s
/// index 4, `0x1000E68F` (8-bit `0x10009E30`).
pub const SOUND_TASK_TYPE: i16 = 4;

/// The task type that turns a node on a circle: index 2, `0x1000E3D0`
/// (8-bit `0x10009D36`'s create arm).
pub const ORBIT_TASK_TYPE: i16 = 2;

/// The chunk that names a scripted block's anchor (`0x10071B10`): an `i16`
/// instance key at the payload's start.
pub const SCROLL_GROUP_TAG: &str = "SCRG";

/// Units in a metre, the factor the handler multiplies a sound task's range
/// by at create (`imul edx, edx, 0x64` at `0x1000E76A`; 8-bit
/// `x*5*5*4` at `0x10009F5F`).
pub const RANGE_UNITS_PER_AUTHORED: i32 = 100;

/// A type 4 task's text, parsed as `0x1000E68F`'s create arm parses it:
/// `atoi` of the text before `;` is the node, and the rest goes through
/// `sscanf("%d,%[^,],%d")` (`0x1008B854`; 8-bit `0x1006AAB0`) into the
/// range, the sound's name and the switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundTask {
    /// The node the sound stands at: an **authored** instance key in the
    /// resource the task is read from, rebased by the namespace in force
    /// (`0x1007076A`) before the object is found (`0x1005E7FB`).
    pub node_key: i32,
    /// The range as authored. The handler multiplies it by
    /// [`RANGE_UNITS_PER_AUTHORED`]; beyond that many units from the
    /// listener the voice is let go (`0x10007375`–`0x10007390`).
    pub range: i32,
    /// The `SNDS` resource's name, resolved case-insensitively against the
    /// archive (`0x10061C9E(10, name)`).
    pub sound: String,
    /// The last integer: a task whose value is zero lets its voice go on
    /// every update (`0x1000E80D`), so it is the task's switch. Every
    /// shipped task carries `1`, but `iva1are1`'s windmills carry `10`.
    pub switch: i32,
}

impl SoundTask {
    /// The range in world units, as the handler stores it.
    #[must_use]
    pub fn range_units(&self) -> i64 {
        i64::from(self.range) * i64::from(RANGE_UNITS_PER_AUTHORED)
    }

    /// Whether the task plays at all.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.switch != 0
    }
}

/// Parse a type 4 task's text. `None` for text the scan would leave
/// unfilled: no `;`, or fewer than the three fields. The handler would then
/// keep whatever its fresh allocation held; no shipped task does that.
#[must_use]
pub fn parse_sound_task(text: &str) -> Option<SoundTask> {
    let (node, rest) = text.split_once(';')?;
    let (range, rest) = scan_int(rest)?;
    let rest = rest.strip_prefix(',')?;
    let (sound, rest) = rest.split_once(',')?;
    if sound.is_empty() {
        return None;
    }
    let (switch, _) = scan_int(rest)?;
    Some(SoundTask {
        node_key: atoi(node),
        range,
        sound: sound.to_owned(),
        switch,
    })
}

/// A type 2 task's text, parsed as `0x1000E3D0` parses it: `atoi` before
/// `;`, then `sscanf("%f,%f,%d,%d")` (`0x1008B848`; 8-bit `0x1006AAA4`).
///
/// Each update the handler moves the node's **local** translation along its
/// heading by `2πr / period` a second and turns the heading by
/// `360 / period` degrees a second (`0x1000E589`–`0x1000E683`), the elapsed
/// time being the mission ticks since the last update over 181. So the
/// node runs a circle of radius `r` once every `period` seconds, starting
/// from where it was placed; a negative period runs it the other way.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitTask {
    /// The node it moves, authored, as [`SoundTask::node_key`].
    pub node_key: i32,
    /// The circle's radius in world units, the first number.
    pub radius: f32,
    /// Seconds a turn, the second; negative turns the other way.
    pub period: f32,
    /// The third: zero stills the task (`0x1000E555`).
    pub switch: i32,
}

/// Parse a type 2 task's text. `None` without the `;` or the first three
/// fields, or for a period of zero (a division the handler would make).
#[must_use]
pub fn parse_orbit_task(text: &str) -> Option<OrbitTask> {
    let (node, rest) = text.split_once(';')?;
    let mut fields = rest.split(',');
    let radius: f32 = fields.next()?.trim().parse().ok()?;
    let period: f32 = fields.next()?.trim().parse().ok()?;
    let (switch, _) = scan_int(fields.next()?)?;
    if period == 0.0 || !radius.is_finite() || !period.is_finite() {
        return None;
    }
    Some(OrbitTask {
        node_key: atoi(node),
        radius,
        period,
        switch,
    })
}

/// An `SCRG` payload's anchor key, authored.
#[must_use]
pub fn parse_scroll_group(payload: &[u8]) -> Option<i16> {
    Some(i16::from_le_bytes([*payload.first()?, *payload.get(1)?]))
}

/// `%d`: leading whitespace, an optional sign and at least one digit; the
/// value and what follows it.
fn scan_int(text: &str) -> Option<(i32, &str)> {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    let sign_len = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    let digits = bytes[sign_len..]
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digits == 0 {
        return None;
    }
    let end = sign_len + digits;
    let value: i64 = trimmed[..end].parse().ok()?;
    Some((
        value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        &trimmed[end..],
    ))
}

/// `atoi`: zero where [`scan_int`] finds no number.
fn atoi(text: &str) -> i32 {
    scan_int(text).map_or(0, |(value, _)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `lut4are2`'s fire and `wol1scri`'s first rain emitter, verbatim.
    #[test]
    fn the_fire_and_the_rain_read_as_authored() {
        assert_eq!(
            parse_sound_task("6;400,mecfire1,1"),
            Some(SoundTask {
                node_key: 6,
                range: 400,
                sound: "mecfire1".into(),
                switch: 1,
            })
        );
        let rain = parse_sound_task("1;50000,rain,1").expect("a task");
        assert_eq!(rain.range_units(), 5_000_000);
        assert!(rain.is_on());
        assert_eq!(
            parse_sound_task("4;50000,windmill,10").map(|t| t.switch),
            Some(10)
        );
    }

    #[test]
    fn text_the_scan_would_leave_unfilled_is_no_task() {
        assert_eq!(parse_sound_task("6"), None);
        assert_eq!(parse_sound_task("6;400"), None);
        assert_eq!(parse_sound_task("6;400,,1"), None);
        assert_eq!(parse_sound_task("6;x,mecfire1,1"), None);
        assert_eq!(parse_sound_task("6;400,mecfire1"), None);
    }

    /// `wol1scri`'s four turning nodes, verbatim.
    #[test]
    fn the_scripted_blocks_circles_read_as_authored() {
        let orbit = parse_orbit_task("1;30000,30,1").expect("a task");
        assert_eq!(orbit.node_key, 1);
        assert!((orbit.radius - 30_000.0).abs() < f32::EPSILON);
        assert!((orbit.period - 30.0).abs() < f32::EPSILON);
        assert_eq!(orbit.switch, 1);
        let reverse = parse_orbit_task("2;50000,-20,1").expect("a task");
        assert!(reverse.period < 0.0);
        assert_eq!(parse_orbit_task("3;40000,0,1"), None, "no period");
    }

    #[test]
    fn a_scroll_group_names_its_anchor() {
        assert_eq!(parse_scroll_group(&[0, 0, 0, 0]), Some(0));
        assert_eq!(parse_scroll_group(&[7]), None);
    }
}
