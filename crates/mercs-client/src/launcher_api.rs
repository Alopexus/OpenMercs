//! One request before logging, controllers, audio, the archive and window.
//! Only the adapters request loads graphics drivers. Keep startup diagnostic
//! lines separate from the framed response on stdout.
use crate::{
    graphics_settings as graphics, install,
    machine::{self, Change, Control, Machine, Media, Preset, Reply, Request, Row, State, Track},
    music::originals,
    pad_bindings, reporting, settings_rows as rows, sound_settings as sound,
};
use mercs_campaign::ruleset::{MusicLoop, Ruleset, Soundtrack};
use std::{io::Read, path::PathBuf};

pub fn serve() {
    use std::io::BufRead;
    let mut line = String::new();
    let result = std::io::stdin().lock().take(65536).read_line(&mut line);
    let reply = result
        .map_err(|e| e.to_string())
        .and_then(|_| serde_json::from_str(&line).map_err(|e| e.to_string()))
        .and_then(handle);
    match serde_json::to_string(&reply) {
        Ok(json) => println!("OPENMERCS/1 {json}"),
        Err(e) => eprintln!("Launcher reply: {e}"),
    }
}

fn rules(machine: &Machine) -> Ruleset {
    let mut rules = match machine.preset {
        Preset::Classic => Ruleset::CLASSIC,
        Preset::Enhanced => Ruleset::ENHANCED,
    };
    rules.presentation.soundtrack = match machine.soundtrack {
        Track::Original => Soundtrack::Originals,
        Track::Remade => Soundtrack::Remade,
    };
    rules.presentation.music_loop = if machine.seamless {
        MusicLoop::Seamless
    } else {
        MusicLoop::Disc
    };
    rules
}

/// **The soundtrack and the loop the launcher's settings choose**, for a net
/// game the command line joins, which has no shell to ask.
pub fn own_music() -> crate::net_play::OwnMusic {
    let machine = machine::path()
        .and_then(|p| Machine::read(&p))
        .unwrap_or_default();
    let p = rules(&machine).presentation;
    (p.soundtrack, p.music_loop)
}

pub fn start(shell: &mut mercs_shell::Shell, archive: &[u8]) {
    // Only seed a brand-new title. Load and replay continue to restore their
    // own rules, and the existing in-flight overrides still take precedence.
    match machine::path().and_then(|p| Machine::read(&p)) {
        Ok(machine) => {
            shell.ruleset = rules(&machine);
            let overrides = effective(&machine);
            if !overrides.is_empty() {
                println!("{overrides}");
            }
            println!(
                "title defaults: {:?} rules, {:?} music, {:?} loop",
                shell.ruleset.rules.preset(),
                shell.ruleset.presentation.soundtrack,
                shell.ruleset.presentation.music_loop
            );
        }
        Err(e) => eprintln!("launcher settings: {e}"),
    }
    match std::env::var("MERCS_START_PAGE").as_deref() {
        Ok("multiplayer") => crate::net_shell::with(|page| page.open(archive)),
        Ok("controls") => {
            shell.open_options();
            crate::controls_page::with(|page| page.open());
        }
        _ => {}
    }
}

fn media(given: Option<PathBuf>, remember: bool) -> Result<Reply, String> {
    let path = given
        .or_else(|| machine::paths::env_path(install::LEVER))
        .or_else(|| install::remembered_in(&install::remembered_file()?));
    let report = if let Some(path) = path {
        install::check(&install::archive_in(&path))
    } else if let Some(report) = install::search(&install::candidates()) {
        report
    } else {
        return Ok(Reply::Media(Media::default()));
    };
    let report = report.verify_import();
    let usable = report.usable();
    if remember && usable {
        install::remember(&report.archive)?;
    }
    Ok(Reply::Media(Media {
        usable,
        edition: report.items.iter().find_map(|i| match i.state {
            install::State::Tested => Some("Mercenaries Titanium".into()),
            install::State::Preview(name) => Some(name.into()),
            _ => None,
        }),
        tested: report
            .items
            .iter()
            .any(|i| i.state == install::State::Tested),
        archive: report.archive,
        checks: report
            .items
            .iter()
            .map(|i| (i.found(), i.name.to_owned(), i.words()))
            .collect(),
    }))
}

fn scene() -> rows::Scene {
    rows::Scene {
        remade_cockpit: true,
        classic_look: false,
        shipped: crate::hardware::compression::shipped_root().is_some(),
        frame: graphics::resolution(),
    }
}

fn ids() -> impl Iterator<Item = (rows::PageTab, rows::Id)> {
    rows::PageTab::ALL.into_iter().flat_map(|tab| {
        tab.entries().iter().filter_map(move |entry| match entry {
            rows::Entry::Row(id) => Some((tab, *id)),
            rows::Entry::Heading(_) => None,
        })
    })
}

fn locked(id: rows::Id, scene: &rows::Scene) -> Option<String> {
    rows::lever(id).or_else(|| rows::greyed(id, scene).map(str::to_owned))
}

fn effective(machine: &Machine) -> String {
    let base = rules(machine);
    let resolved = mercs_shell::ruleset::resolve(base, &crate::campaign::overrides_from_env());
    if resolved == base {
        return String::new();
    }
    format!(
        "Flight overrides: {:?} rules, {:?} presentation, {:?} music, {:?} loop.",
        resolved.rules.preset(),
        resolved.presentation.look_preset(),
        resolved.presentation.soundtrack,
        resolved.presentation.music_loop
    )
}

fn describe() -> State {
    let scene = scene();
    let g = graphics::current();
    let s = sound::current();
    let originals = sound::original_music();
    let music = originals
        .as_deref()
        .map(|p| originals::scan(p).summary())
        .unwrap_or_default();
    let controls = pad_bindings::Controls::load();
    let bindings = pad_bindings::PadAction::ALL
        .into_iter()
        .filter_map(|action| {
            controls.binding_for(action).map(|(layer, button)| {
                (action.label().to_owned(), format!("{layer:?} / {button:?}"))
            })
        })
        .collect();
    let rows = ids()
        .map(|(tab, id)| Row {
            group: tab.name().to_owned(),
            id: format!("{id:?}"),
            label: rows::label(id).to_owned(),
            help: rows::strip(id, &scene),
            locked: locked(id, &scene),
            control: match rows::control(id, &g, &scene) {
                rows::Control::Choices { labels, at } => Control::Choices(labels, at),
                rows::Control::Track {
                    low,
                    high,
                    value,
                    words,
                    ..
                } => Control::Track(low, high, value, words),
                rows::Control::Steps { words, .. } if id == rows::Id::Resolution => {
                    let mut labels: Vec<_> = graphics::RESOLUTIONS
                        .iter()
                        .map(|(w, h)| format!("{w} × {h}"))
                        .collect();
                    // Keep a hand-set size visible until the player chooses a preset.
                    let at = graphics::RESOLUTIONS
                        .iter()
                        .position(|&size| size == g.resolution)
                        .unwrap_or_else(|| {
                            labels.push(words);
                            labels.len() - 1
                        });
                    Control::Choices(labels, Some(at))
                }
                rows::Control::Steps {
                    words,
                    lower,
                    higher,
                } => Control::Steps(words, lower, higher),
            },
        })
        .collect();
    let (w, h) = crate::frame_size();
    let mode = if crate::fullscreen_requested() {
        "Fullscreen"
    } else {
        "Window"
    };
    State {
        texture_preparation: true,
        overrides: machine::path()
            .and_then(|p| Machine::read(&p))
            .map(|machine| effective(&machine))
            .unwrap_or_default(),
        rows,
        display: format!(
            "{mode}  {w} x {h}  /  {:?}",
            crate::hardware::Renderer::from_env()
        ),
        volume: (sound::music_level() * 100.0).round() as u8,
        library: s.library,
        originals,
        music,
        logs: reporting::folder(true),
        saves: mercs_shell::saves::SaveStore::root_from(
            machine::paths::env_path("MERCS_SAVES"),
            machine::paths::data_dir(),
        ),
        bindings,
    }
}

fn handle(request: Request) -> Result<Reply, String> {
    match request {
        Request::Textures { archive, prepare } => {
            graphics::activate();
            if !install::check(&archive).verify_import().usable() {
                return Err("Check original media in Game Files, then retry.".into());
            }
            let bytes = std::fs::read(&archive)
                .map_err(|_| "Cannot read original media. Check Game Files.")?;
            let archive = mercs_shell::Archive::open(bytes)
                .map_err(|_| "Invalid archive. Check Game Files.")?;
            return crate::resident_world::textures::traced::launcher(archive.bytes(), prepare)
                .map(Reply::Textures);
        }
        Request::Find(given) => return media(given, false),
        Request::Remember(path) => return media(Some(path), true),
        Request::Adapters => {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
            let mut names: Vec<_> = instance
                .enumerate_adapters(wgpu::Backends::all())
                .into_iter()
                .map(|a| a.get_info().name)
                .collect();
            names.sort();
            names.dedup();
            return Ok(Reply::Adapters(names));
        }
        Request::Report(description) => {
            let folder = reporting::folder(true).ok_or("Logging is disabled.")?;
            let made = reporting::make_report_here(&folder)?;
            let text = mercs_master::report::names::Names::of_this_machine().redact(&description);
            if !text.trim().is_empty() {
                let mut output = std::fs::File::create_new(made.zip.with_extension("txt"))
                    .map_err(|e| e.to_string())?;
                std::io::Write::write_all(&mut output, text.as_bytes())
                    .map_err(|e| e.to_string())?;
            }
            return Ok(Reply::Report(made.zip, made.files, text));
        }
        Request::State => graphics::activate(),
        Request::Graphics { id, change } => {
            graphics::activate();
            let (_, id) = ids()
                .find(|(_, i)| format!("{i:?}") == id)
                .ok_or("Unknown row")?;
            let scene = scene();
            if let Some(reason) = locked(id, &scene) {
                return Err(reason);
            }
            let change = match change {
                Change::Choice(i) => rows::Change::Choose(i),
                Change::Number(n) => rows::Change::Number(n),
                Change::Step(by) => rows::Change::Step(by.signum()),
            };
            if let Some(edit) = rows::edit(id, change, &graphics::current(), &scene) {
                graphics::change(edit)?;
            }
        }
        Request::Sound {
            volume,
            library,
            originals,
        } => {
            graphics::activate();
            if let Some(path) = &originals {
                if machine::paths::env_path(sound::ORIGINALS_LEVER).is_some() {
                    return Err(sound::ORIGINALS_LEVER.into());
                }
                let scan = originals::scan(path);
                if scan.tracks.is_empty() {
                    return Err(scan.summary());
                }
                for track in scan.tracks.values() {
                    let mut decoder = originals::open(&track.path)?;
                    if decoder.fill(&mut Vec::new(), 1)? == 0 {
                        return Err(format!("No audio in {}", track.path.display()));
                    }
                }
            }
            if volume.is_some() && sound::music_lever().is_some() {
                return Err(sound::MUSIC_LEVER.into());
            }
            if let Some(name) = &library {
                if graphics::lever(crate::sound_library::LEVER).is_some() {
                    return Err(crate::sound_library::LEVER.into());
                }
                if !matches!(name.as_str(), "original" | "remade") {
                    return Err("Unknown sound library".into());
                }
            }
            sound::change(move |s| {
                if let Some(volume) = volume {
                    s.music_level = f32::from(volume.min(100)) / 100.0;
                }
                if let Some(library) = library {
                    s.library = library;
                }
                if originals.is_some() {
                    s.original_music = originals;
                }
            })?;
        }
    }
    Ok(Reply::State(describe()))
}

/// Exit status understood by the supervising launcher. This is a deliberate
/// request to change profile, never a crash.
pub const OPEN_ADDONS: i32 = 73;
pub static RETURN_TO_ADDONS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub fn returning() -> bool {
    RETURN_TO_ADDONS.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn machine_seed_keeps_rules_separate_from_music() {
        assert_eq!(rules(&Machine::default()), Ruleset::ENHANCED);
        let selected = rules(&Machine {
            preset: Preset::Classic,
            ..Machine::default()
        });
        assert_eq!(selected.rules, Ruleset::CLASSIC.rules);
        assert_eq!(selected.presentation.soundtrack, Soundtrack::Remade);
        assert_eq!(selected.presentation.music_loop, MusicLoop::Seamless);
    }
}
