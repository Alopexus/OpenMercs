//! The MercNet map archives, `Missions\*.MWM`: plain POSIX `ustar` tar files.
//!
//! **Not in `MW2.PRJ`.** Each of the thirteen maps the multiplayer shell offers
//! is one tar archive in the install tree's `Missions` directory, holding the
//! map's own `BWD` resources (its scene, world, areas, starts, navs, palette
//! group, image library) as loose `<name>.bwd` members and the shell's text
//! files (`<id>name.txt`, the briefings `<id>brf0.txt` to `brf2`, the limits
//! `<id>lim0.txt` to `lim2`). Everything else a map names — the planet's
//! surface library, the sky, the Mechs, every `POLY`, `CEL` and `PAL` — comes
//! from the archive. See `docs/behavior/netmech.md`.
//!
//! The members are flat (no directories), regular files (type `'0'`), with
//! lower-case names, owner `0/0` and a 512-byte block size, closed by zero
//! blocks. This reader takes exactly that and refuses anything it does not
//! understand rather than guessing: a bad checksum, a size that runs past the
//! end, a link or a directory member.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// A tar block, which is also the header's length.
pub const BLOCK_LEN: usize = 512;

/// One member: its name as stored (a bare file name in every shipped map) and
/// its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MwmMember {
    pub name: String,
    pub bytes: Vec<u8>,
}

impl MwmMember {
    /// The name without its extension, which is what a `BWD` reference names.
    #[must_use]
    pub fn stem(&self) -> &str {
        self.name
            .rsplit_once('.')
            .map_or(&self.name, |(stem, _)| stem)
    }

    /// The extension, without its dot, as stored.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        self.name.rsplit_once('.').map(|(_, extension)| extension)
    }
}

/// One map archive's members, in stored order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MwmArchive {
    pub members: Vec<MwmMember>,
}

impl MwmArchive {
    /// A member by file name, compared without case as the shell's
    /// `MISSIONS\*.mwm` world does.
    #[must_use]
    pub fn member(&self, name: &str) -> Option<&MwmMember> {
        self.members
            .iter()
            .find(|member| member.name.eq_ignore_ascii_case(name))
    }

    /// The `BWD` members, as `(stem, bytes)` in stored order.
    pub fn bwd_members(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.members
            .iter()
            .filter(|member| {
                member
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("bwd"))
            })
            .map(|member| (member.stem(), member.bytes.as_slice()))
    }

    /// A text member's contents, cut at the first NUL and trimmed of the line
    /// endings, or `None` when there is no such member.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<String> {
        let bytes = &self.member(name)?.bytes;
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        Some(
            String::from_utf8_lossy(&bytes[..end])
                .trim_end_matches(['\r', '\n'])
                .to_string(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MwmError {
    /// The header at `offset` does not sum to its stored checksum.
    Checksum { offset: usize },
    /// A numeric field at `offset` is not octal.
    Field { offset: usize },
    /// The member at `offset` claims more bytes than the archive holds.
    Truncated { offset: usize },
    /// The member at `offset` is not a regular file (a link, a directory...).
    MemberType { offset: usize, flag: u8 },
    /// The archive ends without the closing zero block.
    Unterminated,
}

impl Display for MwmError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            MwmError::Checksum { offset } => write!(f, "tar header at {offset:#x}: bad checksum"),
            MwmError::Field { offset } => {
                write!(f, "tar header at {offset:#x}: a field is not octal")
            }
            MwmError::Truncated { offset } => {
                write!(f, "tar member at {offset:#x} runs past the archive's end")
            }
            MwmError::MemberType { offset, flag } => {
                write!(
                    f,
                    "tar member at {offset:#x} has type {flag:#04x}, not a file"
                )
            }
            MwmError::Unterminated => write!(f, "the archive ends without a zero block"),
        }
    }
}

impl Error for MwmError {}

/// Read a map archive's members.
///
/// # Errors
///
/// See [`MwmError`]; any of them refuses the whole archive.
pub fn parse(bytes: &[u8]) -> Result<MwmArchive, MwmError> {
    let mut members = Vec::new();
    let mut offset = 0;
    loop {
        let Some(header) = bytes.get(offset..offset + BLOCK_LEN) else {
            return Err(MwmError::Unterminated);
        };
        if header.iter().all(|b| *b == 0) {
            return Ok(MwmArchive { members });
        }
        let stored = octal(&header[148..156]).ok_or(MwmError::Field { offset })?;
        // The checksum counts its own eight bytes as spaces.
        let sum: u64 = header
            .iter()
            .enumerate()
            .map(|(at, b)| {
                if (148..156).contains(&at) {
                    u64::from(b' ')
                } else {
                    u64::from(*b)
                }
            })
            .sum();
        if sum != stored {
            return Err(MwmError::Checksum { offset });
        }
        let flag = header[156];
        if flag != b'0' && flag != 0 {
            return Err(MwmError::MemberType { offset, flag });
        }
        let size = usize::try_from(octal(&header[124..136]).ok_or(MwmError::Field { offset })?)
            .map_err(|_| MwmError::Truncated { offset })?;
        let mut name = c_string(&header[0..100]);
        // A `ustar` prefix, which no shipped member uses, joins with a slash.
        if &header[257..262] == b"ustar" {
            let prefix = c_string(&header[345..500]);
            if !prefix.is_empty() {
                name = format!("{prefix}/{name}");
            }
        }
        let start = offset + BLOCK_LEN;
        let content = bytes
            .get(start..start + size)
            .ok_or(MwmError::Truncated { offset })?;
        members.push(MwmMember {
            name,
            bytes: content.to_vec(),
        });
        offset = start + size.div_ceil(BLOCK_LEN) * BLOCK_LEN;
    }
}

/// An octal field: leading spaces, digits, then a space or NUL terminator.
fn octal(field: &[u8]) -> Option<u64> {
    let mut value: u64 = 0;
    let mut seen = false;
    for b in field {
        match b {
            b'0'..=b'7' => {
                value = value.checked_mul(8)?.checked_add(u64::from(b - b'0'))?;
                seen = true;
            }
            b' ' if !seen => {}
            b' ' | 0 => break,
            _ => return None,
        }
    }
    seen.then_some(value)
}

fn c_string(field: &[u8]) -> String {
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-header `ustar` member, as the shipped maps write them.
    fn member(name: &str, content: &[u8]) -> Vec<u8> {
        let mut header = [0u8; BLOCK_LEN];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[100..108].copy_from_slice(b"000666 \0");
        header[108..116].copy_from_slice(b"000000 \0");
        header[116..124].copy_from_slice(b"000000 \0");
        let size = format!("{:011o} ", content.len());
        header[124..136].copy_from_slice(size.as_bytes());
        header[136..148].copy_from_slice(b"06210700122 ");
        header[156] = b'0';
        header[257..263].copy_from_slice(b"ustar\0");
        header[263..265].copy_from_slice(b"00");
        header[148..156].copy_from_slice(b"        ");
        let sum: u32 = header.iter().map(|b| u32::from(*b)).sum();
        header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        let mut out = header.to_vec();
        out.extend_from_slice(content);
        out.resize(BLOCK_LEN + content.len().div_ceil(BLOCK_LEN) * BLOCK_LEN, 0);
        out
    }

    fn archive(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, content) in members {
            out.extend(member(name, content));
        }
        out.extend([0u8; BLOCK_LEN * 2]);
        out
    }

    #[test]
    fn members_read_in_order_with_their_stems() {
        let bytes = archive(&[
            ("bas1name.txt", b"Commander's Honor\r\n\0"),
            ("bas1wld1.bwd", &[1u8; 600]),
        ]);
        let mwm = parse(&bytes).expect("a well-formed archive");
        assert_eq!(mwm.members.len(), 2);
        assert_eq!(
            mwm.text("BAS1NAME.TXT").as_deref(),
            Some("Commander's Honor")
        );
        let bwd: Vec<_> = mwm.bwd_members().collect();
        assert_eq!(bwd.len(), 1);
        assert_eq!(bwd[0].0, "bas1wld1");
        assert_eq!(bwd[0].1.len(), 600);
    }

    #[test]
    fn a_bad_checksum_refuses_the_archive() {
        let mut bytes = archive(&[("a.bwd", b"x")]);
        bytes[0] = b'b';
        assert_eq!(parse(&bytes), Err(MwmError::Checksum { offset: 0 }));
    }

    #[test]
    fn a_member_running_past_the_end_is_truncated() {
        let mut bytes = archive(&[("a.bwd", &[7u8; 700])]);
        bytes.truncate(BLOCK_LEN + 100);
        assert_eq!(parse(&bytes), Err(MwmError::Truncated { offset: 0 }));
    }

    #[test]
    fn an_archive_without_its_zero_block_is_unterminated() {
        let bytes = member("a.bwd", b"x");
        assert_eq!(parse(&bytes), Err(MwmError::Unterminated));
    }

    #[test]
    fn a_directory_member_is_refused() {
        let mut bytes = archive(&[("dir", b"")]);
        bytes[156] = b'5';
        // Re-sum the header so only the type is wrong.
        bytes[148..156].copy_from_slice(b"        ");
        let sum: u32 = bytes[..BLOCK_LEN].iter().map(|b| u32::from(*b)).sum();
        bytes[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        assert_eq!(
            parse(&bytes),
            Err(MwmError::MemberType {
                offset: 0,
                flag: b'5'
            })
        );
    }
}
