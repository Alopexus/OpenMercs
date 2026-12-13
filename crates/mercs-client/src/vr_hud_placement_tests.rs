//! B7's placement: the approved placement compiled in is the owner's file,
//! its leans read in the client's conventions, and the lever's file is read
//! or refused as it says. B8: the approved one is the closer file he flew,
//! and the 2026-10-14 one stays compiled in as the control.

use super::*;

/// The owner's approved file (B8, the closer placement he flew), as
/// committed.
const APPROVED_FILE: &str = include_str!("../../../docs/wave5/vr-hud-placement-closer.json");

/// His first approved file (2026-10-14, B7), as committed: the control.
const FINAL_FILE: &str = include_str!("../../../docs/wave5/vr-hud-placement-final.json");

/// **The approved placement is the owner's file, and the control his first
/// one**: each parsed is [`APPROVED`] and [`FINAL`] exactly; its derived
/// numbers (each lean's degrees from facing, its normal's turn right and up
/// and its roll) read back from the axes through `vr_hud_lean::Lean`'s own
/// conventions within the file's rounding (so the tool and the client mean
/// the same axes); its stand-in sizes are [`TOOL_SIZES_PX`] and
/// [`FINAL_TOOL_SIZES_PX`]; and the compass stands at 20, the setting's
/// default.
#[test]
fn the_approved_placement_is_the_owners_file() {
    for (file, placement, sizes) in [
        (APPROVED_FILE, APPROVED, TOOL_SIZES_PX),
        (FINAL_FILE, FINAL, FINAL_TOOL_SIZES_PX),
    ] {
        is_the_file(file, placement, sizes);
    }
    assert_ne!(APPROVED, FINAL);
}

fn is_the_file(file: &str, placement: HudPlacement, tool_sizes: [(Element, [f32; 2]); 6]) {
    let parsed = parse(file).expect("the approved file reads");
    assert_eq!(parsed, placement);
    let value: serde_json::Value = serde_json::from_str(file).unwrap();
    assert_eq!(value["format"], FORMAT);
    assert_eq!(value["hud_width_degrees"], 55);
    let panels = value["panels"].as_object().unwrap();
    #[allow(clippy::cast_possible_truncation)]
    let number = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
    for (name, element) in [
        ("compass", Element::Compass),
        ("weapons", Element::Weapons),
        ("lance", Element::Lance),
        ("target", Element::Target),
        ("own", Element::Own),
        ("console", Element::Console),
    ] {
        let file = &panels[name];
        let panel = placement.panel(element).unwrap();
        assert_eq!(panel.yaw, number(&file["yaw_deg"]), "{name}");
        assert_eq!(panel.pitch, number(&file["pitch_deg"]), "{name}");
        match (panel.lean, &file["lean"]) {
            (None, serde_json::Value::Null) => {}
            (Some(lean), derived) => {
                let [right, up, roll] = lean.angles();
                for (ours, theirs) in [
                    (lean.degrees(), &derived["degrees_from_facing"]),
                    (right, &derived["normal_right_deg"]),
                    (up, &derived["normal_up_deg"]),
                    (roll, &derived["roll_deg"]),
                ] {
                    assert!(
                        (ours - number(theirs)).abs() < 0.05,
                        "{name}: {ours} against the file's {theirs}"
                    );
                }
                println!(
                    "b7 placement: {name:<8} {:?} at {:+6.2} yaw {:+6.2} pitch, {:5.2} degrees from facing (normal {right:+6.2} right {up:+6.2} up, roll {roll:+5.2})",
                    panel.lock,
                    panel.yaw,
                    panel.pitch,
                    lean.degrees()
                );
            }
            other => panic!("{name}: {other:?}"),
        }
    }
    let sizes = &value["tool_sizes_px"];
    for (element, [w, h]) in tool_sizes {
        let name = format!("{element:?}").to_ascii_lowercase();
        assert_eq!(number(&sizes[&name][0]), w, "{name}");
        assert_eq!(number(&sizes[&name][1]), h, "{name}");
    }
    assert_eq!(
        placement.compass.pitch,
        f32::from(crate::vr_hud_place::DEFAULT_COMPASS_PITCH)
    );
}

/// **The named placements**: `closer` (or `approved`) is the approved one
/// and `final` the 2026-10-14 control, both compiled in, in any case, with
/// nothing read and nothing said; each says where it came from.
#[test]
fn the_named_placements_read_without_a_file() {
    let nothing = |_: &str| -> std::io::Result<String> { panic!("no file is read") };
    for word in ["closer", " Approved "] {
        let (in_force, warning) = resolve(Some(word), nothing);
        assert_eq!(
            (in_force.placement, in_force.source),
            (APPROVED, Source::Approved)
        );
        assert!(warning.is_none());
    }
    let (in_force, warning) = resolve(Some("FINAL"), nothing);
    assert_eq!(
        (in_force.placement, &in_force.source),
        (FINAL, &Source::Final)
    );
    assert!(warning.is_none());
    assert!(in_force.says().contains("vr-hud-placement-final.json"));
    let (approved, _) = resolve(None, nothing);
    assert!(approved.says().contains("vr-hud-placement-closer.json"));
}

/// **The lever**: unset or empty, the approved placement and nothing said;
/// a file that reads is in force and named; a file naming `weapons_active`
/// and `weapons_quiet` takes the Quiet one; a file that cannot be read, is
/// not JSON, names another format, lacks a panel, puts a number out of
/// bounds or gives a lean that is not a turn is said and the approved one
/// stays.
#[test]
fn the_lever_reads_a_placement_file_or_keeps_the_approved_one() {
    let files = |text: String| move |_: &str| -> std::io::Result<String> { Ok(text.clone()) };
    for word in [None, Some(""), Some("  ")] {
        let (in_force, warning) = resolve(word, files(String::new()));
        assert_eq!(in_force.source, Source::Approved);
        assert_eq!(in_force.placement, APPROVED);
        assert!(warning.is_none());
        assert!(in_force.says().contains("approved"));
    }
    // A moved weapons table reads and is named.
    let moved = FINAL_FILE.replacen("\"yaw_deg\": 21,", "\"yaw_deg\": 23.5,", 1);
    assert_ne!(moved, FINAL_FILE);
    let (in_force, warning) = resolve(Some("C:/placer/export.json"), files(moved));
    assert!(warning.is_none(), "{warning:?}");
    assert_eq!(
        in_force.source,
        Source::File("C:/placer/export.json".into())
    );
    assert_eq!(in_force.placement.weapons.yaw, 23.5);
    assert!(in_force.says().contains("C:/placer/export.json"));
    // The tool's export with both tables takes the Quiet one.
    let both = FINAL_FILE.replacen(
        "\"weapons\": {",
        "\"weapons_active\": { \"lock\": \"horizon\", \"yaw_deg\": 13.5, \"pitch_deg\": 18, \"distance_m\": 10, \"size\": 1, \"lean\": null },\n  \"weapons_quiet\": {",
        1,
    );
    let (in_force, warning) = resolve(Some("both.json"), files(both));
    assert!(warning.is_none(), "{warning:?}");
    assert_eq!(in_force.placement, FINAL);
    // Refused, said, and the approved one stays.
    let refused = [
        ("not json".to_owned(), "does not read as JSON"),
        (
            FINAL_FILE.replace(FORMAT, "vr-hud-placement/2"),
            "not vr-hud-placement/1",
        ),
        (
            FINAL_FILE.replacen("\"own\":", "\"own_mech\":", 1),
            "has no own panel",
        ),
        (
            FINAL_FILE.replacen("\"distance_m\": 10", "\"distance_m\": 40", 1),
            "distance_m 40 is outside",
        ),
        (
            FINAL_FILE.replacen("\"lock\": \"cockpit\"", "\"lock\": \"visor\"", 1),
            "has no lock",
        ),
        (
            FINAL_FILE.replacen("[0.9397, 0.117, -0.3214]", "[0.5, 0.117, -0.3214]", 1),
            "is not a turn",
        ),
    ];
    for (text, why) in refused {
        let (in_force, warning) = resolve(Some("bad.json"), files(text));
        assert_eq!(in_force.source, Source::Approved);
        assert_eq!(in_force.placement, APPROVED);
        let warning = warning.expect("said");
        assert!(
            warning.contains(why) && warning.contains(PLACEMENT_ENV),
            "{why}: {warning}"
        );
    }
    let (in_force, warning) = resolve(Some("missing.json"), |_| {
        Err(std::io::Error::new(std::io::ErrorKind::NotFound, "gone"))
    });
    assert_eq!(in_force.source, Source::Approved);
    assert!(warning.unwrap().contains("cannot be read"));
}
