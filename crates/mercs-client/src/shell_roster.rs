//! Bounded roster submissions; no ownership or assignment mutation in rendering.
use crate::{hangar::MechPreview, shell_environment::active};
use mercs_shell::{Archive, Screen, Shell, shell::BayList};
use std::sync::Arc;

#[derive(Clone)]
pub struct Actor {
    pub identity: i32,
    pub stand: usize,
    pub model: Arc<MechPreview>,
    pub wear: [u8; 8],
}
#[derive(Clone, Default)]
pub struct Roster {
    pub actors: Vec<Actor>,
    pub focus: Option<i32>,
    pub overview: bool,
}
pub fn publish(ctx: &egui::Context, shell: &Shell, archive: &Archive) {
    // `active` already means a room that stands its roster in itself, which is
    // the MechBay -- reached only by these three screens -- and the Dropship,
    // where the company is aboard whatever screen is open and the owner asked
    // to see it from the room's own camera as well as from the forward pan.
    if !active(ctx) {
        return;
    }
    let bay = shell.bay_roster(archive);
    let market = shell.screen == Screen::Hangar && shell.selection.bay == BayList::ForSale;
    let crest = crate::crest::from_context(ctx);
    let mut actors = Vec::new();
    for occupant in &bay.occupants {
        // Market uses the inspection stand, never an assigned stand.
        if market && occupant.stand == 3 {
            continue;
        }
        let Some(identity) = occupant.mech.identity else {
            continue;
        };
        let chassis = crate::campaign::chassis_of(
            archive.bytes(),
            &occupant.mech.chassis_key,
            &occupant.mech.designation,
        );
        let worn = crate::remake::worn(ctx, Some(identity));
        let key = egui::Id::new((
            "roster-model",
            &chassis,
            crest.as_ref().map(|c| c.fingerprint()),
            &worn,
        ));
        let model = ctx
            .data(|d| d.get_temp::<Arc<MechPreview>>(key))
            .or_else(|| {
                MechPreview::build(archive.bytes(), &chassis).map(|mut m| {
                    if let Some((scheme, number, visor)) = &worn {
                        m.wear(
                            archive.bytes(),
                            &chassis,
                            scheme.clone(),
                            *number,
                            visor.clone(),
                        );
                    }
                    if let Some(c) = &crest {
                        m.apply_insignia(
                            archive.bytes(),
                            &chassis,
                            crate::crest::texture(c),
                            crate::crest::bind,
                        );
                    }
                    let model = Arc::new(m);
                    ctx.data_mut(|d| d.insert_temp(key, model.clone()));
                    model
                })
            });
        if let Some(model) = model {
            actors.push(Actor {
                identity,
                stand: occupant.stand,
                model,
                wear: std::array::from_fn(|i| {
                    occupant
                        .mech
                        .sections
                        .get(i)
                        .map_or(0, mercs_shell::shell::SectionLine::wear)
                }),
            });
        }
    }
    let overview = !market
        && shell.screen == Screen::Hangar
        && ctx
            .data(|d| d.get_temp::<bool>(egui::Id::new("bay-overview")))
            .unwrap_or(false);
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new("shell-world-roster"),
            Roster {
                actors,
                focus: if market { None } else { bay.selected },
                overview,
            },
        )
    });
}

pub fn controls(ui: &mut egui::Ui, shell: &mut Shell, archive: &Archive) {
    if !active(ui.ctx()) || shell.selection.bay != BayList::Owned {
        return;
    }
    let roster = shell.bay_roster(archive);
    let key = egui::Id::new("bay-overview");
    let mut overview = ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    ui.checkbox(&mut overview, "Bay overview");
    ui.ctx().data_mut(|d| d.insert_temp(key, overview));
    ui.label(format!(
        "{} assigned / crew page {} of {}",
        roster.assigned,
        roster.page + 1,
        roster.pages
    ));
    ui.horizontal(|ui| {
        for (i, id) in &roster.page_focus {
            if ui
                .selectable_label(roster.page == *i, format!("CREW {}", i + 1))
                .clicked()
            {
                shell.focus_owned_mech(*id);
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(format!("{} unassigned", roster.unassigned.len()));
        if !roster.unassigned.is_empty() && ui.button("NEXT UNASSIGNED").clicked() {
            let i = roster
                .unassigned
                .iter()
                .position(|id| Some(*id) == roster.selected)
                .map_or(0, |i| (i + 1) % roster.unassigned.len());
            shell.focus_owned_mech(roster.unassigned[i]);
        }
    });
}

pub fn overview(ctx: &egui::Context) -> bool {
    active(ctx)
        && ctx
            .data(|d| d.get_temp::<bool>(egui::Id::new("bay-overview")))
            .unwrap_or(false)
}

pub fn draw_overview(ctx: &egui::Context, shell: &mut Shell, archive: &Archive) {
    egui::TopBottomPanel::bottom("roster-overview-footer")
        .frame(
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(205))
                .inner_margin(16),
        )
        .exact_height(64.)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label("ASSIGNED BAY / Select a Mech to inspect it");
                if ui.button("INSPECT SELECTED").clicked() {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("bay-overview"), false));
                }
            });
        });
    egui::SidePanel::left("roster-overview-list")
        .frame(
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(205))
                .inner_margin(16),
        )
        .exact_width(360.)
        .resizable(false)
        .show(ctx, |ui| {
            ui.heading("COMPANY MECH BAY");
            controls(ui, shell, archive);
            ui.separator();
            let bay = shell.bay_roster(archive);
            for stand in 0..4 {
                ui.add_space(16.);
                ui.label(match stand {
                    0 => "COMMANDER",
                    3 => "UNASSIGNED INSPECTION",
                    _ => "ASSIGNED CREW",
                });
                if let Some(a) = bay.occupants.iter().find(|a| a.stand == stand) {
                    if ui
                        .selectable_label(a.mech.identity == bay.selected, &a.mech.display_name)
                        .clicked()
                    {
                        if let Some(id) = a.mech.identity {
                            shell.focus_owned_mech(id);
                        }
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("bay-overview"), false));
                    }
                    if let Some(pilot) = &a.mech.pilot {
                        ui.label(pilot);
                    }
                } else {
                    ui.weak("Empty stand");
                }
            }
        });
    egui::CentralPanel::default().show(ctx, |_| {});
    publish(ctx, shell, archive);
}
