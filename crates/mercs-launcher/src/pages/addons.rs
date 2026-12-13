//! Read the resolved order from the same signed helper used for profile edits.
//! A title tint required by another package counts toward that match too.
mod browse;
use super::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Package {
    id: String,
    version: String,
    digest: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct Status {
    packages: Vec<Package>,
    digest: String,
    summary: String,
}

impl Status {
    fn required(&self, package: &Package) -> bool {
        let key = format!("{}@{}", package.id, package.version);
        self.summary.split(',').any(|item| item == key)
    }

    fn reordered(&self, root: &Path, index: usize, to: usize) -> Result<Vec<String>, String> {
        if index.max(to) >= self.packages.len() || index.abs_diff(to) != 1 {
            return Err("Choose a neighbouring package.".into());
        }
        let mut files = Vec::new();
        for p in &self.packages {
            if p.digest.len() != 64 || !p.digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Invalid package digest. Refresh the profile.".into());
            }
            files.push(
                root.join(format!("{}.zip", p.digest))
                    .into_os_string()
                    .into_string()
                    .map_err(|_| "The ADDONS folder name cannot be read.")?,
            );
        }
        files.swap(index, to);
        Ok(files)
    }
}

enum Action {
    Catalogue(Vec<browse::Listing>, Status, u64),
    Refresh,
    Inspect(String),
    Enable(String, String),
    Disable(String),
    Restore,
    Move(Status, usize, usize),
    Join,
}

pub(super) enum ResultView {
    Status(Status),
    Inspect(String, String),
    Join,
}

fn helper(install: &Install, args: &[&str]) -> Result<String, String> {
    let output = install.tool("mercs-addons", args)?;
    if output.code == 0 {
        Ok(output.text)
    } else {
        Err(output.text)
    }
}

fn execute(
    install: &Install,
    root: &Path,
    profile: &str,
    action: Action,
) -> Result<ResultView, String> {
    let folder = root
        .to_str()
        .ok_or("The ADDONS folder name cannot be read.")?;
    let status = |args: &[&str]| {
        serde_json::from_str::<Status>(&helper(install, args)?)
            .map_err(|e| format!("Cannot read the ADDONS profile. Verify the installation. ({e})"))
    };
    let refresh = || status(&["status", folder, profile]);
    let result = match action {
        Action::Join => {
            refresh()?;
            return Ok(ResultView::Join);
        }
        Action::Catalogue(entries, before, sequence) => {
            browse::apply(install, folder, profile, entries, before, sequence)?
        }
        Action::Refresh => refresh()?,
        Action::Restore => status(&["rollback", folder, profile])?,
        Action::Enable(source, digest) => {
            status(&["enable-checked", folder, profile, &source, &digest])?
        }
        Action::Disable(id) => status(&["disable", folder, profile, &id])?,
        Action::Inspect(source) => {
            #[derive(Deserialize)]
            struct Info {
                id: String,
                version: String,
                class: String,
                digest: String,
                manifest: Details,
            }
            #[derive(Deserialize)]
            struct Details {
                author: String,
                capabilities: Vec<String>,
                conflicts: Vec<String>,
                dependencies: Vec<serde_json::Value>,
            }
            let info: Info = serde_json::from_str(&helper(install, &["inspect", &source])?)
                .map_err(|e| e.to_string())?;
            let note = if info.class == "cosmetic" {
                "Title tint. Independent unless required by another package."
            } else {
                "Everyone in a match needs this package."
            };
            let details = info.manifest;
            let mut text = format!(
                "{} {} by {} | {}. {note}",
                info.id,
                info.version,
                details.author,
                details.capabilities.join(", ")
            );
            if !details.dependencies.is_empty() {
                text.push_str(&format!(
                    " Requires {}",
                    serde_json::Value::Array(details.dependencies)
                ));
            }
            if !details.conflicts.is_empty() {
                text.push_str(&format!(" Conflicts with {}", details.conflicts.join(", ")));
            }
            return Ok(ResultView::Inspect(text, info.digest));
        }
        Action::Move(previous, i, to) => {
            if refresh()? != previous {
                return Err(
                    "The profile changed. Refresh the list before moving a package.".into(),
                );
            }
            let files = previous.reordered(root, i, to)?;
            let mut args = vec!["activate", folder, profile];
            args.extend(files.iter().map(String::as_str));
            status(&args)?
        }
    };
    Ok(ResultView::Status(result))
}

#[derive(Default)]
pub(super) struct Panel {
    browse: browse::Browse,
    pub(super) job: Option<Receiver<Result<ResultView, String>>>,
    status: Option<Status>,
    error: Option<String>,
    pub(super) inspection: String,
    reviewed: String,
    disable: String,
}

// The bundled faces lack arrow glyphs. Draw the same triangle on every host.
fn move_button(ui: &mut Ui, up: bool, enabled: bool) -> bool {
    let button = ui
        .add_enabled_ui(enabled, |ui| {
            ui.spacing_mut().button_padding = vec2(0., 0.);
            ui.spacing_mut().interact_size = vec2(28., 22.);
            ui.add_sized([28., 22.], egui::Button::new(""))
        })
        .inner;
    let center = button.rect.center();
    let dy = if up { 3. } else { -3. };
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            center + vec2(-5., dy),
            center + vec2(5., dy),
            center - vec2(0., dy),
        ],
        if button.enabled() {
            TEXT
        } else {
            MUTED.gamma_multiply(0.5)
        },
        egui::Stroke::NONE,
    ));
    button
        .on_hover_text(if up { "Move up" } else { "Move down" })
        .clicked()
}

impl Pages {
    pub(super) fn profile_name(&self) -> String {
        std::env::var("MERCS_ADDONS_PROFILE")
            .unwrap_or_else(|_| self.machine.addons_profile.clone())
    }
    pub(super) fn safe_mode(&self) -> bool {
        self.machine.safe || std::env::var_os("MERCS_ADDONS_SAFE").is_some_and(|s| s == "1")
    }
    fn query_packages(&mut self, action: Action) {
        if self.addons.job.is_some() {
            return;
        }
        let install = self.install.clone();
        let profile = self.profile_name();
        self.addons.error = None;
        self.addons.inspection.clear();
        self.addons.job = Some(background(move || {
            execute(&install, &runtime::addons_root()?, &profile, action)
        }));
    }
    pub(super) fn check_join(&mut self) -> bool {
        if self.safe_mode() {
            return false;
        }
        self.query_packages(Action::Join);
        true
    }
    pub(super) fn poll_packages(&mut self) -> bool {
        let Some(job) = &self.addons.job else {
            return false;
        };
        let result = match job.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err("ADDONS check stopped. Refresh the profile.".into()),
        };
        self.addons.job = None;
        match result {
            Ok(ResultView::Join) => {
                if self.page == Page::Network && !self.quit {
                    self.play("checked-join");
                }
            }
            Ok(ResultView::Inspect(info, digest)) => {
                self.addons.inspection = info;
                self.addons.reviewed = digest;
            }
            Ok(ResultView::Status(status)) => self.addons.status = Some(status),
            Err(e) => {
                self.page = Page::Addons;
                self.addons.error = Some(e);
                self.addons.status = None;
            }
        }
        true
    }
    pub(super) fn addons(&mut self, ui: &mut Ui) {
        ui.set_max_width(ui.available_width().min(820.));
        let Ok(root) = runtime::addons_root() else {
            ui.colored_label(BAD, "Choose an absolute ADDONS folder.");
            return;
        };
        let profile = self.profile_name();
        if self.addons.status.is_none()
            && self.addons.error.is_none()
            && self.addons.job.is_none()
            && ui.is_enabled()
        {
            self.query_packages(Action::Refresh);
        }
        let mut action = None;
        if self.addons.error.is_none()
            && self
                .addons
                .browse
                .show(ui, self.addons.status.as_ref(), &mut action)
        {
            if let Some(action) = action {
                self.query_packages(action);
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(caption("PROFILE", 13., 0.14).color(DIM));
            ui.monospace(&profile);
            let refresh = ui.button(text("REFRESH", 14.));
            entry_focus(&refresh);
            if refresh.clicked() {
                action = Some(Action::Refresh);
            }
            if ui.button(text("RESTORE PREVIOUS", 14.)).clicked() {
                action = Some(Action::Restore);
            }
            if ui
                .add_enabled(root.is_dir(), egui::Button::new(text("OPEN FOLDER", 14.)))
                .clicked()
            {
                self.notice = open_folder(&root).err().unwrap_or_default();
            }
        });
        let mut safe = self.safe_mode();
        let forced = std::env::var_os("MERCS_ADDONS_SAFE").is_some_and(|v| v == "1");
        if ui
            .add_enabled(
                !forced,
                egui::Checkbox::new(&mut safe, "Start without ADDONS"),
            )
            .changed()
        {
            self.save(Machine {
                safe,
                ..self.machine.clone()
            });
        }
        if safe {
            let reason = if forced {
                "MERCS_ADDONS_SAFE is active. The profile below is bypassed."
            } else {
                "Safe mode bypasses this profile at the next start. Your packages stay installed."
            };
            ui.colored_label(AMBER, reason);
        }
        if self.addons.job.is_some() {
            ui.label("Checking packages…");
        }
        if let Some(error) = &self.addons.error {
            ui.colored_label(BAD, error);
            ui.label(
                "Restore the previous profile, replace a missing package or start without ADDONS.",
            );
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.addons.disable).hint_text("Package ID"),
                );
                if ui.button("DISABLE").clicked() {
                    action = Some(Action::Disable(self.addons.disable.trim().into()));
                }
            });
        }
        if let Some(status) = &self.addons.status {
            if status.packages.is_empty() {
                ui.add_space(16.);
                ui.label("No ADDONS enabled. Choose a folder or ZIP below.");
            } else {
                egui::Frame::new().fill(AMBER.gamma_multiply(0.08)).stroke((1., AMBER.gamma_multiply(0.4)))
                    .corner_radius(6.).inner_margin(12.).show(ui,|ui|{
                        ui.set_min_width(ui.available_width());
                        ui.label("Use the same match packages in the same order as the host. Changes apply at the next start.");
                    });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Load order   ·   dependencies first")
                            .color(MUTED)
                            .monospace(),
                    );
                    if !status.summary.is_empty() {
                        ui.monospace(format!("Match digest  {}", middle(&status.digest, 20)))
                            .on_hover_text(&status.digest);
                    }
                });
                for (index, p) in status.packages.iter().enumerate() {
                    ui.separator();
                    ui.push_id(&p.id, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_min_height(66.);
                            ui.monospace(format!("{:02}", index + 1));
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.;
                                for (up, to) in
                                    [(true, index.checked_sub(1)), (false, Some(index + 1))]
                                {
                                    let target = to.filter(|to| *to < status.packages.len());
                                    if move_button(ui, up, target.is_some())
                                        && let Some(to) = target
                                    {
                                        action = Some(Action::Move(status.clone(), index, to));
                                    }
                                }
                            });
                            let details = (ui.available_width() - 106.).max(120.);
                            ui.allocate_ui_with_layout(
                                vec2(details, 52.),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_min_width(details);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(text(&p.id, 18.));
                                        ui.monospace(&p.version);
                                    });
                                    ui.label(
                                        caption(
                                            if status.required(p) {
                                                "MATCH REQUIRED"
                                            } else {
                                                "TITLE ONLY"
                                            },
                                            13.,
                                            0.1,
                                        )
                                        .color(DIM),
                                    );
                                },
                            );
                            let button = ui.button(text("DISABLE", 14.));
                            if button.clicked() {
                                action = Some(Action::Disable(p.id.clone()));
                            }
                            if button.has_focus()
                                && let Some(to) = ui.input(|i| {
                                    let up = i.key_pressed(egui::Key::ArrowUp);
                                    let down = i.key_pressed(egui::Key::ArrowDown);
                                    if i.modifiers.alt && up {
                                        index.checked_sub(1)
                                    } else if i.modifiers.alt
                                        && down
                                        && index + 1 < status.packages.len()
                                    {
                                        Some(index + 1)
                                    } else {
                                        None
                                    }
                                })
                            {
                                action = Some(Action::Move(status.clone(), index, to));
                            }
                        });
                    });
                }
            }
        }
        ui.add_space(12.);
        ui.separator();
        ui.label(caption("ADD A PACKAGE", 13., 0.14).color(DIM));
        ui.monospace(middle(&root.display().to_string(), 74))
            .on_hover_text(root.display().to_string());
        ui.horizontal(|ui| {
            if ui
                .add(setup::field(
                    &mut self.source,
                    "Drop a folder or ZIP here",
                    (ui.available_width() - 310.).max(80.),
                ))
                .changed()
            {
                self.addons.inspection.clear();
            }
            if ui.add(setup::secondary("Choose ZIP", 115.)).clicked() {
                self.dialog = Some((
                    Page::Addons,
                    folder_dialog::choose_zip(self.owner, Some(Path::new(&self.source))),
                ));
            }
            if ui.add(setup::secondary("Choose folder", 145.)).clicked() {
                self.browse(&self.source.clone());
            }
        });
        ui.horizontal_wrapped(|ui| {
            let source = self.source.trim();
            if ui
                .add_enabled(!source.is_empty(), egui::Button::new(text("INSPECT", 15.)))
                .clicked()
            {
                action = Some(Action::Inspect(source.into()));
            }
            if ui
                .add_enabled(
                    !source.is_empty() && !self.addons.inspection.is_empty(),
                    egui::Button::new(text("INSTALL & ENABLE", 15.)),
                )
                .clicked()
            {
                action = Some(Action::Enable(source.into(), self.addons.reviewed.clone()));
            }
            ui.label(&self.addons.inspection);
        });
        if let Some(action) = action {
            self.query_packages(action);
        }
    }
}

#[cfg(test)]
impl Panel {
    pub(super) fn fixture(&mut self) {
        self.status = Some(Status {
            packages: vec![],
            digest: "0".repeat(64),
            summary: String::new(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn required_status_uses_complete_resolved_id_and_version() {
        let mut p = Package {
            id: "studio.tint".into(),
            version: "1.0.0".into(),
            digest: "ab".repeat(32),
        };
        let mut s = Status {
            packages: vec![p.clone()],
            digest: String::new(),
            summary: "studio.tint.extra@1.0.0,studio.map@1.0.0".into(),
        };
        assert!(!s.required(&p));
        s.summary.push_str(",studio.tint@1.0.0");
        assert!(s.required(&p));
        p.version = "1.0.1".into();
        assert!(!s.required(&p));
    }
    #[test]
    fn moving_a_row_only_uses_neighbouring_pinned_archives() {
        let mut s = Status {
            packages: vec![],
            digest: String::new(),
            summary: String::new(),
        };
        for id in ["a", "b", "c"] {
            s.packages.push(Package {
                id: id.into(),
                version: "1.0.0".into(),
                digest: id.repeat(64),
            });
        }
        let folder = Path::new("private");
        assert!(
            s.reordered(folder, 0, 1).unwrap()[0].ends_with(&format!("{}.zip", "b".repeat(64)))
        );
        assert!(s.reordered(folder, 0, 2).is_err());
        s.packages[0].digest = "../escape".into();
        assert!(s.reordered(folder, 1, 2).is_err());
    }
}
