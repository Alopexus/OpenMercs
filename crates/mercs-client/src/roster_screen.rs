use super::*;
use mercs_shell::shell::{PersonLine, PersonnelFamily, PersonnelView};

pub(super) fn action(
    ui: &mut Ui,
    id: &str,
    title: &str,
    enabled: bool,
    primary_button: bool,
) -> bool {
    let (fill, ink) = if !enabled {
        (palette::ROW, palette::TEXT_DISABLED)
    } else if primary_button {
        (palette::AMBER, palette::ON_AMBER)
    } else {
        (palette::ROW, palette::TEXT)
    };
    let font = if primary_button {
        &type_ramp::BUTTON
    } else {
        &type_ramp::BUTTON_SMALL
    };
    let height = if primary_button {
        theme::controls::PRIMARY_HEIGHT
    } else {
        theme::controls::GLASS_HEIGHTS[1]
    };
    let response = ui
        .push_id(id, |ui| {
            ui.add_enabled(
                enabled,
                egui::Button::new(
                    RichText::new(title)
                        .font(ui::font_id(font))
                        .color(colour(ink)),
                )
                .fill(colour(fill))
                .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)))
                .min_size(egui::vec2(0.0, height)),
            )
        })
        .inner;
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(id), response.rect));
    response.clicked()
}
/// One person of a list. `standing` is what a support pilot is told by, who
/// has no Mech to be assigned to.
fn person_row(
    ui: &mut Ui,
    person: &PersonLine,
    selected: bool,
    standing: Option<&'static str>,
) -> bool {
    row_pick(ui, selected, |ui| {
        ui.set_min_width(ui.available_width());
        label(
            ui,
            &type_ramp::LIST_TITLE,
            palette::TEXT_TITLE,
            &person.name,
        );
        muted(
            ui,
            if person.is_player {
                "COMMANDER"
            } else {
                let assigned = person.assigned.as_deref();
                assigned.or(standing).unwrap_or("UNASSIGNED")
            },
        );
        muted(ui, &format!("Salary rate {}", money(person.salary)));
    })
}
fn profile(ui: &mut Ui, person: Option<&PersonLine>, id: &str, from_founding: bool) {
    section_label(ui, "Profile");
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .id_salt(id)
        .max_height(174.0)
        .min_scrolled_height(174.0)
        .show(ui, |ui| {
ui::pad_scroll(ui);
            if let Some(person) = person {
                body(ui, &person.name);
                if let Some(stats) = &person.records {
                    if !from_founding {
                        muted(ui, "Earlier service history is not recorded.");
                    }
                    data(
                        ui,
                        &format!(
                            "Missions {}   Kills {}   Ejections {}",
                            stats.missions_flown, stats.kills, stats.ejections
                        ),
                    );
                    muted(
                        ui,
                        &format!("Repairs charged: {} C-bills", stats.repairs_charged),
                    );
                    if stats.kill_reports < stats.missions_flown
                        || stats.ejection_reports < stats.missions_flown
                    {
                        muted(ui, "Some flight observations are unavailable.");
                    }
                }
                muted(
                    ui,
                    if person.biography.is_empty() {
                        "No biography supplied."
                    } else {
                        &person.biography
                    },
                );
            } else {
                muted(ui, "Select a person.");
            }
        });
}
pub(super) fn draw(
    context: &egui::Context,
    shell: &mut Shell,
    roster: PersonnelView,
    notice: &Option<String>,
    effect: &mut Option<Effect>,
) {
    let act = |_: &mut Shell, e: Effect, effect: &mut Option<Effect>| {
        if !matches!(e, Effect::None) {
            *effect = Some(e);
        }
    };
    bottom_bar(context, shell, notice, |_, _| {});
    let crew = roster.family == PersonnelFamily::Crew;
    let owned = if crew { &roster.crew } else { &roster.support };
    let offered = if crew {
        &roster.offered_crew
    } else {
        &roster.offered_support
    };
    let selected = if crew {
        roster.selected_person
    } else {
        roster.selected_support
    };
    let capacity = if crew {
        roster.crew_capacity
    } else {
        roster.support_capacity
    };
    // Typographic marks fold to typed ones on both sides, so a straight
    // apostrophe finds the archive's curly one (item 18).
    let query = mercs_campaign::authored::search_key(&roster.query);
    let visible = |p: &&PersonLine| {
        query.is_empty()
            || mercs_campaign::authored::search_key(&p.name).contains(&query)
            || mercs_campaign::authored::search_key(&p.biography).contains(&query)
    };
    let person = owned.get(selected).filter(visible);
    let hire = roster
        .selected_offered
        .and_then(|at| offered.get(at))
        .filter(visible);
    store_screen::region(context, "roster-filter", [32.0, 96.0, 1856.0, 64.0], |ui| {
        ui.horizontal(|ui| {
            for (family, title) in [
                (PersonnelFamily::Crew, "CREW"),
                (PersonnelFamily::Support, "SUPPORT"),
                (PersonnelFamily::Company, "COMPANY"),
            ] {
                if ui
                    .selectable_label(roster.family == family, title)
                    .clicked()
                {
                    shell.personnel_family(family);
                }
            }
            let mut query = roster.query.clone();
            let search = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .hint_text("Search personnel...")
                    .desired_width(300.0),
            );
            crate::osk::offer(ui.ctx(), &search, "Search personnel", &query, false);
            if search.changed() {
                shell.search_personnel(query);
            }
        });
    });
    if roster.family == PersonnelFamily::Company {
        company(context, shell);
        return;
    }
    store_screen::region(context, "roster-owned", [32.0, 168.0, 592.0, 800.0], |ui| {
        panel(ui, "Company roster", |ui| {
            muted(
                ui,
                &format!(
                    "{} / {} {}",
                    owned.len(),
                    capacity,
                    if crew { "crew" } else { "support" }
                ),
            );
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt(("roster-owned-list", crew))
                .max_height(320.0)
                .min_scrolled_height(320.0)
                .show(ui, |ui| {
                    for (index, p) in owned.iter().enumerate().filter(|(_, p)| visible(p)) {
                        let standing = (!crew).then_some(if p.support_selected {
                            "SELECTED"
                        } else {
                            "NOT SELECTED"
                        });
                        if person_row(ui, p, selected == index, standing) {
                            if crew {
                                shell.select_person(index);
                            } else {
                                shell.select_support(index);
                            }
                        }
                    }
                    if !owned.iter().any(|p| visible(&p)) {
                        muted(ui, "No personnel match this view.");
                    }
                });
            profile(ui, person, "owned-profile", roster.history_from_founding);
            ui.horizontal(|ui| {
                if let Some(p) = person
                    && let Some(id) = p.identity
                {
                    if !crew
                        && action(
                            ui,
                            "roster-support-toggle",
                            if p.support_selected {
                                "CLEAR SELECTION"
                            } else {
                                "SELECT SUPPORT"
                            },
                            roster.support_toggle_available,
                            false,
                        )
                    {
                        shell.toggle_support(id);
                    }
                    if crew
                        && p.assigned.is_some()
                        && action(ui, "roster-unseat", "UNSEAT", true, false)
                    {
                        shell.unassign(id);
                    }
                    if roster.can_release
                        && !p.is_player
                        && action(ui, "roster-release", "RELEASE", true, false)
                    {
                        let e = if crew {
                            shell.release_crew(id)
                        } else {
                            shell.release_support(id)
                        };
                        act(shell, e, effect);
                    }
                }
            });
            muted(
                ui,
                "Release returns the person to this contract's hiring hall.",
            );
        });
        // **The pad's panels** (LT and RT): the three columns, each
        // coming back to its last row.
        ui::pad_panel(ui, "roster-owned", ui.min_rect());
    });
    store_screen::region(
        context,
        "roster-seats",
        [648.0, 168.0, 592.0, 800.0],
        |ui| {
            panel(
                ui,
                if crew {
                    "Mech assignment"
                } else {
                    "Support capacity"
                },
                |ui| {
                    if crew {
                        muted(ui, "Select a pilot and a Mech, then SEAT.");
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .id_salt("roster-mechs")
                            .max_height(260.0)
                            .min_scrolled_height(260.0)
                            .show(ui, |ui| {
                                for (index, (_, name, occupant)) in roster.mechs.iter().enumerate()
                                {
                                    let pilot = roster
                                        .crew
                                        .iter()
                                        .find(|p| p.identity == *occupant)
                                        .map(|p| p.name.as_str())
                                        .unwrap_or("No pilot");
                                    if row_pick(ui, index == roster.selected_mech, |ui| {
                                        body(ui, &format!("Bay {} / {name}", index + 1));
                                        muted(ui, pilot);
                                    }) {
                                        shell.select_mech(index);
                                    }
                                }
                                if roster.mechs.is_empty() {
                                    muted(ui, "No owned Mechs.");
                                }
                            });
                        let seat = person
                            .and_then(|p| p.identity)
                            .zip(roster.mechs.get(roster.selected_mech).and_then(|m| m.0));
                        if action(ui, "roster-seat", "SEAT", seat.is_some(), true)
                            && let Some((p, m)) = seat
                        {
                            let e = shell.assign(p, m);
                            act(shell, e, effect);
                        }
                        muted(ui, "Seating replaces the Mech's current pilot.");
                    } else {
                        body(ui, "One support record may be hired.");
                        muted(
                            ui,
                            "Support is managed separately and does not occupy a lance seat.",
                        );
                        // Whether he flies the next mission (`RULE` 149).
                        if !roster.support_line.is_empty() {
                            section_label(ui, "Next mission");
                            body(ui, &roster.support_line);
                            if roster.support_flies {
                                body(
                                    ui,
                                    "Aerotech strike (Alt+X) sends him at your target and \
                                     Aerotech recall (Alt+C) brings him back. Both keys can be \
                                     changed on the Controls page.",
                                );
                            }
                        }
                    }
                    section_label(ui, "Deploying lance");
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .id_salt("roster-deployment")
                        .max_height(175.0)
                        .show(ui, |ui| {
ui::pad_scroll(ui);
                            for slot in &roster.deployment {
                                muted(
                                    ui,
                                    &format!(
                                        "{} / {} / {}",
                                        if slot.is_player {
                                            "COMMAND".into()
                                        } else {
                                            format!("WING {}", slot.slot)
                                        },
                                        slot.pilot,
                                        slot.mech.as_deref().unwrap_or("NO MECH")
                                    ),
                                );
                            }
                        });
                    muted(
                        ui,
                        "The commander and first three assigned crew in roster order deploy.",
                    );
                    section_label(ui, "Company expenses");
                    data(ui, &format!("Salary rate  {}", money(roster.salary_rate)));
                    data(
                        ui,
                        &format!("Settlement expenses  {}", money(roster.settlement_expenses)),
                    );
                },
            );
            ui::pad_panel(ui, "roster-seats", ui.min_rect());
        },
    );
    if roster.can_hire {
        store_screen::region(
            context,
            "roster-offered",
            [1264.0, 168.0, 624.0, 800.0],
            |ui| {
                panel(ui, "Contract hiring hall", |ui| {
                    muted(
                        ui,
                        &format!(
                            "{} offered / {} places open",
                            offered.len(),
                            capacity.saturating_sub(owned.len())
                        ),
                    );
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .id_salt(("roster-offered-list", crew))
                        .max_height(320.0)
                        .min_scrolled_height(320.0)
                        .show(ui, |ui| {
                            for (index, p) in offered.iter().enumerate().filter(|(_, p)| visible(p))
                            {
                                let standing = (!crew).then_some("FOR HIRE");
                                if person_row(
                                    ui,
                                    p,
                                    Some(index) == roster.selected_offered,
                                    standing,
                                ) {
                                    shell.select_offered_person(index);
                                }
                            }
                            if !offered.iter().any(|p| visible(&p)) {
                                muted(ui, "No offered personnel match this view.");
                            }
                        });
                    profile(ui, hire, "offered-profile", roster.history_from_founding);
                    if action(
                        ui,
                        "roster-hire",
                        "HIRE",
                        hire.is_some() && owned.len() < capacity,
                        true,
                    ) && let Some(at) = roster.selected_offered
                    {
                        let e = if crew {
                            shell.hire_crew(at)
                        } else {
                            shell.hire_support(at)
                        };
                        act(shell, e, effect);
                    }
                    muted(
                        ui,
                        if owned.len() >= capacity {
                            "The roster is full. Release someone to hire another."
                        } else {
                            "No signing fee. Salaries are included at settlement."
                        },
                    );
                });
                ui::pad_panel(ui, "roster-offered", ui.min_rect());
            },
        );
    }
}

fn company(context: &egui::Context, shell: &mut Shell) {
    store_screen::region(
        context,
        "company-records",
        [948.0, 168.0, 940.0, 800.0],
        |ui| {
            panel(ui, "Career records", |ui| {
                let Some(records) = shell.records() else {
                    return;
                };
                if !records.from_founding {
                    muted(
                        ui,
                        "Recorded since this save began keeping history. Earlier totals are unknown.",
                    );
                }
                if let Some(f) = &records.founding {
                    body(
                        ui,
                        &format!(
                            "Founded: {}",
                            f.date
                                .as_deref()
                                .map(str::to_owned)
                                .unwrap_or_else(|| f.year.to_string())
                        ),
                    );
                    muted(
                        ui,
                        &format!("Place: {}", f.place.as_deref().unwrap_or("Not specified")),
                    );
                } else {
                    muted(ui, "Founding place and date: not recorded.");
                }
                data(ui, &format!("Missions flown: {}", records.missions_flown));
                data(
                    ui,
                    &format!("Contracts completed: {}", records.contracts_completed),
                );
                data(
                    ui,
                    &format!("Repairs charged: {} C-bills", records.repairs_charged),
                );
                ui.add_space(16.0);
                section_label(ui, "Pilot service records");
                egui::ScrollArea::vertical()
                    .id_salt("pilot-service-records")
                    .max_height(440.0)
                    .show(ui, |ui| {
                        for pilot in &records.pilots {
                            let active = shell.career.as_ref().is_some_and(|c| {
                                c.crew.iter().any(|p| p.identity == Some(pilot.identity))
                            });
                            body(
                                ui,
                                &format!(
                                    "{} · {}",
                                    pilot.name,
                                    if active {
                                        "CURRENT CREW"
                                    } else {
                                        "FORMER CREW"
                                    }
                                ),
                            );
                            let stats = &pilot.stats;
                            data(
                                ui,
                                &format!(
                                    "Missions {}   Kills {}   Ejections {}",
                                    stats.missions_flown, stats.kills, stats.ejections
                                ),
                            );
                            muted(
                                ui,
                                &format!("Repairs charged: {} C-bills", stats.repairs_charged),
                            );
                            if stats.kill_reports < stats.missions_flown
                                || stats.ejection_reports < stats.missions_flown
                            {
                                muted(ui, "Some flight observations are unavailable.");
                            }
                            ui.add_space(12.0);
                        }
                    });
            });
        },
    );
    store_screen::region(
        context,
        "company-crest",
        [32.0, 168.0, 900.0, 800.0],
        |ui| {
            panel(ui, "Company insignia", |ui| {
                body(
                    ui,
                    "Drop a PNG, JPEG or BMP image here, enter its file path, or browse to it.",
                );
                muted(
                    ui,
                    "The image is fitted to a square with transparent margins and saved with this career.",
                );
                let id = egui::Id::new("crest-path-entry");
                let mut path = context
                    .data(|d| d.get_temp::<String>(id))
                    .unwrap_or_default();
                if let Some(file) =
                    context.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()))
                {
                    path = file.display().to_string();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut path)
                        .hint_text("Image file path...")
                        .desired_width(ui.available_width()),
                );
                let browse_id = egui::Id::new("crest-browse");
                let mut browsing = context.data(|d| d.get_temp::<std::path::PathBuf>(browse_id));
                let mut import = None;
                ui.horizontal(|ui| {
                    if action(ui, "crest-import", "IMPORT", !path.trim().is_empty(), true) {
                        import = Some(path.clone());
                    }
                    if glass(ui, "REMOVE") {
                        shell.set_crest(None);
                    }
                    let label = if browsing.is_some() { "CLOSE BROWSER" } else { "BROWSE" };
                    if glass(ui, label) {
                        browsing = match browsing {
                            Some(_) => None,
                            None => Some(crate::crest::browse_start(&path)),
                        };
                    }
                });
                ui.add_space(24.0);
                if let Some(folder) = browsing.clone() {
                    match browser(ui, &folder) {
                        Some(Browsed::Folder(next)) => browsing = Some(next),
                        Some(Browsed::Image(image)) => {
                            path = image.display().to_string();
                            import = Some(path.clone());
                            browsing = None;
                        }
                        None => {}
                    }
                }
                context.data_mut(|d| {
                    d.insert_temp(id, path.clone());
                    match &browsing {
                        Some(folder) => d.insert_temp(browse_id, folder.clone()),
                        None => {
                            d.remove_temp::<std::path::PathBuf>(browse_id);
                            d.remove::<(std::path::PathBuf, Listing)>(egui::Id::new(LISTING));
                        }
                    }
                });
                if let Some(typed) = import {
                    match crate::crest::import(std::path::Path::new(typed.trim().trim_matches('"'))) {
                        Ok(crest) => {
                            shell.set_crest(Some(crest));
                            shell.notice = Some(
                                "Company insignia imported. Save the career to keep it.".into(),
                            );
                        }
                        Err(error) => shell.notice = Some(error),
                    }
                }
                // The browser stands where the insignia is shown.
                if let Some(crest) =
                    crate::crest::from_context(context).filter(|_| browsing.is_none())
                {
                    let key = egui::Id::new(("crest-image", crest.fingerprint()));
                    let texture = context
                        .data(|d| d.get_temp::<egui::TextureHandle>(key))
                        .unwrap_or_else(|| {
                            let texture = context.load_texture(
                                "company-insignia",
                                egui::ColorImage::from_rgba_unmultiplied([256, 256], &crest.rgba),
                                egui::TextureOptions::LINEAR,
                            );
                            context.data_mut(|d| d.insert_temp(key, texture.clone()));
                            texture
                        });
                    ui.image((texture.id(), egui::vec2(256.0, 256.0)));
                } else if browsing.is_none() {
                    muted(
                        ui,
                        "No custom insignia. Mechs retain their original markings.",
                    );
                }
                if glass(ui, "VIEW ON OWNED MECH") {
                    shell.select_tab(mercs_shell::Tab::Hangar);
                    shell.select_mech(shell.selection.mech);
                }
                muted(
                    ui,
                    "Original files remain untouched. Import replaces this career's insignia only.",
                );
            })
        },
    );
}

/// What the insignia browser's player picked.
enum Browsed {
    Folder(std::path::PathBuf),
    Image(std::path::PathBuf),
}

/// A folder's listing, read once on entering it and dropped when the
/// browser closes, so a reopened browser sees what has changed.
type Listing = std::sync::Arc<Result<(Vec<crate::crest::BrowseEntry>, usize), String>>;
const LISTING: &str = "crest-browse-listing";

/// **The insignia page's folder browser**, the pad's way to an image a
/// mouse would drop (ADR 0034): the folder's parent, its sub-folders, then
/// its images, each a row the focus walks. Entering a folder puts the focus
/// on its first row.
fn browser(ui: &mut Ui, folder: &std::path::Path) -> Option<Browsed> {
    let listing_id = egui::Id::new(LISTING);
    let listing = ui
        .ctx()
        .data(|d| d.get_temp::<(std::path::PathBuf, Listing)>(listing_id))
        .filter(|(listed, _)| listed == folder)
        .map(|(_, listing)| listing);
    let fresh = listing.is_none();
    let listing = listing.unwrap_or_else(|| {
        let listing: Listing = std::sync::Arc::new(crate::crest::browse(folder));
        ui.ctx()
            .data_mut(|d| d.insert_temp(listing_id, (folder.to_path_buf(), listing.clone())));
        listing
    });
    muted(ui, &folder.display().to_string());
    let mut picked = None;
    egui::ScrollArea::vertical()
        .id_salt(("crest-browse-rows", folder))
        .max_height(360.0)
        .show(ui, |ui| {
            ui::pad_scroll(ui);
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut first = true;
            let mut row = |ui: &mut Ui, text: &str| {
                let response = pick_response(ui, false, |ui| body(ui, text));
                if std::mem::take(&mut first) && fresh {
                    response.request_focus();
                }
                response.clicked()
            };
            if let Some(parent) = folder.parent()
                && row(ui, "..  Up one folder")
            {
                picked = Some(Browsed::Folder(parent.to_path_buf()));
            }
            match listing.as_ref() {
                Ok((entries, count)) => {
                    for entry in entries {
                        let text = if entry.folder {
                            format!("{}/", entry.name)
                        } else {
                            entry.name.clone()
                        };
                        if row(ui, &text) {
                            picked = Some(if entry.folder {
                                Browsed::Folder(entry.path.clone())
                            } else {
                                Browsed::Image(entry.path.clone())
                            });
                        }
                    }
                    if entries.is_empty() {
                        muted(ui, "No folders or PNG, JPEG or BMP images here.");
                    } else if *count > entries.len() {
                        muted(
                            ui,
                            &format!("{} more not shown; type the path instead.", count - entries.len()),
                        );
                    }
                }
                Err(error) => muted(ui, error),
            }
        });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The pad reaches an image with no pointer: the first row takes the
    /// focus, the D-pad walks the rows and A picks one.
    #[test]
    fn the_insignia_browser_is_walked_by_pad_steps() {
        use crate::pad_bindings::MenuNav;
        let root = std::env::temp_dir().join(format!("mercs-crest-pad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("alpha")).unwrap();
        std::fs::write(root.join("crest.png"), b"").unwrap();
        let mut host = crate::ui::UiHost::new();
        let draw = |host: &mut crate::ui::UiHost| {
            let mut picked = None;
            host.run((1280, 720), |context| {
                egui::CentralPanel::default().show(context, |ui| picked = browser(ui, &root));
            });
            picked
        };
        draw(&mut host);
        draw(&mut host);
        let mut picked = None;
        for step in [MenuNav::Down, MenuNav::Down, MenuNav::Accept] {
            host.push_pad_step(step);
            picked = draw(&mut host).or(picked);
            picked = draw(&mut host).or(picked);
        }
        std::fs::remove_dir_all(&root).unwrap();
        match picked {
            Some(Browsed::Image(path)) => assert_eq!(path, root.join("crest.png")),
            Some(Browsed::Folder(path)) => panic!("picked the folder {}", path.display()),
            None => panic!("nothing picked"),
        }
    }
    #[test]
    #[ignore = "needs original MW2.PRJ; set MERCS_PRJ"]
    fn personnel_and_salvage_controls_commit_only_their_named_actions() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let root = std::env::temp_dir().join(format!("mercs-m6-input-{}", std::process::id()));
        let mut shell = Shell::new(SaveStore::new(root));
        super::super::super::prepare_m6_review(&mut shell, &archive);
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let time = std::cell::Cell::new(0.0);
        let frame = |shell: &mut Shell, events: Vec<egui::Event>| {
            time.set(time.get() + 0.05);
            let _ = context.run(
                egui::RawInput {
                    time: Some(time.get()),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920.0, 1080.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    super::super::draw(context, shell, &archive, &mut None, &mut None);
                },
            );
        };
        let click = |shell: &mut Shell, id: &str| {
            for _ in 0..3 {
                frame(shell, vec![]);
            }
            let rect = context
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(id)))
                .expect(id);
            assert!(rect.bottom() <= 1080.0, "{id} must be on screen: {rect:?}");
            let p = rect.center();
            frame(shell, vec![egui::Event::PointerMoved(p)]);
            for pressed in [true, false] {
                frame(
                    shell,
                    vec![egui::Event::PointerButton {
                        pos: p,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
        };
        let balance = shell.career.as_ref().unwrap().balance;
        let before = shell.career.as_ref().unwrap().crew.len();
        click(&mut shell, "roster-hire");
        assert_eq!(shell.career.as_ref().unwrap().crew.len(), before + 1);
        shell.select_person(before);
        shell.select_mech(1);
        click(&mut shell, "roster-seat");
        assert!(
            shell.career.as_ref().unwrap().crew[before]
                .assigned_mech
                .is_some()
        );
        let seated = shell.career.clone();
        let mech = shell.career.as_ref().unwrap().hangar[1].identity.unwrap();
        shell.assign(i32::MAX, mech);
        assert_eq!(
            shell.career, seated,
            "invalid pilot cannot unseat the occupant"
        );
        click(&mut shell, "roster-unseat");
        assert!(
            shell.career.as_ref().unwrap().crew[before]
                .assigned_mech
                .is_none()
        );
        shell.personnel_family(PersonnelFamily::Support);
        click(&mut shell, "roster-hire");
        assert_eq!(shell.career.as_ref().unwrap().support.len(), 1);
        click(&mut shell, "roster-hire");
        assert_eq!(
            shell.career.as_ref().unwrap().support.len(),
            1,
            "support capacity"
        );
        click(&mut shell, "roster-support-toggle");
        assert!(shell.career.as_ref().unwrap().support[0].selected);
        shell.career.as_mut().unwrap().roster_size_limit = 2;
        let selected = shell.career.clone();
        let id = shell.career.as_ref().unwrap().support[0].identity.unwrap();
        shell.toggle_support(id);
        assert_eq!(shell.career, selected);
        shell.career.as_mut().unwrap().roster_size_limit = 3;
        click(&mut shell, "roster-release");
        assert!(shell.career.as_ref().unwrap().support.is_empty());
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            balance,
            "hiring and release are free"
        );
        shell.personnel_family(PersonnelFamily::Company);
        let image_path =
            std::env::temp_dir().join(format!("mercs-m6-import-{}.png", std::process::id()));
        std::fs::write(
            &image_path,
            mercs_render::png::encode_rgba(16, 8, &vec![[240, 30, 20, 255]; 128]),
        )
        .unwrap();
        context.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("crest-path-entry"),
                image_path.display().to_string(),
            )
        });
        click(&mut shell, "crest-import");
        assert_eq!(
            &shell.career.as_ref().unwrap().crest.as_ref().unwrap().rgba
                [(128 * 256 + 128) * 4..(128 * 256 + 128) * 4 + 4],
            &[240, 30, 20, 255]
        );
        let imported = shell.career.clone();
        context.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("crest-path-entry"),
                image_path.with_extension("missing").display().to_string(),
            )
        });
        click(&mut shell, "crest-import");
        assert_eq!(
            shell.career, imported,
            "failed import preserves the current crest"
        );
        let baseline = shell.career.clone();
        shell.open_salvage(&archive);
        click(&mut shell, "salvage-store-0");
        assert_eq!(shell.career, baseline, "store is a working-copy action");
        click(&mut shell, "salvage-back");
        assert_eq!(
            shell.career, baseline,
            "discard picks leaves recovery pending"
        );
        shell.open_salvage(&archive);
        shell.salvage_filter(Some(mercs_campaign::salvage::SalvageCategory::Energy));
        let View::Salvage(parts) = shell.view(&archive) else {
            panic!("salvage view");
        };
        let part = parts.parts.first().unwrap();
        click(
            &mut shell,
            &format!("salvage-take-{}-{}", part.candidate, part.code),
        );
        let View::Salvage(parts) = shell.view(&archive) else {
            panic!("salvage view");
        };
        click(
            &mut shell,
            &format!("salvage-leave-item-{}", parts.inventory[0].0),
        );
        click(&mut shell, "salvage-return-0");
        assert_eq!(
            shell.career, baseline,
            "taking and returning still affect only working copies"
        );
        shell.salvage_filter(None);
        click(&mut shell, "salvage-store-0");
        click(&mut shell, "salvage-accept");
        // Something is still on the field: ACCEPT asks, REVIEW goes back
        // with nothing committed, and LEAVE REMAINING SALVAGE settles it.
        if shell.salvage_confirming() {
            assert_eq!(shell.career, baseline, "asking commits nothing");
            click(&mut shell, "salvage-review");
            assert!(!shell.salvage_confirming());
            assert_eq!(shell.screen, mercs_shell::Screen::Salvage);
            assert_eq!(shell.career, baseline, "review commits nothing");
            click(&mut shell, "salvage-accept");
            assert!(shell.salvage_confirming());
            click(&mut shell, "salvage-leave-rect");
        }
        assert_eq!(
            shell.career.as_ref().unwrap().inventory.len(),
            baseline.as_ref().unwrap().inventory.len() + 1
        );
        assert_eq!(
            shell.career.as_ref().unwrap().hangar.len(),
            baseline.as_ref().unwrap().hangar.len() + 1
        );
        assert!(!shell.has_salvage());
        assert_eq!(shell.career.as_ref().unwrap().balance, balance);
        let accepted = shell.career.clone();
        shell.accept_salvage();
        assert_eq!(shell.career, accepted, "accept cannot commit twice");
        let file = mercs_campaign::save::SaveFile::new(
            shell.career.clone().unwrap(),
            shell.ruleset,
            shell.contract.clone(),
        );
        let loaded = mercs_campaign::save::decode(&mercs_campaign::save::encode(&file)).unwrap();
        assert_eq!(loaded.career, file.career);
    }
}
