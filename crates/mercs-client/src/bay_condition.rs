use super::*;
use mercs_shell::shell::{SectionCondition, SectionLine};

fn tint(condition: SectionCondition) -> theme::Colour {
    match condition {
        SectionCondition::Intact => palette::MONEY_POS,
        SectionCondition::Damaged => palette::AMBER,
        SectionCondition::Critical => palette::DANGER,
        SectionCondition::Destroyed => palette::EQUIPMENT,
    }
}

fn name(condition: SectionCondition) -> &'static str {
    match condition {
        SectionCondition::Intact => "Intact",
        SectionCondition::Damaged => "Damaged",
        SectionCondition::Critical => "Critical",
        SectionCondition::Destroyed => "Destroyed",
    }
}

/// The legend's four words and tints, in the legend's order.
pub(super) fn legend_words() -> [(&'static str, theme::Colour); 4] {
    [
        SectionCondition::Intact,
        SectionCondition::Damaged,
        SectionCondition::Critical,
        SectionCondition::Destroyed,
    ]
    .map(|state| (name(state), tint(state)))
}

/// A section's condition word and tint, the diagram's own.
pub(super) fn named(section: &SectionLine) -> (&'static str, theme::Colour) {
    let state = section.condition();
    (name(state), tint(state))
}

// Code-native vector paths, inspired by the original HUD silhouette. Coordinates
// use a 100 x 112 view box. Left-side anatomy is on the viewer's right.
// Keeping these as paths gives the UI tessellator smooth edges at every scale.
struct Region {
    section: usize,
    mirror: bool,
    outline: &'static [[f32; 2]],
    details: &'static [&'static [[f32; 2]]],
}
const HEAD: &[[f32; 2]] = &[[46., 16.], [50., 12.], [54., 16.], [50., 22.]];
const TORSO: &[[f32; 2]] = &[
    [43., 12.],
    [57., 12.],
    [66., 25.],
    [61., 36.],
    [56., 38.],
    [58., 43.],
    [54., 50.],
    [46., 50.],
    [42., 43.],
    [44., 38.],
    [39., 36.],
    [34., 25.],
];
const SIDE: &[[f32; 2]] = &[
    [58., 10.],
    [61., 2.],
    [65., 6.],
    [67., 15.],
    [74., 27.],
    [68., 45.],
    [61., 49.],
    [59., 44.],
    [63., 38.],
    [70., 26.],
];
const ARM: &[[f32; 2]] = &[
    [77., 10.],
    [82., 10.],
    [90., 20.],
    [96., 38.],
    [98., 43.],
    [94., 49.],
    [89., 56.],
    [84., 56.],
    [78., 49.],
    [78., 44.],
    [84., 39.],
    [78., 33.],
    [72., 19.],
];
const LEG: &[[f32; 2]] = &[
    [72., 47.],
    [77., 64.],
    [81., 75.],
    [83., 91.],
    [96., 99.],
    [98., 103.],
    [95., 106.],
    [66., 106.],
    [59., 102.],
    [54., 93.],
    [53., 74.],
    [58., 67.],
    [60., 52.],
    [66., 51.],
];
const REGIONS: &[Region] = &[
    Region {
        section: 0,
        mirror: false,
        outline: HEAD,
        details: &[],
    },
    Region {
        section: 2,
        mirror: false,
        outline: TORSO,
        details: &[&[[39., 28.], [44., 33.], [50., 31.], [56., 33.], [61., 28.]]],
    },
    Region {
        section: 1,
        mirror: false,
        outline: SIDE,
        details: &[],
    },
    Region {
        section: 3,
        mirror: true,
        outline: SIDE,
        details: &[],
    },
    Region {
        section: 4,
        mirror: false,
        outline: ARM,
        details: &[
            &[[84., 39.], [90., 44.], [98., 43.]],
            &[[78., 44.], [88., 50.], [94., 49.]],
        ],
    },
    Region {
        section: 5,
        mirror: true,
        outline: ARM,
        details: &[
            &[[84., 39.], [90., 44.], [98., 43.]],
            &[[78., 44.], [88., 50.], [94., 49.]],
        ],
    },
    Region {
        section: 6,
        mirror: false,
        outline: LEG,
        details: &[
            &[[58., 67.], [72., 70.], [77., 68.]],
            &[[54., 93.], [62., 91.], [69., 100.], [75., 100.], [83., 91.]],
        ],
    },
    Region {
        section: 7,
        mirror: true,
        outline: LEG,
        details: &[
            &[[58., 67.], [72., 70.], [77., 68.]],
            &[[54., 93.], [62., 91.], [69., 100.], [75., 100.], [83., 91.]],
        ],
    },
];

impl Region {
    fn contains(&self, mut point: egui::Pos2) -> bool {
        if self.mirror {
            point.x = 100. - point.x;
        }
        let mut inside = false;
        let mut previous = self.outline[self.outline.len() - 1];
        for &current in self.outline {
            if (current[1] > point.y) != (previous[1] > point.y)
                && point.x
                    < (previous[0] - current[0]) * (point.y - current[1])
                        / (previous[1] - current[1])
                        + current[0]
            {
                inside = !inside;
            }
            previous = current;
        }
        inside
    }
}

pub(super) fn draw(ui: &mut Ui, sections: &[SectionLine]) {
    let scale = (ui.available_width() / 100.).min(156. / 112.);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(100., 112.) * scale, egui::Sense::hover());
    let hover = response.hover_pos().map(|point| {
        let local = (point - rect.min) / scale;
        egui::pos2(local.x, local.y)
    });
    // Head precedes the surrounding centre-torso outline in hit testing.
    let selected = hover
        .and_then(|point| REGIONS.iter().find(|region| region.contains(point)))
        .map(|region| region.section);
    for region in REGIONS {
        let state = sections
            .get(region.section)
            .map_or(SectionCondition::Destroyed, SectionLine::condition);
        let color = colour(tint(state));
        let points = |path: &[[f32; 2]]| -> Vec<egui::Pos2> {
            path.iter()
                .map(|&[x, y]| {
                    rect.min + egui::vec2(if region.mirror { 100. - x } else { x }, y) * scale
                })
                .collect()
        };
        ui.painter().add(egui::Shape::closed_line(
            points(region.outline),
            egui::Stroke::new(
                if selected == Some(region.section) {
                    2.0
                } else {
                    1.35
                },
                color,
            ),
        ));
        for detail in region.details {
            ui.painter().add(egui::Shape::line(
                points(detail),
                egui::Stroke::new(0.9, color),
            ));
        }
    }
    // **The pad's way in**: the diagram takes the focus, and says every
    // section's figures while it has it, as a hover says one section's.
    let every = sections
        .iter()
        .map(|section| {
            let mut line = format!(
                "{}: {} · front {} / {}",
                section.name,
                name(section.condition()),
                section.front_armor,
                section.front_armor_max
            );
            if section.rear_armor_max > 0 {
                line += &format!(" · rear {} / {}", section.rear_armor, section.rear_armor_max);
            }
            line + &format!(" · structure {} / {}", section.internal, section.internal_max)
        })
        .collect::<Vec<_>>()
        .join("\n");
    ui::explain_on_focus(ui, &response, &every);
    if let Some(section) = selected.and_then(|index| sections.get(index)) {
        response.on_hover_ui(|ui| {
            body(
                ui,
                &format!("{}: {}", section.name, name(section.condition())),
            );
            muted(
                ui,
                &format!(
                    "Front armour: {} / {}",
                    section.front_armor, section.front_armor_max
                ),
            );
            if section.rear_armor_max > 0 {
                muted(
                    ui,
                    &format!(
                        "Rear armour: {} / {}",
                        section.rear_armor, section.rear_armor_max
                    ),
                );
            }
            muted(
                ui,
                &format!("Structure: {} / {}", section.internal, section.internal_max),
            );
        });
    }
}

pub(super) fn legend(ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        for state in [
            SectionCondition::Intact,
            SectionCondition::Damaged,
            SectionCondition::Critical,
            SectionCondition::Destroyed,
        ] {
            label(ui, &type_ramp::FOOTNOTE, tint(state), name(state));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_doll_hover_regions_follow_anatomical_sides() {
        // Hovering anywhere inside a body region works, including between its
        // outlines. The head wins over the surrounding centre-torso contour.
        for (point, section) in [
            ([50., 16.], 0),
            ([50., 43.], 2),
            ([68., 30.], 1),
            ([32., 30.], 3),
            ([87., 25.], 4),
            ([13., 25.], 5),
            ([70., 82.], 6),
            ([30., 82.], 7),
        ] {
            let region = REGIONS
                .iter()
                .find(|r| r.contains(egui::pos2(point[0], point[1])));
            assert_eq!(region.map(|r| r.section), Some(section));
        }
        assert!(!REGIONS.iter().any(|r| r.contains(egui::pos2(1., 1.))));
    }
}
