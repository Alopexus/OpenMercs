//! **The build id** both ends of a net game say and check (ADR 0114's
//! strict build match): the commit the build began from, from `git`, and
//! `-dirty` when the tree held uncommitted changes to tracked files as the
//! id was taken. `MERCS_BUILD_ID` names it instead (a build without `git`);
//! with neither the id says `nogit`, which matches only another such build.
//!
//! The script runs again when the checkout's `HEAD` or its branch moves,
//! not on every edit: a build after an edit to a clean tree keeps the
//! commit's id until the next commit. Builds flown against another person
//! come from a commit (memory note `flight-build-from-a-clean-worktree`).
//!
//! **The id is only as fresh as the programs built with it.** Every program
//! that says it (the client, `mercs-server`, `mercs-bot`) must be built in
//! the one command: `cargo build --release -p mercs-client -p mercs-server
//! --bin mercs-client --bin mercs-server --bin mercs-bot`. A `--bin` names
//! the programs of *every* package given with `-p`, so
//! `-p mercs-client --bin mercs-client -p mercs-server` builds the client
//! alone and leaves the server and the bot of an earlier build in the
//! target (2026-12-09: a flight build's server a commit behind its client
//! refused every client). `tools/flight-check/seat-check.sh <folder>` reads
//! the three ids and seats a bot on the loopback. A build with no id (`git`
//! missing, no `MERCS_BUILD_ID`) or from a tree with uncommitted changes
//! warns here, in the build's own output.

use std::path::{Path, PathBuf};
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn watch(path: &Path) {
    if path.exists() {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=MERCS_BUILD_ID");
    let id = match std::env::var("MERCS_BUILD_ID") {
        Ok(id) if !id.trim().is_empty() => id.trim().to_owned(),
        _ => from_git().unwrap_or_else(|| "nogit".to_owned()),
    };
    if id == "nogit" {
        println!(
            "cargo:warning=mercs-net: no build id: `git` gave no commit and MERCS_BUILD_ID is unset, so this build matches only another `nogit` build"
        );
    } else if id.ends_with("-dirty") {
        println!(
            "cargo:warning=mercs-net: build id {id}: the tree has uncommitted changes to tracked files, so no other build matches it"
        );
    }
    println!("cargo:rustc-env=MERCS_BUILD_ID={id}");
}

fn from_git() -> Option<String> {
    let dir = PathBuf::from(git(&["rev-parse", "--git-dir"])?);
    let common = PathBuf::from(git(&["rev-parse", "--git-common-dir"])?);
    // `HEAD`'s reflog takes a line at every commit, checkout and reset,
    // which a branch kept only in `packed-refs` would not show elsewhere.
    watch(&dir.join("HEAD"));
    watch(&dir.join("logs").join("HEAD"));
    watch(&common.join("packed-refs"));
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch(&common.join(&branch));
    }
    let commit = git(&["rev-parse", "--short=10", "HEAD"])?;
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"])
        .is_some_and(|changes| !changes.is_empty());
    Some(if dirty {
        format!("{commit}-dirty")
    } else {
        commit
    })
}
