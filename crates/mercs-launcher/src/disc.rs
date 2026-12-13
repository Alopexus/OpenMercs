//! Read just the ISO 9660 game files. No mount, installer or legacy code.
//! MDF support is deliberately limited to contiguous Mode 1 data sectors.
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const BLOCK: usize = 2048;
const LIMIT: usize = 320 * 1024 * 1024;
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Unsupported or damaged ISO 9660 data track. Choose the installed game folder instead.",
    )
}
pub fn image(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("iso") || s.eq_ignore_ascii_case("mdf"))
}
struct Disc<R> {
    input: R,
    stride: u64,
    offset: u64,
    blocks: u64,
}
#[derive(Clone, Copy)]
struct Entry {
    lba: u32,
    len: usize,
    dir: bool,
}
fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}
fn record(row: &[u8]) -> io::Result<Entry> {
    if row.len() < 34 || row[1] != 0 || row[25] & 128 != 0 || row[26] != 0 || row[27] != 0 {
        return Err(invalid());
    }
    let lba = word(&row[2..]);
    let len = word(&row[10..]);
    if word(&row[6..]).swap_bytes() != lba || word(&row[14..]).swap_bytes() != len {
        return Err(invalid());
    }
    Ok(Entry {
        lba,
        len: len as usize,
        dir: row[25] & 2 != 0,
    })
}
impl<R: Read + Seek> Disc<R> {
    fn open(mut input: R) -> io::Result<(Self, Entry)> {
        let len = input.seek(SeekFrom::End(0))?;
        let mut pvd = [0; BLOCK];
        for (stride, offset) in [(2048, 0), (2352, 16), (2448, 16)] {
            if len < 17 * stride {
                continue;
            }
            input.seek(SeekFrom::Start(16 * stride + offset))?;
            input.read_exact(&mut pvd)?;
            if &pvd[..7] != b"\x01CD001\x01" || pvd[128..132] != [0, 8, 8, 0] {
                continue;
            }
            let blocks = u64::from(word(&pvd[80..]));
            if blocks < 17
                || blocks * stride > len
                || blocks != u64::from(word(&pvd[84..]).swap_bytes())
            {
                return Err(invalid());
            }
            let root = record(&pvd[156..190])?;
            return Ok((
                Self {
                    input,
                    stride,
                    offset,
                    blocks,
                },
                root,
            ));
        }
        Err(invalid())
    }
    fn read(&mut self, item: Entry) -> io::Result<Vec<u8>> {
        if item.len > LIMIT || u64::from(item.lba) + item.len.div_ceil(BLOCK) as u64 > self.blocks {
            return Err(invalid());
        }
        self.input
            .seek(SeekFrom::Start(self.stride * u64::from(item.lba)))?;
        let mut data = vec![0; item.len];
        if self.offset == 0 {
            self.input.read_exact(&mut data)?;
        } else {
            let mut sector = [0; 2448];
            for chunk in data.chunks_mut(BLOCK) {
                self.input.read_exact(&mut sector[..self.stride as usize])?;
                if sector[15] != 1
                    || sector[0] != 0
                    || sector[1..11] != [255; 10]
                    || sector[11] != 0
                {
                    return Err(invalid());
                }
                chunk.copy_from_slice(&sector[16..16 + chunk.len()]);
            }
        }
        Ok(data)
    }
    fn list(&mut self, entry: Entry) -> io::Result<BTreeMap<String, Entry>> {
        if !entry.dir || entry.len > 1024 * 1024 {
            return Err(invalid());
        }
        let data = self.read(entry)?;
        let mut result = BTreeMap::new();
        for block in data.chunks(BLOCK) {
            let mut rest = block;
            while !rest.is_empty() && rest[0] != 0 {
                let n = usize::from(rest[0]);
                let row = rest.get(..n).ok_or_else(invalid)?;
                let entry = record(row)?;
                let raw = row.get(33..33 + usize::from(row[32])).ok_or_else(invalid)?;
                rest = &rest[n..];
                if raw == [0] || raw == [1] {
                    continue;
                }
                let text = std::str::from_utf8(raw).map_err(|_| invalid())?;
                let name = text
                    .strip_suffix(";1")
                    .unwrap_or(text)
                    .trim_end_matches('.')
                    .to_ascii_uppercase();
                if result.insert(name, entry).is_some() {
                    return Err(invalid());
                }
            }
        }
        Ok(result)
    }
    fn selection(&mut self, root: Entry) -> io::Result<BTreeMap<String, Entry>> {
        let root = self.list(root)?;
        let sub = root
            .get("MERCS")
            .copied()
            .map(|d| self.list(d))
            .transpose()?
            .unwrap_or_default();
        let game = match (root.contains_key("MW2.PRJ"), sub.contains_key("MW2.PRJ")) {
            (true, false) => &root,
            (false, true) => &sub,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Expected one loose MW2.PRJ at the disc root or in MERCS.",
                ));
            }
        };
        let mut files = BTreeMap::new();
        for name in ["MW2.PRJ", "MW2SHELL.DLL", "DATABASE.MW2", "SKYGND.PAR"] {
            if let Some(&file) = game.get(name) {
                if file.dir {
                    return Err(invalid());
                }
                files.insert(name.to_owned(), file);
            }
        }
        for (dir, ext) in [("SMK", "SMK"), ("MISSIONS", "MWM")] {
            if let Some(&entry) = game.get(dir).or_else(|| root.get(dir)) {
                for (name, file) in self.list(entry)? {
                    if !file.dir && allowed(&name, ext) {
                        files.insert(format!("{dir}/{name}"), file);
                    }
                }
            }
        }
        if files.len() > 1024
            || files
                .values()
                .try_fold(0usize, |a, f| a.checked_add(f.len))
                .is_none_or(|size| size > LIMIT)
        {
            return Err(invalid());
        }
        Ok(files)
    }
}

fn allowed(name: &str, extension: &str) -> bool {
    let Some((stem, ext)) = name.split_once('.') else {
        return false;
    };
    ext == extension
        && (1..=8).contains(&stem.len())
        && stem
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && !matches!(stem, "CON" | "AUX" | "NUL" | "PRN")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

pub fn import(path: &Path) -> Result<PathBuf, String> {
    if !image(path) || !path.is_file() {
        return Err("Choose an ISO or MDF data image.".into());
    }
    let root = crate::machine::paths::env_path("LOCALAPPDATA")
        .or_else(crate::machine::paths::data_dir)
        .ok_or("No local app data folder.")?
        .join("Mercs")
        .join("Media");
    extract(path, &root).map_err(|e| format!("Disc import failed. {e}"))
}

fn extract(path: &Path, root: &Path) -> io::Result<PathBuf> {
    let (mut disc, volume) =
        Disc::open(io::BufReader::with_capacity(256 * 1024, File::open(path)?))?;
    let files = disc.selection(volume)?;
    // Read once, with a total size bound. Never extract an unrecognised
    // archive, arbitrary filenames, installers, patches or CD audio.
    let mut contents = Vec::new();
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    for (name, entry) in files {
        let bytes = disc.read(entry)?;
        if name == "MW2.PRJ" {
            let hash =
                mercs_net::identity::hex(&mercs_net::identity::sha256(&bytes)).to_ascii_uppercase();
            if !matches!(
                hash.as_str(),
                "75D905D0544E0031517A70003EA69D8798D46BB5F68106F25BA0CDAF51500A55"
                    | "6DF836E267FFA5E48B59226754330D4B6134302DDA4983444DE1A41BE9704007"
                    | "1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985"
            ) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unrecognised PRJ. Use an installed folder for untested editions.",
                ));
            }
        }
        if name == "MW2SHELL.DLL" {
            let hash = mercs_net::identity::hex(&mercs_net::identity::sha256(&bytes));
            if !matches!(
                hash.as_str(),
                "3216b2f1ffd752796cbdce831f1de87ee4c969600fa92695dac3aadcb25828d3"
                    | "ba937f0ca644854a3a8a28ef8b1033ef5d9e5c1c7c4874a82516fbb9f1354f3c"
                    | "f59de3cce3e7ec16cc9dc1d539cf19d2b8d1673f107a3b0d8f280c069d2d1bf0"
            ) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unrecognised shell catalogue. Use an installed folder instead.",
                ));
            }
        }
        digest.update(name.as_bytes());
        digest.update(&(bytes.len() as u64).to_le_bytes());
        digest.update(&bytes);
        contents.push((name, bytes));
    }
    let dest = root.join(mercs_net::identity::hex(digest.finish().as_ref()));
    if dest.exists() {
        for (name, data) in &contents {
            if fs::metadata(dest.join(name))?.len() != data.len() as u64
                || fs::read(dest.join(name))? != *data
            {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "The existing import has changed. It was left untouched.",
                ));
            }
        }
        return Ok(dest);
    }
    fs::create_dir_all(root)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = root.join(format!("pending-{}-{nonce}", std::process::id()));
    fs::create_dir(&temp)?;
    for (name, data) in &contents {
        let file = temp.join(name);
        fs::create_dir_all(file.parent().unwrap())?;
        File::create_new(&file)?.write_all(data)?;
    }
    fs::rename(&temp, &dest)?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record_at(b: &mut [u8], lba: u32, len: u32, dir: bool, name: &[u8]) {
        b[0] = (33 + name.len()) as u8;
        b[2..6].copy_from_slice(&lba.to_le_bytes());
        b[6..10].copy_from_slice(&lba.to_be_bytes());
        b[10..14].copy_from_slice(&len.to_le_bytes());
        b[14..18].copy_from_slice(&len.to_be_bytes());
        b[25] = if dir { 2 } else { 0 };
        b[32] = name.len() as u8;
        b[33..33 + name.len()].copy_from_slice(name);
    }
    #[test]
    fn cooked_and_raw_images_are_bounded() {
        for stride in [2048, 2352, 2448] {
            let mut b = vec![0u8; stride * 20];
            let offset = if stride == 2048 { 0 } else { 16 };
            if offset > 0 {
                for sec in b.chunks_mut(stride) {
                    sec[1..11].fill(255);
                    sec[15] = 1;
                }
            }
            let p = &mut b[16 * stride + offset..];
            p[..7].copy_from_slice(b"\x01CD001\x01");
            p[80] = 20;
            p[87] = 20;
            p[128..132].copy_from_slice(&[0, 8, 8, 0]);
            record_at(&mut p[156..], 17, 2048, true, &[0]);
            record_at(
                &mut b[17 * stride + offset..],
                18,
                2049,
                false,
                b"MW2.PRJ;1",
            );
            b[19 * stride + offset] = 42;
            let (mut disc, root) = Disc::open(io::Cursor::new(b)).unwrap();
            let mut file = disc.selection(root).unwrap()["MW2.PRJ"];
            assert_eq!(disc.read(file).unwrap()[2048], 42);
            file.len += 2048;
            assert!(disc.read(file).is_err());
        }
        for name in [
            "../X.SMK", "A/B.SMK", "CON.SMK", "NUL.SMK", "C:X.SMK", "A.EXE", "A.B.SMK",
        ] {
            assert!(!allowed(name, "SMK"));
        }
    }
}
