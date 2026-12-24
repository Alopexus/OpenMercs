//! Release files the player has downloaded, wherever he put them. They are
//! known by what is in them: a list by its signature, a pack by the digest a
//! signed list gives it. Names only say where to look, and nothing of his is
//! ever changed, moved or deleted.
use super::{
    Feed, Manifest, Part, Pending, Progress, Result, described, fetch, hash, heed, manifest_id,
    released, remove_if_present, target,
};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    cmp::Ordering,
    collections::HashMap,
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(super) struct Own {
    pub(super) root: PathBuf,
    /// The release a repair needs, when there are lists of several.
    pub(super) want: Option<String>,
    files: Vec<(PathBuf, u64)>,
    sums: RefCell<HashMap<PathBuf, Option<String>>>,
}
/// A signed list among his files, with the files that carry it.
struct Listed {
    manifest: Manifest,
    json: PathBuf,
    sig: PathBuf,
}
impl Own {
    /// The files of this system's package in a folder and in the folders
    /// directly in it. A browser writes "windows-x64-0003 (1).pack" for a
    /// second download of one name.
    pub(super) fn scan(folder: &Path) -> Result<Self> {
        let root = folder.canonicalize()?;
        let mut files = Vec::new();
        let mut inside = Vec::new();
        for entry in fs::read_dir(&root)?.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                inside.push(entry.path());
            } else {
                note(&mut files, &entry)?;
            }
        }
        for entry in inside.iter().filter_map(|d| fs::read_dir(d).ok()).flatten() {
            note(&mut files, &entry?)?;
        }
        files.sort();
        Ok(Self {
            root,
            want: None,
            files,
            sums: RefCell::default(),
        })
    }
    fn of(&self, kind: &str) -> impl Iterator<Item = &(PathBuf, u64)> {
        self.files
            .iter()
            .filter(move |(f, _)| f.extension().is_some_and(|e| e.eq_ignore_ascii_case(kind)))
    }
    /// Every list here that OpenMercs signed for this system and channel.
    /// The second answer: one of them asks for a newer setup.
    fn lists(&self) -> (Vec<Listed>, bool) {
        let mut found: Vec<Listed> = Vec::new();
        let mut newer = false;
        let sigs: Vec<_> = self
            .of("sig")
            .filter(|(_, n)| *n == 64)
            .filter_map(|(f, _)| Some((f, fs::read(f).ok()?)))
            .collect();
        for (json, _) in self.of("json").filter(|(_, n)| *n <= 16 << 20) {
            let Ok(data) = fs::read(json) else { continue };
            for (sig, bytes) in &sigs {
                match described(&data, bytes) {
                    Ok(manifest) => {
                        let id = hash(&data);
                        if self.want.as_ref().is_none_or(|w| *w == id)
                            && !found.iter().any(|l| l.manifest.content == manifest.content)
                        {
                            found.push(Listed {
                                manifest,
                                json: json.clone(),
                                sig: (*sig).clone(),
                            });
                        }
                    }
                    Err(e) => newer |= e.to_string() == "newer setup required",
                }
            }
        }
        (found, newer)
    }
    /// The list to go by: that of the release most of whose packs are here.
    fn best(&self, progress: &mut Progress) -> Result<(Option<Listed>, bool)> {
        let (mut lists, newer) = self.lists();
        if lists.len() > 1 {
            let mut ranked = Vec::new();
            for l in lists {
                let missing = self.missing(&l.manifest, progress)?.len();
                let version = Version::parse(&l.manifest.version)?;
                ranked.push((missing, std::cmp::Reverse(version), l));
            }
            ranked.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
            lists = ranked.into_iter().map(|(_, _, l)| l).collect();
        }
        Ok((lists.into_iter().next(), newer))
    }
    /// Put the signed list where a feed's would be.
    pub(super) fn list(&self, dir: &Path) -> Result<()> {
        let (Some(l), _) = self.best(&mut Progress::quiet())? else {
            return Err(NO_LIST.into());
        };
        fs::copy(l.json, dir.join("release.json"))?;
        fs::copy(l.sig, dir.join("release.sig"))?;
        Ok(())
    }
    /// The digest of one of his files, read once. None when it cannot be.
    fn sum(&self, file: &Path, progress: &mut Progress) -> Result<Option<String>> {
        if let Some(sum) = self.sums.borrow().get(file) {
            return Ok(sum.clone());
        }
        let before = progress.done;
        let mut whole = Sha256::new();
        let read = pour(file, &mut std::io::sink(), &mut whole, &mut |n| {
            progress.reach(before + n);
            heed()
        })?;
        let sum = read.map(|_| format!("{:x}", whole.finalize()));
        self.sums.borrow_mut().insert(file.to_owned(), sum.clone());
        Ok(sum)
    }
    fn holds(&self, p: &Part, progress: &mut Progress) -> Result<bool> {
        for (file, size) in self.of("pack") {
            if *size == p.size && self.sum(file, progress)?.as_ref() == Some(&p.sha256) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn missing<'a>(&self, m: &'a Manifest, progress: &mut Progress) -> Result<Vec<&'a Part>> {
        let mut missing = Vec::new();
        for p in &m.parts {
            if !self.holds(p, progress)? {
                missing.push(p);
            }
        }
        Ok(missing)
    }
    /// Copy the pack a signed list describes, checked as it is written. False
    /// when none of his files is that pack, or it can no longer be read.
    pub(super) fn copy(
        &self,
        p: &Part,
        to: &Path,
        arrived: &mut dyn FnMut(u64) -> Result<()>,
    ) -> Result<bool> {
        // The one with the right name first: then nothing is read twice.
        let named = self.root.join(&p.name);
        let mut tried = Vec::new();
        for sure in [true, false] {
            for (file, size) in &self.files {
                if *size != p.size || sure != (*file == named) || tried.contains(&file) {
                    continue;
                }
                tried.push(file);
                if !sure && self.sum(file, &mut Progress::quiet())?.as_ref() != Some(&p.sha256) {
                    continue;
                }
                let mut whole = Sha256::new();
                let done = File::create(to).map_err(Into::into).and_then(|mut out| {
                    let read = pour(file, &mut out, &mut whole, arrived)?;
                    out.sync_all()?;
                    Ok(read)
                });
                match done {
                    Ok(Some(n)) if n == p.size && format!("{:x}", whole.finalize()) == p.sha256 => {
                        return Ok(true);
                    }
                    Ok(_) => remove_if_present(to)?,
                    Err(e) => {
                        let _ = remove_if_present(to);
                        return Err(e);
                    }
                }
            }
        }
        Ok(false)
    }
}
pub(super) const NO_LIST: &str = "no signed list in this folder";
fn note(files: &mut Vec<(PathBuf, u64)>, entry: &fs::DirEntry) -> Result<()> {
    let name = entry.file_name().to_string_lossy().to_lowercase();
    if name.starts_with(target()?)
        && [".pack", ".json", ".sig"].iter().any(|e| name.ends_with(e))
        && let Ok(about) = entry.metadata()
        && about.is_file()
    {
        files.push((entry.path(), about.len()));
    }
    Ok(())
}
/// Read a file of his into `to`. None when reading fails: it is as good as
/// not there. A failure to write is an error.
fn pour(
    from: &Path,
    to: &mut dyn Write,
    whole: &mut Sha256,
    arrived: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<Option<u64>> {
    let Ok(mut from) = File::open(from) else {
        return Ok(None);
    };
    let mut buf = vec![0; 1 << 20];
    let mut done = 0;
    loop {
        let Ok(n) = from.read(&mut buf) else {
            return Ok(None);
        };
        if n == 0 {
            return Ok(Some(done));
        }
        whole.update(&buf[..n]);
        to.write_all(&buf[..n])?;
        done += n as u64;
        arrived(done)?;
    }
}

/// Look through a folder and say what is in it, for a setup:
///
///     FILES complete|part|none VERSION SIZE AGE   (- when not known; AGE is
///                                        same, older or newer than the setup)
///     LATEST VERSION SIZE ID HAVE             (HAVE: bytes of it that are here)
///     SAY words for the player                (any number of lines)
///
/// GitHub is asked when something is missing, or with `ask`.
pub(super) fn survey(folder: &Path, ask: bool, progress: &mut Progress) -> Result<u8> {
    let own = Own::scan(folder)?;
    let packs: Vec<_> = own.of("pack").collect();
    let all = packs.iter().map(|(_, n)| n).sum();
    if all > 0 {
        progress.begin("look", env!("CARGO_PKG_VERSION"), all);
    }
    let (list, newer) = own.best(progress)?;
    let missing = match &list {
        Some(l) => own.missing(&l.manifest, progress)?,
        None => vec![],
    };
    let state = match &list {
        Some(_) if missing.is_empty() => "complete",
        None if packs.is_empty() && !newer => "none",
        _ => "part",
    };
    let size = |m: &Manifest| m.parts.iter().map(|p| p.size).sum::<u64>();
    let mut say = Vec::new();
    // What GitHub has, only once it matters.
    let work = Pending::create(&env::temp_dir())?;
    let latest = (ask || state != "complete").then(|| {
        let m = fetch::newest(&Feed::discover(&work.0)?, &work.0)?;
        Ok((manifest_id(&work.0)?[..16].to_owned(), m))
    });
    let latest: Option<Result<(String, Manifest)>> = latest;
    let mut have = 0;
    let mut age = "-";
    let mut absent = vec![];
    if let Some(Ok((_, m))) = &latest {
        absent = own.missing(m, progress)?;
        have = size(m) - absent.iter().map(|p| p.size).sum::<u64>();
    }
    let mut lost = &missing;
    match (&list, state) {
        (Some(l), "complete") => {
            let m = &l.manifest;
            released(m)?;
            say.push(format!(
                "These are all the files of OpenMercs {}, and every one is whole. The setup installs from them and uses no network.",
                m.version
            ));
            let setup = env!("CARGO_PKG_VERSION");
            match Version::parse(&m.version)?.cmp(&Version::parse(setup)?) {
                Ordering::Less => {
                    age = "older";
                    say.push(format!(
                    "\nThey are older than this setup, which belongs to {setup}. You can install them and let the launcher update, or download the latest release."
                ));
}
                Ordering::Greater => {
                    age = "newer";
                    say.push(format!(
                    "\nThey are newer than this setup, which belongs to {setup}. They can be installed with it."
                ));
}
                Ordering::Equal => age = "same",
            }
        }
        (Some(l), _) => {
            let n = l.manifest.parts.len();
            say.push(format!(
                "These are files of OpenMercs {}. {} of its {n} packs are here and whole.",
                l.manifest.version,
                n - missing.len()
            ));
        }
        (None, "none") => say.push(format!(
            "There are no files of OpenMercs for this system in this folder, or in the folders directly in it. Their names begin with {}.",
            target()?
        )),
        _ if newer => say.push(
            "These files belong to a release that needs a newer setup than this one.".into(),
        ),
        _ => {
            say.push(format!(
                "{0}.json, the list of the release, or its signature {0}.sig is missing here, or is not OpenMercs' own. The packs alone do not say which release they are.",
                target()?
            ));
            if have > 0 {
                lost = &absent;
            }
        }
    }
    if state != "complete" && !packs.is_empty() {
        // A file with the name of a missing pack is there, and is not it.
        let (spoiled, gone): (Vec<&Part>, Vec<&Part>) = lost.iter().partition(|p| {
            let stem = p.name.trim_end_matches(".pack");
            packs.iter().any(|(f, _)| {
                f.file_name()
                    .is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with(stem))
            })
        });
        for (title, parts) in [
            ("MISSING", gone),
            ("NOT WHOLE, OR OF ANOTHER RELEASE", spoiled),
        ] {
            if !parts.is_empty() {
                say.push(format!("\n{title}"));
                say.extend(parts.iter().map(|p| p.name.clone()));
            }
        }
    }
    println!(
        "FILES {state} {} {age}",
        list.as_ref().map_or("- -".into(), |l| format!(
            "{} {}",
            l.manifest.version,
            size(&l.manifest)
        ))
    );
    match &latest {
        Some(Ok((id, m))) => {
            println!("LATEST {} {} {id} {have}", m.version, size(m));
            if state != "complete" {
                say.push(match have {
                    0 => format!(
                        "\nThe latest release is OpenMercs {}. {}The setup can download it: {}.",
                        m.version,
                        if packs.is_empty() { "" } else { "None of these packs belongs to it. " },
                        fetch::amount(size(m))
                    ),
                    _ => format!(
                        "\nThe latest release is OpenMercs {}. The setup copies the packs of it that are whole, {}, and downloads only the rest, {}. Your own files stay as they are.",
                        m.version,
                        fetch::amount(have),
                        fetch::amount(size(m) - have)
                    ),
                });
            }
        }
        Some(Err(e)) => {
            say.push(format!(
                "\nThe setup could not ask for the rest. {}",
                fetch::plain(e.as_ref())
            ));
            if state != "complete" {
                say.push(format!(
                    "\nTo go on without a download, get the files that are missing from the releases page, put them in this folder and check again:\n{}",
                    fetch::PAGE
                ));
            }
        }
        None => {}
    }
    for line in say.iter().flat_map(|s| s.split('\n')) {
        println!("SAY {line}");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tests::package, unique};

    #[test]
    fn his_packs_are_known_by_their_contents_and_left_alone() {
        let root = env::temp_dir().join(unique().unwrap());
        let inside = root.join("Downloads");
        fs::create_dir_all(&inside).unwrap();
        let (m, stream) = package(
            "1.0.2",
            &[("one.bin", &[7; 900]), ("two.bin", &[9; 300])],
            500,
        );
        let parts: Vec<_> = stream.chunks(500).collect();
        let named = |n: &str| format!("{}-{n}", target().unwrap());
        // One under a double's name, one a level down, one changed.
        let doubled = root.join(named("0007 (1).pack"));
        fs::write(&doubled, parts[0]).unwrap();
        fs::write(inside.join(named("0001.pack")), parts[1]).unwrap();
        let mut bad = parts[2].to_vec();
        bad[0] ^= 1;
        fs::write(root.join(named("0002.pack")), &bad).unwrap();
        fs::write(root.join("else.pack"), parts[2]).unwrap();
        let own = Own::scan(&root).unwrap();
        let missing = own.missing(&m, &mut Progress::quiet()).unwrap();
        assert_eq!(missing.len(), 1, "the changed one alone");
        assert_eq!(missing[0].name, m.parts[2].name);
        let to = root.join("copy");
        assert!(own.copy(&m.parts[0], &to, &mut |_| Ok(())).unwrap());
        assert_eq!(fs::read(&to).unwrap(), parts[0]);
        assert!(!own.copy(&m.parts[2], &to, &mut |_| Ok(())).unwrap());
        assert_eq!(fs::read(&doubled).unwrap(), parts[0]);
        // Changed since it was looked at: the copy is refused.
        fs::write(&doubled, vec![0; 500]).unwrap();
        assert!(!own.copy(&m.parts[0], &to, &mut |_| Ok(())).unwrap());
        assert!(!to.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
