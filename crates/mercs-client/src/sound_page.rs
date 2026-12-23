// **The Options page's music**, on the Presentation tab (the mission-music
// ADR): the volume of each kind of sound; the career's two settings, the
// soundtrack and its loop; then this machine's, whether the shell has music
// and the original soundtrack's folder, in `sound.json` beside the saves
// (`sound_settings`); and the sound library Enhanced plays (ADR 0208), this
// machine's too.
//
// Included into the shell's screens beside `menu_pages`, whose controls it
// draws with.

use super::menu_pages::{choice_row, field, level_row, note, section, toggle};
use super::*;
use crate::sound_settings::Level;
use mercs_campaign::ruleset::{MusicLoop, Soundtrack};

thread_local! {
    /// The folder field's text while it is being typed, so a half-typed
    /// path is not scanned or kept until it is left.
    static DRAFT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The last folder read and what was found there: a scan reads every
    /// file's tags, which is not a thing to do every frame.
    static FOUND: std::cell::RefCell<Option<(std::path::PathBuf, String)>> =
        const { std::cell::RefCell::new(None) };
    /// The level moved and not yet heard: its sample waits for the pointer
    /// to be let go.
    static MOVED: std::cell::Cell<Option<Level>> = const { std::cell::Cell::new(None) };
    /// The page held at its volumes, for the screen self-test's picture.
    static AT_VOLUME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Hold the page scrolled to its volumes, or let it go.
pub(crate) fn hold_at_volume(hold: bool) {
    AT_VOLUME.with(|at| at.set(hold));
}

/// **Volume**: a row a level, in one column. A level moved is heard at once
/// in whatever is sounding, and a short sound of its kind is played when it
/// is let go.
fn volume(ui: &mut Ui) {
    ui.add_space(8.0);
    if AT_VOLUME.with(std::cell::Cell::get) {
        ui.scroll_to_cursor_animation(Some(egui::Align::Min), egui::style::ScrollAnimation::none());
    }
    section(ui, "Volume");
    for level in Level::ALL {
        if level == Level::Music
            && let Some(set) = crate::sound_settings::music_lever()
        {
            note(
                ui,
                &format!(
                    "Music: {} (set by {})",
                    crate::sound_settings::level_words(set),
                    crate::sound_settings::MUSIC_LEVER
                ),
            );
            continue;
        }
        if let Some(value) = level_row(ui, level.name(), level.now(), level.default()) {
            if let Err(error) = level.set(value) {
                eprintln!("sound: {error}");
            }
            MOVED.with(|moved| moved.set(Some(level)));
            ui.ctx().request_repaint();
        }
    }
    if !ui.input(|i| i.pointer.any_down())
        && let Some(level) = MOVED.with(std::cell::Cell::take)
    {
        crate::sound_settings::play_sample(level);
        ui.ctx().request_repaint();
    }
    ui.add_space(6.0);
    note(
        ui,
        "Speech is the Mech's computer, your lance, briefings and announcements. Films follow the master volume.",
    );
}

/// What the folder holds, read once per folder.
fn found(folder: &std::path::Path) -> String {
    FOUND.with(|found| {
        let mut found = found.borrow_mut();
        if let Some((at, summary)) = found.as_ref()
            && at == folder
        {
            return summary.clone();
        }
        let summary = crate::music::originals::scan(folder).summary();
        *found = Some((folder.to_path_buf(), summary.clone()));
        summary
    })
}

/// **Volume**, then **Music**: the career's soundtrack and loop, then the
/// machine's switch for the shell's and its folder.
pub(super) fn music(ui: &mut Ui, shell: &mut Shell, view: &mercs_shell::shell::OptionsView) {
    volume(ui);
    let p = view.ruleset.presentation;
    ui.add_space(8.0);
    section(ui, "Music");
    if toggle(
        ui,
        "Remade soundtrack",
        p.soundtrack == Soundtrack::Remade,
    ) {
        shell.set_soundtrack(if p.soundtrack == Soundtrack::Remade {
            Soundtrack::Originals
        } else {
            Soundtrack::Remade
        });
    }
    if toggle(
        ui,
        "Loop music without gaps",
        p.music_loop == MusicLoop::Seamless,
    ) {
        shell.set_music_loop(if p.music_loop == MusicLoop::Seamless {
            MusicLoop::Disc
        } else {
            MusicLoop::Seamless
        });
    }
    let menus = crate::sound_settings::current().shell_music;
    if toggle(ui, "Music in the menus", menus)
        && let Err(error) = crate::sound_settings::change(|s| s.shell_music = !menus)
    {
        eprintln!("sound: {error}");
    }
    ui.add_space(6.0);
    note(
        ui,
        "Each mission has its own track. Training is silent.",
    );
    ui.add_space(8.0);
    let settings = crate::sound_settings::current();
    let lever = crate::campaign::env_path(crate::sound_settings::ORIGINALS_LEVER);
    let saved = settings
        .original_music
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let mut text = DRAFT
        .with(|d| d.borrow().clone())
        .unwrap_or_else(|| saved.clone());
    let response = field(
        ui,
        "Original soundtrack folder",
        &mut text,
        "Ogg Vorbis, FLAC, MP3, WAV or Opus",
    );
    if response.changed() {
        DRAFT.with(|d| *d.borrow_mut() = Some(text.clone()));
    }
    if response.lost_focus() {
        DRAFT.with(|d| *d.borrow_mut() = None);
        let trimmed = text.trim().trim_matches('"').to_string();
        if trimmed != saved {
            let folder = (!trimmed.is_empty()).then(|| std::path::PathBuf::from(&trimmed));
            if let Err(error) = crate::sound_settings::change(|s| s.original_music = folder) {
                eprintln!("sound: {error}");
            }
        }
    }
    let shown = match (&lever, crate::sound_settings::original_music()) {
        (Some(dir), _) => format!(
            "{}={} decides for this run: {}",
            crate::sound_settings::ORIGINALS_LEVER,
            dir.display(),
            found(dir)
        ),
        (None, Some(dir)) => found(&dir),
        (None, None) => "No folder selected. Using remade tracks. Original tracks use tags or numbered filenames.".to_string(),
    };
    note(ui, &shown);
    library(ui, view);
}

/// **Weapon and Mech sounds** (ADR 0208): the archive's, or a library's in
/// their place, under Enhanced; this machine's choice, in `sound.json`.
fn library(ui: &mut Ui, view: &mercs_shell::shell::OptionsView) {
    let offered = crate::sound_library::offered();
    let words: Vec<String> = offered.iter().map(|id| id.to_ascii_uppercase()).collect();
    let choices: Vec<(usize, &str)> = words.iter().map(String::as_str).enumerate().collect();
    let current = crate::sound_settings::current().library;
    let value = offered.iter().position(|id| *id == current).unwrap_or(0);
    ui.add_space(8.0);
    section(ui, "Weapon and Mech sounds");
    if let Some(chosen) = choice_row(
        ui,
        "Enhanced sound effects",
        &choices,
        value,
        crate::sound_library::lever()
            .map(|v| format!("{}={v}", crate::sound_library::LEVER)),
    ) && let Some(id) = offered.get(chosen).cloned()
        && let Err(error) = crate::sound_settings::change(move |s| s.library = id)
    {
        eprintln!("sound: {error}");
    }
    ui.add_space(6.0);
    note(
        ui,
        "Remade sounds by Kh0rnz. Missing sounds use originals. Applies next flight.",
    );
    if crate::dressing::classic_look(&view.ruleset.presentation) {
        note(
            ui,
            "Classic always uses original sounds.",
        );
    }
}
