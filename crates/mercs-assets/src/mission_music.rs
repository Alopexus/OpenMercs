//! **Which CD track a mission plays**: the scene's `MUSI`, through the `MUS`
//! record it names.
//!
//! Recovered in both Titanium builds (the research notes are kept outside the repository):
//!
//! - The BWD chunk dispatcher's `MUSI` arm (16-bit `0x1007113E`) stores the
//!   chunk's `i16` identifier; an identifier of `-1` is resolved by the name
//!   beside it in group `MUS` (`0x10061C9E(0xF, name)`). Nothing else is done
//!   at load.
//! - The music start (`0x1000F9A7`, 8-bit `0x1000AB00`), once per mission when
//!   it goes live, reads that `MUS` record with `sscanf("%d %d")` and plays the
//!   **first integer as the CD track**. An identifier left at zero (no `MUSI`:
//!   the four training scenes) skips the read, so the mission is silent.
//! - The track is range-checked against the disc's table of contents
//!   (`0x1000FA51`, `0x10052F6E`): `TRACK0` fails it and plays nothing.
//! - The second integer is written to the XMIDI sequence slot and overwritten
//!   with `-1` on every path (`0x1000FAA4`), so it is dead; it is parsed and
//!   reported, never used.
//!
//! What a track number becomes — a remade file, a user's rip — is the
//! client's; this module stops at the number, which is archive content.

use mercs_formats::{bwd, prj_directory};

/// What a scene's music resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// The scene names a `MUS` record whose first integer is this CD track.
    Track {
        track: u8,
        /// The `MUS` symbol, `TRACK9`.
        name: String,
        /// The record's second integer: parsed, and dead in the original.
        second: i32,
    },
    /// The scene carries no `MUSI` (training), or one whose identifier is
    /// zero: the start skips the read and the mission is silent.
    NoMusic,
    /// The record names track 0 (or a negative one), which no disc's table of
    /// contents holds: silent, as the original's range check makes it.
    TrackZero { name: String },
    /// The `MUSI` or its `MUS` record could not be read. Silent, and said.
    Unreadable(String),
}

impl Selection {
    /// The CD track to play, if any.
    #[must_use]
    pub fn track(&self) -> Option<u8> {
        match self {
            Self::Track { track, .. } => Some(*track),
            _ => None,
        }
    }

    /// One phrase for a log line.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Track { track, name, .. } => format!("{name}, CD track {track}"),
            Self::NoMusic => "no MUSI, silent".to_string(),
            Self::TrackZero { name } => format!("{name}, no music"),
            Self::Unreadable(why) => format!("unreadable ({why}), silent"),
        }
    }
}

/// The `MUSI` chunk of one BWD resource: its identifier and its name,
/// bounded to the fourteen bytes the chunk holds (`bwd-audio-records.md`).
#[must_use]
pub fn musi(resource: &[u8]) -> Option<(i16, String)> {
    let file = bwd::parse(resource).ok()?;
    file.chunks.iter().find_map(|chunk| {
        if chunk.tag != "MUSI" {
            return None;
        }
        let start = usize::try_from(chunk.offset).ok()? + 8;
        let payload = resource.get(start..start + 16)?;
        let id = i16::from_le_bytes([payload[0], payload[1]]);
        let name = &payload[2..16];
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        Some((id, String::from_utf8_lossy(&name[..end]).into_owned()))
    })
}

/// Parse a `MUS` record, `"<track> <n>\r\n\r\n"`, as `sscanf("%d %d")`
/// reads it but bounded: the first field must be present; a missing second
/// reads as zero (`mus-and-xmid.md`, *Reimplementation*).
#[must_use]
pub fn parse_record(bytes: &[u8]) -> Option<(i32, i32)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut fields = text.split_ascii_whitespace();
    let first = fields.next()?.parse::<i32>().ok()?;
    let second = fields
        .next()
        .and_then(|f| f.parse::<i32>().ok())
        .unwrap_or(0);
    Some((first, second))
}

/// The `MUS` record a `MUSI` names: by identifier, or by name when the
/// identifier is `-1`. Returns the symbol's name and the record's bytes.
fn mus_record(archive: &[u8], id: i16, name: &str) -> Result<(String, Vec<u8>), String> {
    let group =
        prj_directory::parse_group(archive, "MUS").map_err(|e| format!("no MUS group: {e:?}"))?;
    let resource_id = if id == -1 {
        group
            .symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .map(|s| s.resource_id)
            .ok_or_else(|| format!("no MUS record named {name}"))?
    } else {
        u16::try_from(id).map_err(|_| format!("MUSI identifier {id}"))?
    };
    let entry = group
        .resources
        .iter()
        .find(|r| r.id == resource_id)
        .ok_or_else(|| format!("no MUS resource {resource_id}"))?;
    let content = prj_directory::resource_content(archive, entry)
        .map_err(|e| format!("MUS resource {resource_id}: {e:?}"))?;
    let symbol = group
        .symbols
        .iter()
        .find(|s| s.resource_id == resource_id)
        .map_or_else(|| name.to_string(), |s| s.name.clone());
    Ok((symbol, content.to_vec()))
}

/// **The scene's music**: its root resource's `MUSI`, through the archive's
/// `MUS` group. `scene` is the scene's own BWD resource (the root of its
/// closure); a random mission's generated scene carries its template's.
#[must_use]
pub fn selection(archive: &[u8], scene: &[u8]) -> Selection {
    let Some((id, name)) = musi(scene) else {
        return Selection::NoMusic;
    };
    if id == 0 {
        return Selection::NoMusic;
    }
    let (symbol, record) = match mus_record(archive, id, &name) {
        Ok(found) => found,
        Err(why) => return Selection::Unreadable(why),
    };
    let Some((track, second)) = parse_record(&record) else {
        return Selection::Unreadable(format!("{symbol} is not \"%d %d\""));
    };
    if track <= 0 {
        return Selection::TrackZero { name: symbol };
    }
    match u8::try_from(track) {
        Ok(track) => Selection::Track {
            track,
            name: symbol,
            second,
        },
        Err(_) => Selection::Unreadable(format!("{symbol} names track {track}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_reads_its_two_integers_and_needs_the_first() {
        assert_eq!(parse_record(b"9 0\r\n\r\n"), Some((9, 0)));
        assert_eq!(parse_record(b"22 0\r\n\r\n"), Some((22, 0)));
        assert_eq!(parse_record(b"0 0\r\n\r\n"), Some((0, 0)));
        assert_eq!(parse_record(b"12\r\n"), Some((12, 0)));
        assert_eq!(parse_record(b"\r\n"), None);
        assert_eq!(parse_record(b"x 1"), None);
    }

    /// A 24-byte `MUSI` inside a minimal BWD, read back with its name bounded.
    #[test]
    fn a_musi_chunk_gives_up_its_identifier_and_name() {
        let mut chunk = Vec::new();
        chunk.extend_from_slice(b"MUSI");
        chunk.extend_from_slice(&24u32.to_le_bytes());
        chunk.extend_from_slice(&26i16.to_le_bytes());
        let mut name = [0u8; 14];
        name[..6].copy_from_slice(b"track9");
        chunk.extend_from_slice(&name);
        let mut file = Vec::new();
        file.extend_from_slice(b"BWD\0");
        let declared = u32::try_from(bwd::HEADER_LEN + chunk.len()).expect("small");
        file.extend_from_slice(&declared.to_le_bytes());
        file.extend_from_slice(&24u32.to_le_bytes());
        file.extend_from_slice(&chunk);
        assert_eq!(musi(&file), Some((26, "track9".to_string())));
        assert_eq!(musi(b"not a bwd"), None);
    }
}
