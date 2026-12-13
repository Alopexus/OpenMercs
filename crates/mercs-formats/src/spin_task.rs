//! **The spin tasks a mission's resources carry**: `TSK\0` of type 0, a node
//! turned about its own axes at a steady rate, the way `iva1scn1`'s wind
//! turbines turn their blades.
//!
//! Read from both Titanium simulation builds (W8, 2026-10-15): the 16-bit
//! `mercsw.dll` (SHA-256 `0E3D7CCC...2376`) and the unpacked 8-bit
//! `MERCSW.DLL`. The handler is the task table `0x100A1130`'s entry 0,
//! `0x1000E170` (8-bit table `0x100831A0`, entry `0x100099E0`). See
//! `docs/behavior/spin-tasks.md`.
//!
//! What this module decides is only what the chunk says, parsed as the
//! handler parses it. The turn itself is `mercs_sim::spin_motion`; the
//! client's `turbines` draws it.

/// The task type of a spin: the dispatch table `0x100A1130`'s index 0.
pub const SPIN_TASK_TYPE: i16 = 0;

/// Mission ticks in a second, the factor the handler multiplies the fourth
/// number by (`fmul [0x10087114]`, 181.0; 8-bit `fmul [0x10067048]`).
pub const TICKS_PER_SECOND: f32 = 181.0;

/// Below this many ticks the handler takes a second instead
/// (`fcomp [0x10087118]`, `1e-7`, after `fabs`; the 8-bit build takes a
/// second where the truncated tick count is zero, `0x10009B84`).
const LEAST_TICKS: f32 = 1e-7;

/// A type 0 task's text, parsed as `0x1000E170`'s create arm parses it:
/// `atoi` of the text before `;` is the node, and the rest goes through
/// `sscanf("%f,%f,%f,%f")` (`0x1008B83C`; 8-bit `0x1006AA98`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpinTask {
    /// The node it turns: an **authored** instance key in the resource the
    /// task is read from, rebased by the namespace in force (`0x1007076A`)
    /// before the object is found (`0x1005E7FB`).
    pub node_key: i32,
    /// Degrees about the node's own `x`, `y` and `z` a period, the first
    /// three numbers (task `+0x08`, `+0x0C`, `+0x10`). The unit is the
    /// rotation builder's, degrees (`0x10031EC9`; `docs/behavior/animation.md`,
    /// *The rotation unit is degrees*).
    pub degrees: [f32; 3],
    /// The fourth number, seconds a period, or `None` where the scan stopped
    /// before it. **One shipped task stops there**: `iva1are1`'s
    /// `"26;0,0,1201.0"`, which reads `1201.0` as its third number and has
    /// no fourth, so the handler multiplies a local the scan never wrote
    /// (`[ebp-0x1c]`; 8-bit `[ebp-0x0c]`). See [`SpinTask::ticks_per_period`].
    pub period_seconds: Option<f32>,
}

impl SpinTask {
    /// **The ticks a period lasts**, as the handler stores them (task
    /// `+0x14`): the fourth number times 181, or 181 where that is under
    /// `1e-7` across.
    ///
    /// A period the scan left unwritten is taken as **one second**, the
    /// probable reading: the local it multiplies holds either the previous
    /// spin task's period (the loader calls the handler for each chunk in
    /// turn from the same frame, and every other shipped task authors
    /// `1.0`) or a stray word, and a stray pointer or small integer read as a
    /// float is far below `1e-7`, so the handler's own fallback gives a
    /// second as well. Only a stray word that is itself a float of normal
    /// size would differ; that is not read.
    #[must_use]
    pub fn ticks_per_period(&self) -> f32 {
        let ticks = self.period_seconds.unwrap_or(1.0) * TICKS_PER_SECOND;
        if ticks.abs() < LEAST_TICKS || !ticks.is_finite() {
            TICKS_PER_SECOND
        } else {
            ticks
        }
    }
}

/// Parse a type 0 task's text. `None` without the `;` or before the third
/// number: a task the handler would build from its fresh allocation's
/// zeroes, which turns nothing; no shipped task is short of three.
#[must_use]
pub fn parse_spin_task(text: &str) -> Option<SpinTask> {
    let (node, rest) = text.split_once(';')?;
    let mut fields = [0.0f32; 4];
    let mut scanned = 0;
    let mut rest = rest;
    for (index, field) in fields.iter_mut().enumerate() {
        if index > 0 {
            match rest.strip_prefix(',') {
                Some(after) => rest = after,
                None => break,
            }
        }
        let Some((value, after)) = scan_float(rest) else {
            break;
        };
        *field = value;
        rest = after;
        scanned += 1;
    }
    if scanned < 3 {
        return None;
    }
    Some(SpinTask {
        node_key: atoi(node),
        degrees: [fields[0], fields[1], fields[2]],
        period_seconds: (scanned == 4).then_some(fields[3]),
    })
}

/// `%f`: leading whitespace, an optional sign, digits with at most one
/// point, and an optional exponent; the value and what follows it.
fn scan_float(text: &str) -> Option<(f32, &str)> {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    let mut end = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    let whole = bytes[end..]
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .count();
    end += whole;
    let mut fraction = 0;
    if bytes.get(end) == Some(&b'.') {
        fraction = bytes[end + 1..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        end += 1 + fraction;
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let mut at = end + 1;
        at += usize::from(matches!(bytes.get(at), Some(b'-' | b'+')));
        let digits = bytes[at.min(bytes.len())..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits > 0 {
            end = at + digits;
        }
    }
    Some((trimmed[..end].parse().ok()?, &trimmed[end..]))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `iva1are1`'s six blades, verbatim: five authored in full, and the
    /// sixth with its last comma missing.
    #[test]
    fn the_turbines_blades_read_as_authored() {
        assert_eq!(
            parse_spin_task("8;0,0,90,1.0"),
            Some(SpinTask {
                node_key: 8,
                degrees: [0.0, 0.0, 90.0],
                period_seconds: Some(1.0),
            })
        );
        let blade = parse_spin_task("17;0,0,120,1.0").expect("a task");
        assert_eq!(blade.degrees[2], 120.0);
        assert_eq!(blade.ticks_per_period(), 181.0);
        let typo = parse_spin_task("26;0,0,1201.0").expect("a task");
        assert_eq!(typo.node_key, 26);
        assert_eq!(typo.degrees, [0.0, 0.0, 1201.0]);
        assert_eq!(typo.period_seconds, None);
        assert_eq!(typo.ticks_per_period(), 181.0, "a second, probable");
    }

    /// The handler's fallback: a period under `1e-7` ticks is a second; any
    /// other is its own, negative included.
    #[test]
    fn a_vanishing_period_is_a_second() {
        let task = |period: f32| SpinTask {
            node_key: 1,
            degrees: [0.0; 3],
            period_seconds: Some(period),
        };
        assert_eq!(task(0.0).ticks_per_period(), 181.0);
        assert_eq!(task(1e-12).ticks_per_period(), 181.0);
        assert_eq!(task(2.0).ticks_per_period(), 362.0);
        assert_eq!(task(-0.5).ticks_per_period(), -90.5);
    }

    #[test]
    fn text_short_of_three_numbers_is_no_task() {
        assert_eq!(parse_spin_task("8"), None);
        assert_eq!(parse_spin_task("8;0,0"), None);
        assert_eq!(parse_spin_task("8;0,x,90,1.0"), None);
        // `%f` skips the whitespace before a number; the format's commas
        // match only a comma.
        assert_eq!(
            parse_spin_task(" 8; 1.5e1,-2,3., .5").map(|t| (
                t.node_key,
                t.degrees,
                t.period_seconds
            )),
            Some((8, [15.0, -2.0, 3.0], Some(0.5)))
        );
        assert_eq!(parse_spin_task("8;1 ,2,3"), None);
    }
}
