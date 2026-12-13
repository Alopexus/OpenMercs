//! **A stored zip, written here** (ADR 0195): the problem report is one
//! file a tester attaches to a message, and a zip is the archive every
//! system opens without a program. Its entries are stored, not deflated,
//! and the CRC-32 the format asks for is computed here, so the client
//! takes no crate for either. The report is a few logs and settings files,
//! a few megabytes at the most.

/// The CRC-32 a zip holds (IEEE 802.3, reflected, polynomial `0xEDB88320`),
/// a table for each byte.
const TABLE: [u32; 256] = table();

const fn table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

/// The CRC-32 of `bytes`, as a zip records it.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &byte in bytes {
        c = TABLE[((c ^ u32::from(byte)) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// A time as a zip holds it: MS-DOS's date and time, to two seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DosTime {
    pub date: u16,
    pub time: u16,
}

impl DosTime {
    /// From a calendar time; a year before 1980 is 1980's first day.
    #[must_use]
    pub fn new(year: i64, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> DosTime {
        if year < 1980 {
            return DosTime {
                date: (1 << 5) | 1,
                time: 0,
            };
        }
        let year = (year - 1980).min(127) as u16;
        DosTime {
            date: (year << 9) | ((month as u16) << 5) | day as u16,
            time: ((hour as u16) << 11) | ((minute as u16) << 5) | (second as u16 / 2),
        }
    }
}

/// One file in the zip.
pub struct Entry {
    /// Its name in the zip, with `/` between folders.
    pub name: String,
    pub bytes: Vec<u8>,
    pub modified: DosTime,
}

/// The general-purpose flag that says a name is UTF-8.
const UTF8_NAMES: u16 = 1 << 11;
/// Version 2.0, the version that reads a stored entry with folders.
const VERSION: u16 = 20;

fn u16le(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn u32le(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// **The zip of `entries`**, each stored, in the order given. `None` past
/// what a zip without its 64-bit extension holds (65,535 entries, 4 GiB),
/// which a report never nears.
#[must_use]
pub fn write(entries: &[Entry]) -> Option<Vec<u8>> {
    if entries.len() > usize::from(u16::MAX) {
        return None;
    }
    let mut out = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let offset = u32::try_from(out.len()).ok()?;
        let size = u32::try_from(entry.bytes.len()).ok()?;
        let name = entry.name.as_bytes();
        let name_len = u16::try_from(name.len()).ok()?;
        let crc = crc32(&entry.bytes);
        // The local header, then the bytes.
        u32le(&mut out, 0x0403_4B50);
        u16le(&mut out, VERSION);
        u16le(&mut out, UTF8_NAMES);
        u16le(&mut out, 0); // stored
        u16le(&mut out, entry.modified.time);
        u16le(&mut out, entry.modified.date);
        u32le(&mut out, crc);
        u32le(&mut out, size);
        u32le(&mut out, size);
        u16le(&mut out, name_len);
        u16le(&mut out, 0);
        out.extend_from_slice(name);
        out.extend_from_slice(&entry.bytes);
        // Its line in the central directory.
        u32le(&mut central, 0x0201_4B50);
        u16le(&mut central, VERSION);
        u16le(&mut central, VERSION);
        u16le(&mut central, UTF8_NAMES);
        u16le(&mut central, 0);
        u16le(&mut central, entry.modified.time);
        u16le(&mut central, entry.modified.date);
        u32le(&mut central, crc);
        u32le(&mut central, size);
        u32le(&mut central, size);
        u16le(&mut central, name_len);
        u16le(&mut central, 0); // extra
        u16le(&mut central, 0); // comment
        u16le(&mut central, 0); // disk
        u16le(&mut central, 0); // internal attributes
        u32le(&mut central, 0); // external attributes
        u32le(&mut central, offset);
        central.extend_from_slice(name);
    }
    let directory_at = u32::try_from(out.len()).ok()?;
    let directory_size = u32::try_from(central.len()).ok()?;
    out.extend_from_slice(&central);
    let count = entries.len() as u16;
    u32le(&mut out, 0x0605_4B50);
    u16le(&mut out, 0);
    u16le(&mut out, 0);
    u16le(&mut out, count);
    u16le(&mut out, count);
    u32le(&mut out, directory_size);
    u32le(&mut out, directory_at);
    u16le(&mut out, 0);
    u32::try_from(out.len()).ok()?;
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The CRC-32 a bit at a time, nothing shared with the table: the
    /// reader's own check.
    fn crc32_by_bits(bytes: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &byte in bytes {
            c ^= u32::from(byte);
            for _ in 0..8 {
                let low = c & 1;
                c >>= 1;
                if low == 1 {
                    c ^= 0xEDB8_8320;
                }
            }
        }
        c ^ 0xFFFF_FFFF
    }

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([bytes[at], bytes[at + 1]])
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
    }

    /// **A small reader of a stored zip**, from its end as an unzipper
    /// reads one: the end record, the central directory, then each local
    /// header and its bytes, every CRC checked by [`crc32_by_bits`] and
    /// every size and name checked against the directory's. The names and
    /// bytes, in the directory's order.
    pub(crate) fn read(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
        let end = zip.len() - 22;
        assert_eq!(u32_at(zip, end), 0x0605_4B50, "the end record");
        let count = usize::from(u16_at(zip, end + 10));
        assert_eq!(u16_at(zip, end + 8), u16_at(zip, end + 10));
        let size = u32_at(zip, end + 12) as usize;
        let mut at = u32_at(zip, end + 16) as usize;
        assert_eq!(
            at + size,
            end,
            "the directory ends where the end record starts"
        );
        let mut files = Vec::new();
        for _ in 0..count {
            assert_eq!(u32_at(zip, at), 0x0201_4B50, "a directory line");
            assert_eq!(u16_at(zip, at + 8) & UTF8_NAMES, UTF8_NAMES);
            assert_eq!(u16_at(zip, at + 10), 0, "stored");
            let crc = u32_at(zip, at + 16);
            let packed = u32_at(zip, at + 20) as usize;
            let unpacked = u32_at(zip, at + 24) as usize;
            assert_eq!(packed, unpacked);
            let name_len = usize::from(u16_at(zip, at + 28));
            let skip = usize::from(u16_at(zip, at + 30)) + usize::from(u16_at(zip, at + 32));
            let local = u32_at(zip, at + 42) as usize;
            let name = String::from_utf8(zip[at + 46..at + 46 + name_len].to_vec()).unwrap();
            at += 46 + name_len + skip;
            assert_eq!(u32_at(zip, local), 0x0403_4B50, "a local header");
            assert_eq!(u32_at(zip, local + 14), crc);
            assert_eq!(u32_at(zip, local + 18) as usize, packed);
            let local_name = usize::from(u16_at(zip, local + 26));
            let local_extra = usize::from(u16_at(zip, local + 28));
            assert_eq!(&zip[local + 30..local + 30 + local_name], name.as_bytes());
            let data = local + 30 + local_name + local_extra;
            let bytes = zip[data..data + packed].to_vec();
            assert_eq!(crc32_by_bits(&bytes), crc, "{name}'s CRC");
            files.push((name, bytes));
        }
        files
    }

    #[test]
    fn the_crc_is_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        let long: Vec<u8> = (0..100_000u32).map(|n| (n * 7 + n / 251) as u8).collect();
        assert_eq!(crc32(&long), crc32_by_bits(&long));
    }

    #[test]
    fn a_zip_reads_back_whole() {
        let when = DosTime::new(2026, 11, 12, 1, 23, 45);
        assert_eq!(when.date, (46 << 9) | (11 << 5) | 12);
        assert_eq!(when.time, (1 << 11) | (23 << 5) | 22);
        let entries = vec![
            Entry {
                name: "system.txt".into(),
                bytes: b"OpenMercs\n".to_vec(),
                modified: when,
            },
            Entry {
                name: "log-2026-11-12_01-23-45.log".into(),
                bytes: "a line \u{2014} with a dash\n".repeat(5000).into_bytes(),
                modified: when,
            },
            Entry {
                name: "empty.json".into(),
                bytes: Vec::new(),
                modified: DosTime::new(1970, 1, 1, 0, 0, 0),
            },
        ];
        let zip = write(&entries).unwrap();
        let read = read(&zip);
        assert_eq!(read.len(), 3);
        for (entry, (name, bytes)) in entries.iter().zip(&read) {
            assert_eq!(&entry.name, name);
            assert_eq!(&entry.bytes, bytes);
        }
        assert!(write(&[]).is_some_and(|empty| read_count(&empty) == 0));
    }

    fn read_count(zip: &[u8]) -> usize {
        read(zip).len()
    }
}
