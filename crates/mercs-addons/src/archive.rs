//! Restricted, single-disk ZIP32. No extraction, no platform path conversion.
//! Read both indices to reject ambiguous archives. The writer uses STORE.
use super::*;
use std::io::Read;
pub(crate) type Files = BTreeMap<String, Vec<u8>>;
const COUNT: usize = 65;
const LIMIT: usize = 16 * 1024 * 1024;
const ZIP_LIMIT: usize = LIMIT + 65536;

pub(crate) fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    let m = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        check(m.file_attributes() & 0x400 == 0, "reparse point")?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        check(!m.is_file() || m.nlink() == 1, "hard link")?;
    }
    check(m.is_dir() || m.is_file(), "link or special file")?;
    Ok(Some(m))
}
pub(crate) fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    check(
        metadata(path)?.is_some_and(|m| m.is_file() && m.len() <= max as u64),
        "missing, oversized or irregular file",
    )?;
    let mut v = vec![];
    fs::File::open(path)
        .map_err(err)?
        .take(max as u64 + 1)
        .read_to_end(&mut v)
        .map_err(err)?;
    check(v.len() <= max, "file grew beyond budget")?;
    Ok(v)
}
pub(crate) fn safe_name(name: &str) -> Result<()> {
    let parts = name.split('/').collect::<Vec<_>>();
    check(
        !name.is_empty()
            && name.len() <= 128
            && parts.len() <= 6
            && parts.iter().all(|part| {
                let stem = part.split('.').next().unwrap_or("");
                !part.ends_with('.')
                    && !stem.is_empty()
                    && part.bytes().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c)
                    })
                    && !device(stem)
            }),
        &format!("unsafe or noncanonical path {name:?}"),
    )
}
pub(crate) fn device(s: &str) -> bool {
    matches!(s, "con" | "aux" | "nul" | "prn")
        || ((s.starts_with("com") || s.starts_with("lpt"))
            && s.len() == 4
            && s.as_bytes()[3].is_ascii_digit())
}
pub(crate) fn source(path: &Path) -> Result<Files> {
    fn walk(
        path: &Path,
        prefix: &str,
        files: &mut Files,
        budget: &mut usize,
        count: &mut usize,
    ) -> Result<()> {
        for entry in fs::read_dir(path).map_err(err)? {
            *count += 1;
            check(*count <= COUNT * 6, "entry limit")?;
            let entry = entry.map_err(err)?;
            let name = format!(
                "{prefix}{}",
                entry.file_name().to_str().ok_or("non-ASCII filename")?
            );
            safe_name(&name)?;
            let path = entry.path();
            if metadata(&path)?.ok_or("missing entry")?.is_dir() {
                walk(&path, &format!("{name}/"), files, budget, count)?;
            } else {
                let data = read(&path, *budget)?;
                *budget -= data.len();
                check(
                    files.len() < COUNT && files.insert(name, data).is_none(),
                    "duplicate or too many files",
                )?;
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    if metadata(path)?
        .ok_or_else(|| format!("{} missing", path.display()))?
        .is_dir()
    {
        let mut budget = LIMIT;
        walk(path, "", &mut files, &mut budget, &mut 0)?;
        Ok(files)
    } else {
        unzip(&read(path, ZIP_LIMIT)?)
    }
}

fn take<'a>(s: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (a, b) = s.split_at_checked(n).ok_or("truncated zip")?;
    *s = b;
    Ok(a)
}
fn word(s: &[u8], at: usize) -> usize {
    u16::from_le_bytes([s[at], s[at + 1]]) as usize
}
fn long(s: &[u8], at: usize) -> usize {
    word(s, at) | (word(s, at + 2) << 16)
}
pub(crate) fn unzip(bytes: &[u8]) -> Result<Files> {
    let (head, end) = bytes.split_at(bytes.len().checked_sub(22).ok_or("not ZIP32")?);
    let count = word(end, 10);
    check(
        long(end, 0) == 0x06054b50
            && long(end, 4) == 0
            && word(end, 8) == count
            && count <= COUNT
            && word(end, 20) == 0,
        "invalid ZIP32 end record",
    )?;
    let (mut data, mut central) = head.split_at_checked(long(end, 16)).ok_or("zip offset")?;
    check(central.len() == long(end, 12), "zip directory size")?;
    let mut index = BTreeMap::new();
    for _ in 0..count {
        let c = take(&mut central, 46)?;
        check(
            long(c, 0) == 0x02014b50
                && word(c, 8) & !0x800 == 0
                && matches!(word(c, 10), 0 | 8)
                && word(c, 30) == 0
                && word(c, 34) == 0,
            "unsupported zip flags, method, extra or disk",
        )?;
        let attrs = long(c, 38);
        check(
            matches!(attrs >> 28, 0 | 8) && attrs & 0x410 == 0,
            "zip link, directory or special file",
        )?;
        let name = take(&mut central, word(c, 28))?;
        take(&mut central, word(c, 32))?;
        safe_name(std::str::from_utf8(name).map_err(err)?)?;
        check(
            index.insert(long(c, 42), (c, name)).is_none(),
            "duplicate zip offset",
        )?;
    }
    check(central.is_empty(), "trailing central data")?;
    let mut budget = LIMIT;
    let mut files = Files::new();
    for (offset, (c, name)) in index {
        check(offset == long(end, 16) - data.len(), "zip overlap or gap")?;
        let local = take(&mut data, 30)?;
        check(
            long(local, 0) == 0x04034b50
                && local[4..28] == c[6..30]
                && word(local, 28) == 0
                && take(&mut data, name.len())? == name,
            "zip headers disagree",
        )?;
        let compressed = take(&mut data, long(c, 20))?;
        let len = long(c, 24);
        check(
            len <= budget && len <= compressed.len().saturating_mul(200),
            "zip expansion limit",
        )?;
        budget -= len;
        let out = if word(c, 10) == 8 {
            let mut inflater = flate2::Decompress::new(false);
            let mut out = vec![0; len + 1];
            let status = inflater
                .decompress(compressed, &mut out, flate2::FlushDecompress::Finish)
                .map_err(err)?;
            check(
                status == flate2::Status::StreamEnd
                    && inflater.total_in() == compressed.len() as u64
                    && inflater.total_out() == len as u64,
                "deflate stream size",
            )?;
            out.truncate(len);
            out
        } else {
            compressed.to_vec()
        };
        check(
            out.len() == len && crc32fast::hash(&out) as usize == long(c, 16),
            "zip length or checksum",
        )?;
        check(
            files
                .insert(String::from_utf8(name.to_vec()).map_err(err)?, out)
                .is_none(),
            "duplicate file",
        )?;
    }
    check(data.is_empty(), "unindexed data")?;
    Ok(files)
}
pub(crate) fn pack(files: &Files) -> Vec<u8> {
    let mut zip = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let offset = zip.len() as u32;
        zip.extend(0x04034b50u32.to_le_bytes());
        let start = zip.len();
        zip.extend([20, 0, 0, 0, 0, 0, 0, 0, 33, 0]);
        zip.extend(crc32fast::hash(data).to_le_bytes());
        zip.extend((data.len() as u32).to_le_bytes().repeat(2));
        zip.extend((name.len() as u16).to_le_bytes());
        zip.extend([0; 2]);
        central.extend([80, 75, 1, 2, 20, 0]);
        central.extend(&zip[start..]);
        central.extend([0; 10]);
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
        zip.extend(name.as_bytes());
        zip.extend(data);
    }
    let at = zip.len() as u32;
    let size = central.len() as u32;
    zip.extend(central);
    zip.extend([80, 75, 5, 6, 0, 0, 0, 0]);
    zip.extend((files.len() as u16).to_le_bytes().repeat(2));
    zip.extend(size.to_le_bytes());
    zip.extend(at.to_le_bytes());
    zip.extend([0; 2]);
    zip
}
