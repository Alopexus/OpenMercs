//! Desktop OpenMercs bootstrap. Everything runs relative to the installed
//! binaries or the selected profile, including the headless rehearsal.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../../mercs-client/src/clipboard.rs"]
mod clipboard;
#[path = "../../mercs-client/src/folder_dialog.rs"]
mod folder_dialog;
#[allow(dead_code)]
#[path = "../../mercs-client/src/keyboard_mouse.rs"]
mod keyboard_mouse;
#[path = "../../mercs-client/src/machine.rs"]
mod machine;
#[path = "../../mercs-client/src/no_window.rs"]
mod no_window;
#[allow(dead_code)]
#[path = "../../mercs-client/src/menu_nav.rs"]
mod pad_bindings;
#[allow(dead_code)]
#[path = "../../mercs-client/src/ui.rs"]
mod ui;
// Desktop text entry uses the native keyboard exclusively.
mod osk {
    pub fn is_open(_: &egui::Context) -> bool {
        false
    }
}
mod disc;
mod find;
mod news;
mod pages;
mod runtime;
mod trouble;
mod window;

use machine::{Preset, Reply, Request, Track};
use runtime::{Install, Profile};
use std::{path::PathBuf, process};

fn main() {
    let code = match run(std::env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(reason) => {
            eprintln!("OpenMercs: {reason}");
            2
        }
    };
    process::exit(code)
}

fn run(args: Vec<String>) -> Result<i32, String> {
    let install = Install::here()?;
    let _launcher = runtime::GameLock::launcher(&install)?;
    let Some(action) = args.first().map(String::as_str) else {
        return window::open(install).map(|_| 0);
    };
    if action == "--version" {
        println!("{} {}", install.version, mercs_net::BUILD);
        return Ok(0);
    }
    if action == "--update" {
        let _guard = Profile::load()?.lock()?;
        let check = install.tool("mercs-update", &["check"])?;
        if check.code == 10 {
            let offer = runtime::Offer::parse(&check.text)?;
            println!("{}", offer.summary());
            let output = install.tool("mercs-update", &["apply", &offer.digest])?;
            println!("{}", output.text);
            return Ok(output.code);
        }
        println!("{}", check.text);
        return Ok(check.code);
    }
    if action == "--snapshot" {
        let picture = args.get(1).ok_or("Expected a PNG filename")?;
        return pages::snapshot(&install, picture, args.get(2).map(String::as_str)).map(|()| 0);
    }
    let mut profile = Profile::load()?;
    let _guard = profile.lock()?;
    match action {
        "--import-image" => {
            let given = absolute(args.get(1).ok_or("Choose a disc image, a CD or a folder.")?)?;
            let folder = found(&given)?;
            let checked = install.media(Request::Find(Some(folder)))?;
            runtime::checked(&checked)?;
            runtime::checked(&install.media(Request::Remember(checked.archive))?)?;
            Ok(0)
        }
        "--setup" => {
            let mut words = args.iter().skip(1);
            let given = absolute(words.next().ok_or("Expected the original game")?)?;
            let given = found(&given)?;
            let media = install.media(Request::Find(Some(given)))?;
            runtime::checked(&media)?;
            let mut machine = profile.machine.clone();
            let mut originals = None;
            while let Some(flag) = words.next() {
                match flag.as_str() {
                    "--classic" => machine.preset = Preset::Classic,
                    "--enhanced" => machine.preset = Preset::Enhanced,
                    "--disc" => machine.seamless = false,
                    "--seamless" => machine.seamless = true,
                    "--original" => {
                        originals = Some(absolute(
                            words.next().ok_or("Expected a soundtrack folder")?,
                        )?);
                        machine.soundtrack = Track::Original;
                    }
                    "--remade" => {
                        machine.soundtrack = Track::Remade;
                        originals = None;
                    }
                    _ => return Err(format!("Unknown option {flag}")),
                }
            }
            if originals.is_some() {
                install.ask(Request::Sound {
                    volume: None,
                    library: None,
                    originals,
                })?;
            }
            runtime::checked(&install.media(Request::Remember(media.archive))?)?;
            profile.save(machine)?;
            println!(
                "Ready. {:?} rules, {:?} soundtrack.",
                profile.machine.preset, profile.machine.soundtrack
            );
            Ok(0)
        }
        "--check" | "--play" | "--steamvr" => {
            let media = install.media(Request::Find(None))?;
            runtime::checked(&media)?;
            if action == "--check" {
                if let Reply::State(state) = install.ask(Request::State)? {
                    println!(
                        "{} {} {:?} {:?} {}",
                        install.version,
                        mercs_net::BUILD,
                        profile.machine.preset,
                        profile.machine.soundtrack,
                        state.display
                    );
                    println!("{}\n{}", state.music, state.overrides);
                    install.health()?;
                } else {
                    return Err("Expected client settings".into());
                }
                return Ok(0);
            }
            let extra = match args.get(1).map(String::as_str) {
                None => &[][..],
                Some("--") => &args[2..],
                _ => return Err("Use -- before client arguments".into()),
            };
            let (mut child, _lease) = install.play(
                &profile.machine,
                &media.archive,
                if action == "--steamvr" { "vr" } else { "play" },
                extra,
            )?;
            let status = child.wait().map_err(|e| e.to_string())?;
            Ok(status.code().unwrap_or(1))
        }
        _ => Err("Use --setup GAME, --import-image GAME, --check, --play, --steamvr, --version or --update.".into()),
    }
}

/// The folder to play from, whatever form of the game was named.
fn found(given: &std::path::Path) -> Result<PathBuf, String> {
    let go = std::sync::atomic::AtomicBool::new(false);
    find::look(given, &go)
        .and_then(|find| find::bring(&find, &disc::media_root()?, &go))
        .map_err(|trouble| {
            find::note(&trouble.line());
            trouble.line()
        })
}

fn absolute(s: &str) -> Result<PathBuf, String> {
    std::path::absolute(s).map_err(|e| e.to_string())
}
