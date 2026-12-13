// **The Options page's music**, on the Presentation tab (the mission-music
// ADR): the career's two settings, the soundtrack and its loop, then this
// machine's two, the original soundtrack's folder and the music level, in
// `sound.json` beside the saves (`sound_settings`); and the sound library
// Enhanced plays (ADR 0208), this machine's too.
//
// Included into the shell's screens beside `menu_pages`, whose controls it
// draws with.

use super::menu_pages::{choice_row, field, note, section, stepper, toggle};
use super::*;
use mercs_campaign::ruleset::{MusicLoop, Soundtrack};

thread_local! {
    /// The folder field's text while it is being typed, so a half-typed
    /// path is not scanned or kept until it is left.
    static DRAFT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The last folder read and what was found there: a scan reads every
    /// file's tags, which is not a thing to do every frame.
    static FOUND: std::cell::RefCell<Option<(std::path::PathBuf, String)>> =
        const { std::cell::RefCell::new(None) };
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

/// **Music**: the career's soundtrack and loop, then the machine's folder
/// and level.
pub(super) fn music(ui: &mut Ui, shell: &mut Shell, view: &mercs_shell::shell::OptionsView) {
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
    ui.add_space(8.0);
    match crate::sound_settings::music_lever() {
        Some(level) => {
            section(ui, "Music level");
            note(
                ui,
                &format!(
                    "{} (set by {})",
                    crate::sound_settings::level_words(level),
                    crate::sound_settings::MUSIC_LEVER
                ),
            );
        }
        None => {
            if let Some(level) = stepper(
                ui,
                "Music volume",
                settings.music_level,
                0.0..=1.0,
                0.05,
            ) && let Err(error) = crate::sound_settings::change(|s| s.music_level = level)
            {
                eprintln!("sound: {error}");
            }
        }
    }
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
