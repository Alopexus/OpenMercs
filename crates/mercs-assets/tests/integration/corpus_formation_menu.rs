//! **What the Command Computer's six formation names actually select.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-assets --test integration corpus_formation_menu:: -- --ignored --nocapture
//! ```
//!
//! **The menu writes a position, not a name.** *Change Formation*'s six rows
//! carry the indices `0..=5` at their action records' `+0x0C`
//! (`0x100897E8` and the five after it, `0x28` apart), and the runtime copies
//! template *index* out of the load-order table at `0x1024E7C0`. So the labels
//! are correct only where a closure loads the six standard templates first, and
//! **which templates load is a property of the closure rather than of the
//! archive**.
//!
//! That makes the mapping a corpus question, and this is the answer. It is also
//! the reason the entry sat listed-and-refused for several sessions: the
//! documented open item was "which `FTBL` templates the seven names select", and
//! the honest answer is *whichever six loaded first, which is not always the
//! ones the labels name*.

use mercs_assets::mission_runtime as assembly;

/// The six the submenu at `0x100899C8` lists, in its own order.
const MENU: [&str; 6] = [
    "echelonl",
    "echelonr",
    "lineabreast",
    "lineastern",
    "vform",
    "wedge",
];

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).expect("archive readable")
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_menus_six_names_are_positional_and_eleven_scenes_shift_them() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes: Vec<String> = resources
        .keys()
        .filter(|name| name.len() == 8 && name.ends_with("scn1"))
        .cloned()
        .collect();
    assert!(
        scenes.len() > 70,
        "the archive should hold seventy-odd scenes, found {}",
        scenes.len()
    );

    let (mut aligned, mut shifted, mut without) = (0usize, 0usize, 0usize);
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let loaded: Vec<&str> = groups
            .templates
            .iter()
            .map(|table| table.name.as_str())
            .collect();
        if loaded.len() < MENU.len() {
            without += 1;
            println!("  {scene}: only {} templates loaded", loaded.len());
            continue;
        }
        if loaded[..MENU.len()] == MENU {
            aligned += 1;
        } else {
            shifted += 1;
            let ahead = loaded
                .iter()
                .position(|name| *name == MENU[0])
                .unwrap_or(loaded.len());
            println!(
                "  {scene}: {ahead} template(s) ahead of the menu's first — {:?}",
                &loaded[..ahead.min(loaded.len())]
            );
        }
    }
    println!(
        "{} scenes: {aligned} aligned, {shifted} shifted, {without} without",
        scenes.len()
    );

    // **The labels are right far more often than not**, which is why the
    // positional indexing was never noticed.
    assert_eq!(
        aligned, 66,
        "scenes whose first six templates are the menu's"
    );
    // **And wrong often enough to matter.** On these the original's own menu
    // applies a template its label does not name: `lut4scn1` and `wol3scn1` are
    // shifted by `elm`, four scenes by `sline`, `gra3scn1` by `spread`,
    // `mcc3scn1` and `mcc6scn1` by `platoon`, `rev1scn1` by `group1form`, and
    // `mcc2scn1` by four at once.
    assert_eq!(
        shifted, 11,
        "scenes whose table is shifted under the labels"
    );
    // **And one scene has nothing to choose from at all.**
    assert_eq!(
        without, 1,
        "scenes loading fewer templates than the menu names"
    );
}
