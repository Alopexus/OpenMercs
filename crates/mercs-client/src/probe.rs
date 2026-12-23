//! **Probes: the unflown items, flown by a script** (the twentieth
//! session's, at the owner's request).
//!
//! `mercs-client --probe <name>|all [--scene ...] [--mech ...]` builds the
//! mission the way a flight does, steps the real client with no window and
//! no sound, sets each scenario up, and judges it by the lines the flight
//! log (`MERCS_LOG`, [`crate::runlog`]) writes, so a probe also tests the
//! log a flight is answered from. Each check prints `PASS` or `FAIL`; the
//! process exits non-zero when any fails. `MERCS_PROBE_OUT=<folder>` keeps
//! each probe's log lines there.
//!
//! **What a probe sets up is not what it checks.** A teleport, a section
//! emptied or a blow struck through `MissionRuntime::strike_player` stands
//! in for the flying that would lead there; everything after it is the
//! game's own path.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::damage::BodyLocation;
use mercs_sim::movement::Vector3;

use crate::{Client, audio, build_mission, runlog};

mod actor_box_review;
mod class2_review;
mod debris_rest;
mod debris_review;
mod debris_wide;
mod flyer_fall_review;
mod gait_review;
mod ground_review;
mod helicopter_review;
mod hull_shot;
mod lrm_review;
#[cfg(test)]
mod pops_review;
mod reach_census;
mod recoil_review;
#[cfg(test)]
mod replay_still;
mod river_cooling;
mod river_review;
mod rotor_review;
mod shading_review;
pub(crate) mod staged_fight;
mod static_box_review;
mod target_review;
mod tier_review;
mod tree_break_review;
mod turret_review;
mod vr_box_review;
mod vr_classic_review;
mod water_review;
mod wreck_fire_review;

/// A probe's name and the function that runs it.
type NamedProbe = (&'static str, fn(&mut Probe));

/// The probes, in the order `all` runs them.
const PROBES: [NamedProbe; 18] = [
    ("gate", gate),
    ("landing", landing),
    ("dip", dip),
    ("wall", wall),
    ("ram", ram),
    ("jet-ram", jet_ram),
    ("death", death),
    ("eject", eject),
    ("world", world),
    ("relief-landing", relief_landing),
    ("relief-basin", relief_basin),
    ("relief-slope", relief_slope),
    ("relief-wall", relief_wall),
    ("relief-feet", relief_feet),
    ("dressing", dressing),
    ("sheet-stand", sheet_stand),
    ("sheet-shot", sheet_shot),
    ("sheet-climb", sheet_climb),
];

/// **Probes run only by name**, not by `all`: they write pictures.
const NAMED_ONLY: [NamedProbe; 30] = [
    ("actor-box-review", actor_box_review),
    ("flyer-fall-review", flyer_fall_review),
    ("helicopter-review", helicopter_review),
    ("head-kill-review", head_kill_review),
    ("rotor-review", rotor_review),
    ("class2-review", class2_review),
    ("lrm-review", lrm_review),
    ("wreck-fire-review", wreck_fire_review),
    ("tree-break-review", tree_break_review),
    ("debris-review", debris_review),
    ("turret-review", turret_review),
    ("ground-review", ground_review),
    ("river-review", river_review),
    ("river-cooling", river_cooling),
    ("hull-shot", hull_shot),
    ("shading-review", shading_review),
    ("static-box-review", static_box_review),
    ("target-review", target_review),
    ("bc7-bake", bc7_bake),
    ("astc-bake", astc_bake),
    ("vr-box-review", vr_box_review),
    ("vr-classic-review", vr_classic_review),
    ("input-census", input_census),
    ("gait-review", gait_review),
    ("tier-review", tier_review),
    ("sheet-bore", sheet_bore),
    ("water-review", water_review),
    ("sheet-jump", sheet_jump),
    ("sheet-ai", sheet_ai),
    ("recoil-review", recoil_review),
];

/// **`--probe input-census`: what the device library sees of every
/// connected device** (PLAN_FLIGHT_DEVICES phase 0), recorded while the
/// player moves each control and written to `input-census.txt`
/// (`MERCS_CENSUS_OUT`, `MERCS_CENSUS_SECONDS`); see [`crate::devices::census`].
/// The mission it builds first is not used.
fn input_census(probe: &mut Probe) {
    match crate::devices::census::run(&mut |line| println!("{line}")) {
        Ok((census, out)) => {
            probe.check(format!("the report is written to {}", out.display()), true);
            probe.check(
                format!("{} devices are found", census.devices.len()),
                !census.devices.is_empty(),
            );
        }
        Err(error) => probe.check(format!("the census runs ({error})"), false),
    }
}

/// **`--probe gait-review`: the gait bench** (`docs/PLAN_MECH_IK.md`, M0):
/// the player's Mech (`--mech`) driven through walk, run, reverse, a turn on
/// the spot and stops, drawn from the side on four grounds with its
/// footholds marked, into `MERCS_RENDER_OUT`. See `probe/gait_review.rs`.
fn gait_review(probe: &mut Probe) {
    let opened = probe.until_gate();
    probe.check("the Mech is running before the program starts", opened);
    let flight = match gait_review::fly(&mut probe.client) {
        Ok(flight) => flight,
        Err(why) => {
            probe.check(format!("the program flew ({why})"), false);
            return;
        }
    };
    let travelled = flight.samples.iter().map(|s| s.s).fold(0.0_f32, f32::max);
    println!(
        "gait review: {} flew {} ticks, {travelled:.0} units forward at most",
        flight.chassis,
        flight.samples.len()
    );
    probe.check(
        format!("the Mech walked forward ({travelled:.0} units)"),
        travelled > 1_000.0,
    );
    let Some(folder) = std::env::var_os("MERCS_RENDER_OUT").map(std::path::PathBuf::from) else {
        probe.check("MERCS_RENDER_OUT names the folder to draw into", false);
        return;
    };
    match gait_review::draw(&probe.client, &flight, &folder) {
        Ok(outcome) => {
            for line in &outcome.lines {
                println!("gait review: {line}");
            }
            for file in &outcome.written {
                println!("gait review: wrote {file}");
            }
            probe.check(
                format!(
                    "the sheet, strips and measurements written ({} files)",
                    outcome.written.len()
                ),
                outcome.written.len() >= 6,
            );
        }
        Err(why) => probe.check(format!("the bench drew ({why})"), false),
    }
}

/// `MERCS_BC7_BAKE_OUT=<folder>`: where `--probe bc7-bake` bakes the
/// scene's BC7 blocks and writes its manifest (P6).
const BC7_BAKE_OUT: &str = "MERCS_BC7_BAKE_OUT";

/// **`--probe bc7-bake <scene>`: the shipped BC7 cache, baked** (P6). The
/// remade textures a flight under the environment's levers makes ready, as
/// the archive's world and as the remade world assets' where they are
/// found, each map baked into [`BC7_BAKE_OUT`] with the client's key and
/// encoder (`resident_world::textures::bake`), and the scene's manifest
/// written to `manifest/<scene>.json` there: each map's recipe, slot,
/// size, key and bytes. No device is opened; a flight reads the folder as
/// its shipped cache (`MERCS_TEXTURE_COMPRESSION_SHIPPED`, or
/// `texture-cache-bc7` beside the executable).
///
/// **The release's folder** (P7): only the maps that traced none of the
/// original's pixels are baked, each packed (`<key>.bc7z`); the traced are
/// keyed and listed, and after each scene the folder is sealed: every
/// scene's traced maps in `traced.json`, which the player's client builds
/// from his own archive, and none of their blocks in the folder.
fn bc7_bake(probe: &mut Probe) {
    bake_blocks(
        probe,
        BC7_BAKE_OUT,
        crate::hardware::compression::Baker::Bc7,
    );
}

/// `MERCS_ASTC_BAKE_OUT=<folder>`: where `--probe astc-bake` bakes the
/// scene's ASTC blocks and writes its manifest (the Android lane's phase D).
const ASTC_BAKE_OUT: &str = "MERCS_ASTC_BAKE_OUT";

/// `MERCS_ASTCENC=<astcenc-avx2.exe>`: the pinned encoder `--probe
/// astc-bake` runs (Arm's, outside the repository).
const ASTCENC: &str = "MERCS_ASTCENC";

/// **`--probe astc-bake <scene>`: the shipped ASTC cache, baked** (phase D,
/// the owner's word of 2026-11-29): `bc7-bake`'s maps, the same plan and the
/// same texels, each encoded by [`ASTCENC`]'s `astcenc` as ASTC 4x4
/// (`hardware::compression::bake_astc`) into [`ASTC_BAKE_OUT`] as
/// `<key>.astcz`, keyed by its recipe under ASTC's domain; the traced maps
/// listed and sealed out as `bc7-bake`'s are. A device that takes ASTC and
/// not BC reads the folder as `texture-cache-astc` (on Android in the app's
/// `files/bundled`).
fn astc_bake(probe: &mut Probe) {
    use crate::hardware::compression::{Astcenc, Baker};
    let encoder = std::env::var_os(ASTCENC)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("{ASTCENC} names astcenc"))
        .and_then(|exe| Astcenc::at(std::path::Path::new(&exe)));
    match encoder {
        Ok(encoder) => {
            println!(
                "astc bake: {} ({}, sha256 {})",
                encoder.version,
                encoder.exe.display(),
                encoder.sha256
            );
            bake_blocks(probe, ASTC_BAKE_OUT, Baker::Astc(&encoder));
        }
        Err(error) => probe.check(format!("the ASTC encoder runs ({error})"), false),
    }
}

/// **A scene's maps baked into the folder `out` names**, as `baker`
/// encodes: [`bc7_bake`]'s and [`astc_bake`]'s body.
fn bake_blocks(probe: &mut Probe, out: &str, baker: crate::hardware::compression::Baker<'_>) {
    use crate::{GROUND_ALBEDO, resident_world};
    let tag = baker.blocks().name().to_ascii_lowercase();
    let Some(dir) = std::env::var_os(out)
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
    else {
        probe.check(format!("{out} names the folder to bake into"), false);
        return;
    };
    // The scene: the argument after the probe's name.
    let arguments: Vec<String> = std::env::args().collect();
    let scene = arguments
        .iter()
        .position(|a| a == "--probe")
        .and_then(|at| arguments.get(at + 2))
        .cloned()
        .unwrap_or_else(|| "scene".to_owned());
    let client = &probe.client;
    let floor = client.ground.face(0.0, 0.0, GROUND_ALBEDO);
    let archive = resident_world::ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
    let remade = client.world_assets.as_ref().map(|assets| {
        resident_world::ResidentWorld::of(&client.world, &client.reach, floor.as_ref())
            .with_assets(&client.world, assets.clone())
    });
    let mut variants = vec![("archive world", &archive)];
    if let Some(remade) = &remade {
        variants.push(("remade world assets", remade));
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let baked = match resident_world::textures::bake::bake(
        &client.world,
        &variants,
        floor.as_ref(),
        &dir,
        threads,
        baker,
    ) {
        Ok(baked) => baked,
        Err(error) => {
            probe.check(format!("the committed recipes parse ({error})"), false);
            return;
        }
    };
    let shipped: Vec<_> = baked.entries.iter().filter(|e| !e.traced).collect();
    let bytes: u64 = shipped.iter().map(|e| e.file_bytes).sum();
    let plain: u64 = shipped.iter().map(|e| e.plain_bytes).sum();
    let encoded = shipped.iter().filter(|e| e.encoded).count();
    let traced: Vec<_> = baked.entries.iter().filter(|e| e.traced).collect();
    for (label, size, kept, drawn) in &baked.variants {
        println!("{tag} bake: {scene}: {label}: {kept} of {drawn} drawn textures at {size}");
    }
    println!(
        "{tag} bake: {scene}: {} maps, {} MiB ({bytes} bytes packed, {plain} plain), {encoded} encoded now and {} already in {}; {} traced from the original, listed and not baked ({} bytes plain); {} the client would not compress",
        shipped.len(),
        bytes >> 20,
        shipped.len() - encoded,
        dir.display(),
        traced.len(),
        traced.iter().map(|e| e.plain_bytes).sum::<u64>(),
        baked.uncompressed,
    );
    let mut manifest = serde_json::json!({
        "scene": scene,
        "variants": baked.variants.iter().map(|(label, size, kept, drawn)| serde_json::json!({
            "world": label, "size": size, "textures": kept, "drawn_with_a_recipe": drawn,
        })).collect::<Vec<_>>(),
        "maps": baked.entries.iter().map(|e| serde_json::json!({
            "recipe": e.recipe, "slot": e.slot, "size": e.size, "key": e.key,
            "bytes": e.file_bytes, "plain_bytes": e.plain_bytes, "encoded_now": e.encoded,
            "traced_from_the_original": e.traced, "shipped": !e.traced,
            "colour": e.colour, "keyed": e.keyed, "original": e.original,
        })).collect::<Vec<_>>(),
        "traced_bytes": traced.iter().map(|e| e.plain_bytes).sum::<u64>(),
        "shipped_bytes": bytes,
        "shipped_plain_bytes": plain,
        "total_bytes": bytes,
        "uncompressed_maps": baked.uncompressed,
        "failed": baked.failed,
    });
    // **The ASTC encoder named** (phase D): its version and SHA-256.
    if let crate::hardware::compression::Baker::Astc(encoder) = baker {
        manifest["encoder"] = serde_json::json!({
            "name": "astcenc", "version": encoder.version, "sha256": encoder.sha256,
            "blocks": "4x4",
            "settings": crate::hardware::compression::ASTC_SETTINGS
                .iter()
                .zip(["colour", "data"])
                .map(|((profile, preset), kind)| serde_json::json!({
                    "maps": kind, "profile": profile, "preset": preset,
                }))
                .collect::<Vec<_>>(),
        });
    }
    let file = dir.join("manifest").join(format!("{scene}.json"));
    let written = std::fs::create_dir_all(dir.join("manifest")).and_then(|()| {
        std::fs::write(
            &file,
            serde_json::to_string_pretty(&manifest).unwrap_or_default(),
        )
    });
    for failure in &baked.failed {
        println!("{tag} bake: {scene}: FAILED {failure}");
    }
    // **Sealed for the release** (P7): every scene's traced maps listed in
    // `traced.json`, and none of their blocks left in the folder.
    let sealed = resident_world::textures::traced::seal(&dir);
    match &sealed {
        Ok(sealed) => println!(
            "{tag} bake: sealed {}: {} shippable maps ({} bytes); {} traced maps listed in {} ({} bytes plain, built by each player); {} traced maps' blocks taken out",
            dir.display(),
            sealed.shippable,
            sealed.shippable_bytes,
            sealed.traced,
            resident_world::textures::traced::LIST,
            sealed.traced_bytes,
            sealed.removed.len()
        ),
        Err(error) => println!("{tag} bake: the folder was not sealed: {error}"),
    }
    probe.check(
        format!(
            "no traced map's blocks in the shippable folder, and {} written",
            resident_world::textures::traced::LIST
        ),
        sealed.is_ok(),
    );
    probe.check(
        format!(
            "every map baked and read back by its key ({} failed)",
            baked.failed.len()
        ),
        baked.failed.is_empty(),
    );
    probe.check(
        format!("the manifest written to {}", file.display()),
        written.is_ok(),
    );
}

/// **The remade sheets' probes** (W5) fly the sheets the world assets
/// lever finds, under the relief rule: `all` runs them only when
/// `MERCS_WORLD_ASSETS=remade` asks for the packages, and named they fail
/// without them.
fn sheet_probe(name: &str) -> bool {
    name.starts_with("sheet-")
}

/// **The relief probes fly with the ground relief on at this strength**,
/// whatever the environment says (ADR 0048): past every class's cap, so
/// they meet the steepest ground the rule allows, 30° at most.
///
/// **Under recipe 1** ([`RELIEF_PROBE_RECIPE`]): it holds every class at the
/// cap's 19.3 m, the ground whose measured slopes are the steepest the rule
/// gives. Recipe 2 gives the same ground at the cap and broader, no steeper
/// forms past it (N09, ADR 0048 section 10), where a dip within the
/// probes' 1.2 km of the spawn need not exist.
const RELIEF_PROBE_STRENGTH: f32 = 8.0;

/// The recipe the relief probes fly under: see [`RELIEF_PROBE_STRENGTH`].
const RELIEF_PROBE_RECIPE: mercs_app::relief_install::Recipe =
    mercs_app::relief_install::Recipe::V1;

/// The most a start-up takes, ticks: eight seconds and a margin.
const START_UP_LIMIT: i32 = 1_700;

/// One probe's mission and its verdicts.
struct Probe {
    client: Client,
    checks: Vec<(String, bool)>,
    /// **The same mission built with the dressing off**, for the dressing
    /// probe, which flies the two side by side; `None` for the rest.
    twin: Option<Client>,
}

impl Probe {
    fn check(&mut self, what: impl Into<String>, passed: bool) {
        self.checks.push((what.into(), passed));
    }

    fn lines(&self) -> &[String] {
        self.client.run_log.captured()
    }

    /// The lines containing `text`.
    fn count(&self, text: &str) -> usize {
        self.lines().iter().filter(|l| l.contains(text)).count()
    }

    fn step(&mut self, actions: &ActionState) {
        self.client.step(actions);
        // The window's frame takes the camera out of the cockpit; with no
        // window, the probe does, as the self-test does.
        self.client.leave_cockpit_due();
    }

    fn run(&mut self, ticks: i32, actions: &ActionState) {
        for _ in 0..ticks {
            self.step(actions);
        }
    }

    /// Step idle until the damage gate opens; whether it did.
    fn until_gate(&mut self) -> bool {
        let idle = ActionState::default();
        for _ in 0..START_UP_LIMIT {
            if self.client.runtime.damage_live() {
                return true;
            }
            self.step(&idle);
        }
        self.client.runtime.damage_live()
    }

    /// Put the player at `at`, facing `toward`, at rest, its last position
    /// the same so the sweep does not cross the ground between.
    fn place_player(&mut self, at: Vector3, toward: Vector3) {
        let runtime = &mut self.client.runtime;
        runtime.pilots[0].mech.position = at;
        runtime.pilots[0].mech.integrated_position = at;
        runtime.pilots[0].previous_position = at;
        runtime.pilots[0].mech.heading_degrees =
            (toward.x - at.x).atan2(toward.z - at.z).to_degrees();
        runtime.pilots[0].mech.motion_x.velocity = 0.0;
        runtime.pilots[0].mech.motion_y.velocity = 0.0;
        runtime.pilots[0].mech.motion_z.velocity = 0.0;
    }
}

/// `--probe <name>|all`: run them and say how each went.
pub fn run(bytes: &[u8], path: &str, arguments: &[String], which: &str) {
    let remade = crate::world_assets::chosen() == crate::world_assets::Choice::Remade;
    let chosen: Vec<_> = PROBES
        .iter()
        .filter(|(name, _)| which == *name || (which == "all" && (remade || !sheet_probe(name))))
        .chain(NAMED_ONLY.iter().filter(|(name, _)| which == *name))
        .collect();
    if which == "all" && !remade {
        println!(
            "probe: the remade sheets' probes are not run ({}=remade runs them)",
            crate::world_assets::LEVER
        );
    }
    if chosen.is_empty() {
        let names: Vec<&str> = PROBES
            .iter()
            .chain(&NAMED_ONLY)
            .map(|(name, _)| *name)
            .collect();
        eprintln!(
            "probe: no probe {which:?}; the probes are {}",
            names.join(", ")
        );
        std::process::exit(2);
    }
    // The mission's own arguments, `--probe <name>` taken out.
    let at = arguments.iter().position(|a| a == "--probe");
    let arguments: Vec<String> = arguments
        .iter()
        .enumerate()
        .filter(|(index, _)| at.is_none_or(|at| *index != at && *index != at + 1))
        .map(|(_, a)| a.clone())
        .collect();
    // **A picture probe flies the Mech `--mech` names** (A6), as a self-test
    // does, so its cockpit is the one the owner flies; the checked probes
    // keep each mission's own, as they always have.
    let requested_mech = NAMED_ONLY
        .iter()
        .any(|(name, _)| *name == which)
        .then(|| {
            arguments
                .iter()
                .position(|a| a == "--mech")
                .and_then(|at| arguments.get(at + 1))
                .map(|name| name.to_ascii_lowercase())
        })
        .flatten();
    let out = std::env::var("MERCS_PROBE_OUT").ok();
    let mut failed = 0;
    for (name, body) in chosen {
        // **A relief probe pins the ruleset with the relief on**, as a
        // replay pins a recording's, and lets it go once its mission is
        // built.
        let relief = name.starts_with("relief-") || sheet_probe(name);
        // **The dressing probe builds its mission twice** (D4, ADR 0050):
        // with the props on, made before the first step, and off.
        let dressed = *name == "dressing";
        if dressed {
            crate::dressing::pin(Some(crate::dressing::Choice::On { density: 1.0 }));
        }
        if relief {
            let mut ruleset = crate::campaign::resolved_ruleset(None);
            ruleset.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Detailed;
            // **The basin probe flies the flight's own ground** (`RULE`
            // 105): the column's strength and the recipe in force, whose
            // basins lie deeper than the support's band; the others pin the
            // cap's ground.
            if *name == "relief-basin" {
                crate::campaign::pin_ruleset(Some(ruleset));
            } else {
                ruleset.rules.ground_relief_strength = RELIEF_PROBE_STRENGTH;
                crate::campaign::pin_ruleset(Some(ruleset));
                crate::relief_recipe::pin(Some(RELIEF_PROBE_RECIPE));
            }
        }
        let built = build_mission(
            bytes,
            path,
            &arguments,
            requested_mech.clone(),
            None,
            // `MERCS_PROBE_SOUND=1`: the real device, so `MERCS_AUDIO_TRACE`
            // can say what a probe's sounds did.
            if std::env::var("MERCS_PROBE_SOUND").is_ok_and(|v| v == "1") {
                audio::SoundHost::open(bytes)
            } else {
                audio::SoundHost::null(bytes)
            },
        );
        if relief {
            crate::campaign::pin_ruleset(None);
            crate::relief_recipe::pin(None);
        }
        let twin = dressed
            .then(|| {
                crate::dressing::pin(Some(crate::dressing::Choice::Off));
                let twin = build_mission(
                    bytes,
                    path,
                    &arguments,
                    None,
                    None,
                    audio::SoundHost::null(bytes),
                );
                crate::dressing::pin(None);
                twin.map(|built| built.client)
            })
            .flatten();
        let Some(built) = built else {
            eprintln!("probe {name}: the mission did not assemble");
            std::process::exit(2);
        };
        let mut probe = Probe {
            client: built.client,
            checks: Vec::new(),
            twin,
        };
        probe.client.run_log = runlog::RunLog::capturing();
        body(&mut probe);
        println!("probe {name}:");
        for (what, passed) in &probe.checks {
            println!("  {}  {what}", if *passed { "PASS" } else { "FAIL" });
            failed += usize::from(!passed);
        }
        if let Some(folder) = &out {
            let file = std::path::Path::new(folder).join(format!("probe-{name}.log"));
            let _ = std::fs::create_dir_all(folder);
            if let Err(error) = std::fs::write(&file, probe.lines().join("\n")) {
                eprintln!("probe {name}: {} not written: {error}", file.display());
            }
        }
    }
    println!(
        "probes: {}",
        if failed == 0 {
            "all passed".to_owned()
        } else {
            format!("{failed} checks FAILED")
        }
    );
    if failed > 0 {
        std::process::exit(1);
    }
}

/// **No damage until a Mech is running**: the gate opens six to eight
/// seconds in, on a start-up, and the player's sections stand till then
/// (a blow struck before it is refused in `dip`).
fn gate(probe: &mut Probe) {
    let before = probe.client.runtime.pilots[0].mech.sections;
    let opened = probe.until_gate();
    let tick = probe.client.runtime.tick;
    probe.check(format!("the gate opens (tick {tick})"), opened);
    probe.check(
        "six to eight seconds in (1,080 to 1,450 ticks)",
        (1_080..=1_450).contains(&tick),
    );
    probe.check("the log says so", probe.count("damage gate opens") == 1);
    probe.check(
        "the player's sections stand till then",
        probe.client.runtime.pilots[0].mech.sections == before,
    );
}

/// **A hard landing breaches the legs**: both bare legs take the same,
/// each sounds its breach, the view jolts, and nothing dips.
fn landing(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let runtime = &mut probe.client.runtime;
    let before = runtime.pilots[0].mech.sections;
    for leg in [6, 7] {
        runtime.pilots[0].mech.sections[leg].front_armor = 0.0;
    }
    // A drop from a little above the ground at a hard landing's speed, a
    // jump's come down: about 22 units a tick, a few points to each leg.
    let mut up = runtime.pilots[0].mech.position;
    up.y += 300.0;
    let at = runtime.pilots[0].mech.position;
    probe.place_player(
        up,
        Vector3 {
            z: at.z + 1.0,
            ..at
        },
    );
    probe.client.runtime.pilots[0].mech.supported = false;
    probe.client.runtime.pilots[0].mech.motion_y.velocity = -21.0;
    let idle = ActionState::default();
    for _ in 0..3_000 {
        probe.step(&idle);
        if probe.count("hard landing") > 0 {
            break;
        }
    }
    probe.run(30, &idle);
    let after = probe.client.runtime.pilots[0].mech.sections;
    probe.check("a hard landing", probe.count("hard landing") == 1);
    probe.check(
        "two breach sounds, a leg each",
        probe.count("breach sound") == 2,
    );
    probe.check(
        "the landing jolts the view",
        probe.count("jolt: landing") >= 1,
    );
    probe.check("no palette dip", probe.count("palette dip") == 0);
    probe.check(
        "both legs lose the same structure",
        after[6].internal < before[6].internal && after[6].internal == after[7].internal,
    );
    probe.check(
        "nothing above the legs",
        (0..6).all(|s| after[s].internal == before[s].internal),
    );
}

/// **A blow over two on a bare centre torso dips the palette**, each dip
/// longer than the last, and a blow before the gate is refused whole.
fn dip(probe: &mut Probe) {
    let centre = BodyLocation::CenterTorso;
    let runtime = &mut probe.client.runtime;
    runtime.pilots[0].mech.sections[2].front_armor = 0.0;
    let refused = !runtime.strike_player(0, centre, 5.0);
    probe.check("a blow before the gate is refused", refused);
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let breach = mercs_sim::audio::BREACH_SOUND;
    let idle = ActionState::default();
    for blow in 0..2 {
        let runtime = &mut probe.client.runtime;
        runtime.strike_player(0, centre, 5.0);
        let sounded = runtime.sounds.iter().any(|s| s.resource == breach);
        if blow == 0 {
            probe.check("the first breach sounds", sounded);
        } else {
            probe.check("a second breach of it is silent", !sounded);
        }
        probe.run(400, &idle);
    }
    probe
        .client
        .runtime
        .strike_player(0, BodyLocation::LeftArm, 5.0);
    probe.run(400, &idle);
    probe.check(
        "two dips, for the two torso blows",
        probe.count("palette dip") == 2,
    );
    let lengths: Vec<&String> = probe
        .lines()
        .iter()
        .filter(|l| l.contains("palette dip"))
        .collect();
    probe.check(
        "the second longer than the first (72, then 145 ticks)",
        lengths.len() == 2 && lengths[0].ends_with("72 ticks") && lengths[1].ends_with("145 ticks"),
    );
}

/// **A wall hurts the Mech that runs into it**: walked into the nearest
/// static object at full throttle, the Mech takes a world collision, a
/// section loses armour, and the view jolts.
fn wall(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let runtime = &probe.client.runtime;
    let me = runtime.pilots[0].mech.position;
    let nearest = runtime
        .scenery
        .iter()
        .enumerate()
        .filter(|(index, target)| {
            runtime
                .scenery_statics
                .get(*index)
                .is_some_and(Option::is_some)
                && (target.sphere_centre.y - me.y).abs() < 3_000.0
                && target.sphere_radius > 300.0
        })
        .map(|(_, target)| (target.sphere_centre, target.sphere_radius))
        .min_by(|a, b| {
            let d = |c: Vector3| (c.x - me.x).hypot(c.z - me.z);
            d(a.0).total_cmp(&d(b.0))
        });
    let Some((centre, radius)) = nearest else {
        probe.check("a static object near the ground to run into", false);
        return;
    };
    let (dx, dz) = (me.x - centre.x, me.z - centre.z);
    let length = dx.hypot(dz).max(1.0);
    let back = radius + 2_500.0;
    let start = Vector3 {
        x: centre.x + dx / length * back,
        y: me.y,
        z: centre.z + dz / length * back,
    };
    probe.place_player(start, centre);
    // The cockpit's, where the contact jolts.
    probe.client.runtime.pilots[0].cockpit_view = true;
    let before = probe.client.runtime.pilots[0].mech.sections;
    let full = ActionState {
        throttle: 1.0,
        ..ActionState::default()
    };
    for _ in 0..2_400 {
        probe.step(&full);
        if probe.count("world collisions") > 0 {
            break;
        }
    }
    probe.run(10, &full);
    let after = probe.client.runtime.pilots[0].mech.sections;
    probe.check(
        "the Mech meets the object",
        probe.count("world collisions") > 0,
    );
    probe.check(
        "a section loses front armour",
        (0..8).any(|s| after[s].front_armor < before[s].front_armor),
    );
    probe.check("the view jolts", probe.count("jolt: collision") >= 1);
}

/// **Ramming another Mech hurts the rammer**, an actor collision through
/// the dispatcher, with its sound and its jolt.
fn ram(probe: &mut Probe) {
    ram_with(probe, false);
}

/// **The same under the jump jets** (the owner, 2026-10-02: no jolt when
/// he bumped a Mech while jumping).
fn jet_ram(probe: &mut Probe) {
    ram_with(probe, true);
}

fn ram_with(probe: &mut Probe, jets: bool) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    // The gate may be the player's own start-up; wait for an AI's.
    let running = |probe: &Probe| {
        probe
            .client
            .runtime
            .ai
            .iter()
            .find(|actor| !actor.mech.destroyed && actor.mech.power.running())
            .map(|actor| actor.mech.position)
    };
    for _ in 0..START_UP_LIMIT {
        if running(probe).is_some() {
            break;
        }
        probe.step(&ActionState::default());
    }
    let Some(other) = running(probe) else {
        probe.check("a running AI Mech to ram", false);
        return;
    };
    // From the side the player came from, which is open ground, just
    // outside the two Mechs' reach (1,500 between them), closing at 12.
    let me = probe.client.runtime.pilots[0].mech.position;
    let (dx, dz) = (me.x - other.x, me.z - other.z);
    let length = dx.hypot(dz).max(1.0);
    let (ux, uz) = (dx / length, dz / length);
    let start = Vector3 {
        x: other.x + ux * 1_800.0,
        y: other.y + if jets { 200.0 } else { 0.0 },
        z: other.z + uz * 1_800.0,
    };
    probe.place_player(start, other);
    probe.client.runtime.pilots[0].cockpit_view = true;
    probe.client.runtime.pilots[0].mech.supported = !jets;
    probe.client.runtime.pilots[0].mech.motion_x.velocity = -ux * 12.0;
    probe.client.runtime.pilots[0].mech.motion_z.velocity = -uz * 12.0;
    let before = probe.client.runtime.pilots[0].mech.sections;
    let drive = ActionState {
        throttle: 1.0,
        jump: jets,
        ..ActionState::default()
    };
    for _ in 0..600 {
        probe.step(&drive);
        if probe.count("actor collisions") > 0 {
            break;
        }
    }
    let after = probe.client.runtime.pilots[0].mech.sections;
    probe.check("the Mechs meet", probe.count("actor collisions") > 0);
    probe.check(
        "the player takes it on the front",
        (0..8).any(|s| after[s].front_armor < before[s].front_armor),
    );
    probe.check("the view jolts", probe.count("jolt: collision") >= 1);
    probe.check(
        "MECSEXX1 sounds with the jolt",
        probe.count("contact: a Mech") > 0 && probe.count("jolted, sound at volume") > 0,
    );
}

/// **A dead pilot stays dead**: a head kill with the bins full, the wreck
/// left to burn, records death, takes the camera out with the death's
/// dip due, and no ejection follows whatever the wreck cooks off.
fn death(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let runtime = &mut probe.client.runtime;
    let head = &mut runtime.pilots[0].mech.sections[0];
    head.front_armor = 0.0;
    head.rear_armor = 0.0;
    head.internal = 0.0;
    runtime.pilots[0].mech.destroyed = true;
    probe.client.boot_watch.skip = false;
    probe.run(1_800, &ActionState::default());
    probe.check(
        "the death is logged",
        probe.count("THE PLAYER'S MECH IS DESTROYED") == 1,
    );
    probe.check(
        "the pilot is recorded dead",
        probe.count("pilot recorded: dead") == 1,
    );
    probe.check(
        "and never ejected",
        probe.count("pilot recorded: ejected") == 0,
    );
    probe.check(
        "the camera leaves with the death's dip due",
        probe.count("after the Mech's destruction; the death's dip is due") == 1,
    );
}

/// **The eject key ejects**: the pilot recorded ejected by the key, and
/// the camera leaves for the ejection with no death's dip.
fn eject(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    probe.client.runtime.request_eject(0);
    probe.client.boot_watch.skip = false;
    probe.run(900, &ActionState::default());
    probe.check(
        "the pilot is recorded ejected, by the key",
        probe.count("pilot recorded: ejected, by the key") == 1,
    );
    probe.check(
        "the camera leaves for the ejection, no dip",
        probe.count("after the Mech's ejection") == 1 && probe.count("dip is due") == 0,
    );
}

/// The most of a frame's pixels the GPU world renderer's frame may differ
/// from the stage's by more than [`WORLD_LEVELS`] in a channel: F2's
/// tolerance, met on eight maps under both presets at 0.106% at worst.
const WORLD_SHARE: f64 = 0.002;
const WORLD_LEVELS: u8 = 8;

/// **The world renderer, both of it** (F3, ADR 0045): a hardware device
/// with no window draws the mission a second in, once with the stage
/// drawing the world and once with the world resident, whichever the
/// Graphics option chose. The resident world must upload, take the world's
/// faces off the stage, and draw a frame within F2's tolerance of the
/// stage's through the original's fan, which the stage draws; and the option
/// must choose what it says. The faces' own triangles, Enhanced's departure
/// (ADR 0045), are drawn a third time and their difference printed.
fn world(probe: &mut Probe) {
    use crate::{
        GROUND_ALBEDO, compose_hardware, frame_height, frame_width, hardware, resident_world,
    };
    use mercs_render::camera::ViewMode;
    use mercs_render::raster::Framebuffer;
    probe.run(181, &ActionState::default());
    let client = &mut probe.client;
    // **The dressing is set aside** (D3): the frames below hold the GPU
    // world to the stage's, which draws no props.
    client.dressing = None;
    // **And so are the modern shadows** (N18): the stage drapes its
    // shadows, and these frames hold the GPU world to it.
    client.shadow_choice = crate::modern_shadows::Choice::Draped;
    let mut device = match hardware::Hardware::headless_filtered(
        frame_width(),
        frame_height(),
        hardware::TextureFilter::from_env(),
    ) {
        Ok(device) => device,
        Err(reason) => {
            probe.check(
                format!("a hardware device with no window ({reason})"),
                false,
            );
            return;
        }
    };
    device.upload_images(&client.world.images);
    if let Some(remade) = &client.remade
        && let Err(reason) = remade.upload(&mut device)
    {
        println!("probe world: the device could not hold the remade Mechs ({reason})");
    }
    // The hardware device composes beside no software frame here.
    client.eight_bit = false;
    let floor = client.ground.face(0.0, 0.0, GROUND_ALBEDO);
    let chosen = resident_world::upload(
        &client.world,
        &client.reach,
        floor.as_ref(),
        client.world_assets.as_ref(),
        &resident_world::actor_images::ActorImages::none(),
        &mut device,
    );
    // **The remade world assets** (W4), when `MERCS_WORLD_ASSETS=remade`
    // found any: the frames below hold the original's world to the stage's,
    // so the flight's own upload, with the remade runs, is drawn apart.
    let remade_runs = chosen.as_ref().map_or(0, |r| r.remade_counts().0);
    let gpu = resident_world::requested();
    let mut checks = vec![(
        format!(
            "the option chose the {} world, and the flight's upload followed it",
            if gpu { "GPU's" } else { "stage's" }
        ),
        chosen.is_some() == gpu,
    )];
    // **The remade textures are set aside for the comparisons** (T4): the
    // stage cannot draw them, so with `MERCS_TEXTURES=remade` the flight's
    // upload above takes them and the worlds below, held to the stage's
    // look, do not.
    resident_world::textures::set_aside();
    // **The original's fan**, which the stage draws: held to F2's tolerance.
    let original = resident_world::ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
    let held = original.upload(
        &client.world,
        floor.as_ref(),
        hardware::world::WorldFan::Original,
        &mut device,
    );
    checks.push(("the world uploads to the device".to_owned(), held));
    let mut layer = Framebuffer::new(frame_width(), frame_height());
    let mut frame = |client: &mut Client,
                     device: &mut hardware::Hardware,
                     resident: Option<resident_world::ResidentWorld>| {
        client.resident_world = resident;
        let stats = compose_hardware(device, client, ViewMode::Chase, None, &mut layer);
        let read = device.read_back();
        client.resident_world = None;
        match (stats, read) {
            (Ok(Some(stats)), Ok(frame)) => Ok((stats, frame)),
            (Ok(None), _) => Err("the device skipped the frame".to_owned()),
            (Err(reason), _) | (_, Err(reason)) => Err(reason),
        }
    };
    let stage = frame(client, &mut device, None);
    let device_world = frame(client, &mut device, held.then_some(original));
    // **The faces' own triangles**, Enhanced's departure: measured against
    // the stage's frame and reported; it differs where a non-affine face is
    // cut, which is the point of it.
    let faces = resident_world::ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
    let faces_held = faces.upload(
        &client.world,
        floor.as_ref(),
        hardware::world::WorldFan::Faces,
        &mut device,
    );
    let faces_world = frame(client, &mut device, faces_held.then_some(faces));
    let remade_world = (remade_runs > 0).then(|| {
        let held = chosen.and_then(|chosen| {
            chosen
                .upload(
                    &client.world,
                    floor.as_ref(),
                    resident_world::fan(),
                    &mut device,
                )
                .then_some(chosen)
        });
        frame(client, &mut device, held)
    });
    let over = |a: &[[u8; 4]], b: &[[u8; 4]]| {
        a.iter()
            .zip(b)
            .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > WORLD_LEVELS))
            .count()
    };
    match (stage, device_world) {
        (Ok((stage_stats, stage)), Ok((gpu_stats, gpu))) => {
            let pixels = stage.colour.len().max(1);
            let share = |n: usize| 100.0 * n as f64 / pixels as f64;
            let original_over = over(&stage.colour, &gpu.colour);
            let colours: std::collections::HashSet<[u8; 3]> =
                stage.colour.iter().map(|p| [p[0], p[1], p[2]]).collect();
            checks.push((
                format!(
                    "the stage's frame shows a world ({} colours)",
                    colours.len()
                ),
                colours.len() > 64,
            ));
            checks.push((
                format!(
                    "the stage handed the world's faces to the device ({} of its {} faces drawn)",
                    gpu_stats.submitted, stage_stats.submitted
                ),
                held && gpu_stats.submitted < stage_stats.submitted,
            ));
            checks.push((
                format!(
                    "the two frames agree, the original's fan: {original_over} of {pixels} pixels ({:.3}%) differ by more than {WORLD_LEVELS} levels, within {:.1}%",
                    share(original_over),
                    100.0 * WORLD_SHARE
                ),
                (original_over as f64) <= WORLD_SHARE * pixels as f64,
            ));
            match remade_world {
                Some(Ok((_, remade))) => {
                    // Against the frame drawn with the same fan.
                    let reference = match (resident_world::fan(), &faces_world) {
                        (hardware::world::WorldFan::Faces, Ok((_, faces))) => &faces.colour,
                        _ => &gpu.colour,
                    };
                    let differ = over(reference, &remade.colour);
                    checks.push((
                        format!(
                            "the remade world assets draw ({remade_runs} runs): {differ} pixels ({:.3}%) differ from the original's by more than {WORLD_LEVELS} levels",
                            share(differ)
                        ),
                        differ > 0,
                    ));
                }
                Some(Err(reason)) => {
                    checks.push((format!("the remade world assets' frame ({reason})"), false))
                }
                None => {}
            }
            match faces_world {
                Ok((_, faces)) => {
                    let faces_over = over(&stage.colour, &faces.colour);
                    let moved = over(&gpu.colour, &faces.colour);
                    println!(
                        "probe world: the faces' own triangles (the Enhanced departure): {faces_over} pixels ({:.3}%) differ from the stage's by more than {WORLD_LEVELS} levels, {moved} ({:.3}%) from the original's fan",
                        share(faces_over),
                        share(moved)
                    );
                    checks.push((
                        "the faces' own triangles upload and draw a frame".to_owned(),
                        faces_held,
                    ));
                }
                Err(reason) => checks.push((
                    format!("the faces' own triangles' world frame ({reason})"),
                    false,
                )),
            }
        }
        (stage, device_world) => {
            for (name, result) in [("stage's", stage.err()), ("device's", device_world.err())] {
                if let Some(reason) = result {
                    checks.push((format!("the {name} world frame ({reason})"), false));
                }
            }
        }
    }
    for (what, passed) in checks {
        probe.check(what, passed);
    }
}

// ------------------------------------------------------------- the relief

/// How far round the player the relief probes look for ground, and how
/// finely: 600 m, every 8 m, and for a dip, 1.2 km every 16 m.
const RELIEF_SEARCH: f32 = 60_000.0;
const RELIEF_SEARCH_STEP: f32 = 800.0;
const RELIEF_WIDE_SEARCH: f32 = 120_000.0;
const RELIEF_WIDE_STEP: f32 = 1_600.0;

/// A spot of open relief: where, and the relief's height there.
#[derive(Debug, Clone, Copy)]
struct Spot {
    x: f32,
    z: f32,
    h: f32,
}

impl Spot {
    fn at(self, y: f32) -> Vector3 {
        Vector3 {
            x: self.x,
            y,
            z: self.z,
        }
    }
}

impl Probe {
    /// Whether the relief is under the mission, as a check.
    fn relief_on(&mut self) -> bool {
        let on = self.client.runtime.relief_active();
        self.check("the relief is under the mission", on);
        on
    }

    /// The relief's height at `(x, z)` where its cell is raised and nothing
    /// placed stands over it, so the support there is the relief's.
    fn open_relief(&self, x: f32, z: f32) -> Option<f32> {
        let support = &self.client.runtime.support;
        let h = support.relief()?.height_at(x, z)?;
        (support.height_at(x, z, h) == h).then_some(h)
    }

    /// Every spot of open relief on a grid round the player, in grid order.
    fn relief_spots(&self, search: f32, step: f32) -> Vec<Spot> {
        let me = self.client.runtime.pilots[0].mech.position;
        let n = (search / step) as i32;
        let mut spots = Vec::new();
        for j in -n..=n {
            for i in -n..=n {
                let x = me.x + i as f32 * step;
                let z = me.z + j as f32 * step;
                if let Some(h) = self.open_relief(x, z) {
                    spots.push(Spot { x, z, h });
                }
            }
        }
        spots
    }

    /// The open relief along `length` from `start` on the bearing `(dx,
    /// dz)`, every eight metres, or `None` where any of it is not.
    fn relief_line(&self, start: Spot, dx: f32, dz: f32, length: f32) -> Option<Vec<f32>> {
        let samples = (length / RELIEF_SEARCH_STEP).ceil().max(1.0) as i32;
        (1..=samples)
            .map(|s| {
                let d = length * s as f32 / samples as f32;
                self.open_relief(start.x + dx * d, start.z + dz * d)
            })
            .collect()
    }

    /// Walk the player at full throttle from `from` toward `to` until it has
    /// covered `length` or `ticks` have gone; how far it got.
    fn walk(&mut self, from: Spot, to: Spot, length: f32, ticks: i32) -> f32 {
        self.place_player(from.at(from.h), to.at(to.h));
        self.client.runtime.pilots[0].mech.supported = true;
        let full = ActionState {
            throttle: 1.0,
            ..ActionState::default()
        };
        let travelled = |probe: &Probe| {
            let at = probe.client.runtime.pilots[0].mech.position;
            (at.x - from.x).hypot(at.z - from.z)
        };
        // A walk is of the ground, not of a fight: the player is kept as it
        // set out (wol1scn1: a Mech on a slab's made ramp is under the fire
        // of the Clan group on its top, and the walker was shot dead 37 m
        // short of the route's end).
        let whole = self.client.runtime.pilots[0].mech.clone();
        for _ in 0..ticks {
            self.step(&full);
            keep_whole(self, &whole);
            if travelled(self) >= length {
                break;
            }
        }
        travelled(self)
    }

    /// The player's own contacts with the world and with static objects,
    /// as the cockpit ledger names them: what the `wall` probe meets.
    fn player_walls(&self) -> usize {
        self.count("contact: the world") + self.count("contact: a static object")
    }

    /// The last value the relief ledger wrote for the player's ground.
    fn last_ground_line(&self) -> Option<f32> {
        self.lines().iter().rev().find_map(|line| {
            let rest = line.split("the player's ground is ").nth(1)?;
            rest.split(',').next()?.trim().parse().ok()
        })
    }

    /// How many shots the relief ledger has said landed on the relief.
    fn shots_on_the_relief(&self) -> u64 {
        self.lines()
            .iter()
            .filter_map(|line| {
                let (head, _) = line.split_once(" land on the relief")?;
                head.split_whitespace().nth(2)?.parse::<u64>().ok()
            })
            .sum()
    }
}

/// **Landing on the relief** (ADR 0048): dropped onto the highest rise and
/// into the deepest dip of open relief near the player, the Mech lands on
/// the relief's surface, the log says so, and it stands there, above the
/// floor plane on the rise and below it in the dip, where the original's
/// floor would have held it at zero.
fn relief_landing(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let spots = probe.relief_spots(RELIEF_WIDE_SEARCH, RELIEF_WIDE_STEP);
    let high = spots.iter().copied().max_by(|a, b| a.h.total_cmp(&b.h));
    let low = spots.iter().copied().min_by(|a, b| a.h.total_cmp(&b.h));
    for (what, spot, sign) in [("a rise", high, 1.0), ("a dip", low, -1.0)] {
        let Some(spot) = spot.filter(|s| s.h * sign > 200.0) else {
            probe.check(
                format!("{what} of open relief two metres off the floor plane, within 1.2 km"),
                false,
            );
            continue;
        };
        let landed_before = probe.count("the player lands");
        let walls = probe.player_walls();
        let up = spot.at(spot.h + 400.0);
        probe.place_player(
            up,
            Vector3 {
                z: up.z + 1.0,
                ..up
            },
        );
        probe.client.runtime.pilots[0].mech.supported = false;
        probe.client.runtime.pilots[0].mech.motion_y.velocity = -5.0;
        let idle = ActionState::default();
        for _ in 0..1_000 {
            probe.step(&idle);
            if probe.count("the player lands") > landed_before {
                break;
            }
        }
        probe.run(30, &idle);
        let line = probe
            .lines()
            .iter()
            .filter(|l| l.contains("the player lands"))
            .nth(landed_before)
            .cloned()
            .unwrap_or_default();
        let y = probe.client.runtime.pilots[0].mech.position.y;
        probe.check(
            format!(
                "dropped on {what} at {:.0}, the log has it land on the relief: {}",
                spot.h,
                line.trim()
            ),
            line.contains("on the relief"),
        );
        probe.check(
            format!("and it stands there, at {y:.0}, not on the floor plane"),
            (y - spot.h).abs() < 50.0 && y * sign > 100.0,
        );
        probe.check("the player meets no wall", probe.player_walls() == walls);
    }
}

/// **Landing over a basin** (`RULE` 105, ADR 0212): let fall from 20 m over
/// the floor plane, over the deepest dip of open relief near the player
/// where it lies more than 9.5 m under the plane (deeper than the support's
/// band less the follow band's metre, so the plane would catch the fall
/// under both builds' rule), the Mech lands once, on the relief, and the
/// log says so. On a map with no such dip near the player the probe says
/// so and checks nothing more; under both builds' rule
/// (`MERCS_ACTOR_GROUND=plane`) it fails, which is the fault it pins.
fn relief_basin(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let spots = probe.relief_spots(RELIEF_WIDE_SEARCH, RELIEF_WIDE_STEP);
    let deep = mercs_sim::support::SUPPORT_BAND - mercs_sim::movement::GROUND_FOLLOW_BAND + 50.0;
    let Some(spot) = spots
        .iter()
        .copied()
        .min_by(|a, b| a.h.total_cmp(&b.h))
        .filter(|s| s.h < -deep)
    else {
        probe.check(
            format!(
                "no open relief more than {deep:.0} under the floor plane within 1.2 km: nothing to land in"
            ),
            true,
        );
        return;
    };
    let landed_before = probe.count("the player lands");
    let walls = probe.player_walls();
    let up = spot.at(2_000.0);
    probe.place_player(
        up,
        Vector3 {
            z: up.z + 1.0,
            ..up
        },
    );
    probe.client.runtime.pilots[0].mech.supported = false;
    probe.client.runtime.pilots[0].mech.motion_y.velocity = 0.0;
    let idle = ActionState::default();
    // To its first landing, then three seconds more: a second landing is
    // the plane's catch and the fall after it.
    let mut after = 0;
    for _ in 0..4_000 {
        probe.step(&idle);
        if probe.count("the player lands") > landed_before {
            after += 1;
            if after > 543 {
                break;
            }
        }
    }
    let landings: Vec<String> = probe
        .lines()
        .iter()
        .filter(|l| l.contains("the player lands"))
        .skip(landed_before)
        .cloned()
        .collect();
    let first = landings.first().cloned().unwrap_or_default();
    let y = probe.client.runtime.pilots[0].mech.position.y;
    probe.check(
        format!(
            "let fall from 2000 over the plane, over a basin at {:.0}, the log has it land on the relief: {}",
            spot.h,
            first.trim()
        ),
        first.contains("on the relief") && !first.contains("lands at 0,"),
    );
    probe.check(
        format!("it lands once ({} landings)", landings.len()),
        landings.len() == 1,
    );
    probe.check(
        format!("and it stands there, at {y:.0}, not on the floor plane"),
        (y - spot.h).abs() < 50.0,
    );
    probe.check("the player meets no wall", probe.player_walls() == walls);
}

/// **Walking a slope** (ADR 0048): the steepest 120 m climb of open relief
/// near the player, walked up at full throttle and back down. The Mech
/// follows the ground both ways, never leaves it, meets no wall, takes no
/// landing, and is not stopped; the log's ground lines climb with it.
fn relief_slope(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let length = 12_000.0;
    let spots = probe.relief_spots(RELIEF_SEARCH, RELIEF_SEARCH_STEP);
    let mut best: Option<(Spot, Spot)> = None;
    for start in spots.iter().step_by(5) {
        for k in 0..16 {
            let angle = k as f32 * std::f32::consts::PI / 8.0;
            let (dx, dz) = (angle.sin(), angle.cos());
            let Some(line) = probe.relief_line(*start, dx, dz, length) else {
                continue;
            };
            let end = Spot {
                x: start.x + dx * length,
                z: start.z + dz * length,
                h: *line.last().unwrap_or(&start.h),
            };
            if best.is_none_or(|(a, b)| end.h - start.h > b.h - a.h) {
                best = Some((*start, end));
            }
        }
    }
    let Some((low, high)) = best.filter(|(a, b)| b.h - a.h > 300.0) else {
        probe.check("a climb of open relief, three metres in 120 m", false);
        return;
    };
    let rise = high.h - low.h;
    let degrees = (rise / length).atan().to_degrees();
    for (what, from, to) in [("up", low, high), ("down", high, low)] {
        let landed = probe.count("the player lands");
        let walls = probe.player_walls();
        let hard = probe.count("hard landing");
        let grounds = probe.count("the player's ground is");
        let reached = probe.walk(from, to, length - 1_000.0, 3_000);
        let at = probe.client.runtime.pilots[0].mech.position;
        let support = probe.client.runtime.support.height_at(at.x, at.z, at.y);
        probe.check(
            format!(
                "walked {what} {:.1} m over 120 m ({degrees:.1}° on average), it covers {:.0} m",
                rise / 100.0,
                reached / 100.0
            ),
            reached >= length - 1_000.0,
        );
        let last = probe.last_ground_line();
        probe.check(
            format!(
                "the log follows the ground {what}: {} lines, the last at {:.0}",
                probe.count("the player's ground is") - grounds,
                last.unwrap_or(f32::NAN)
            ),
            probe.count("the player's ground is") > grounds
                && last.is_some_and(|g| (g - to.h).abs() < 500.0),
        );
        probe.check(
            format!(
                "it stands on the ground at the end ({:.0} on {support:.0})",
                at.y
            ),
            (at.y - support).abs() < 50.0,
        );
        probe.check(
            "it never leaves the ground",
            probe.count("the player lands") == landed,
        );
        probe.check(
            "no wall and no hard landing",
            probe.player_walls() == walls && probe.count("hard landing") == hard,
        );
    }
}

/// **A wall of relief** (ADR 0048), as the `wall` probe's is of a
/// building: the steepest open relief near the player, run into at full
/// throttle, is ground and not a wall. The Mech climbs it with no world
/// collision, no armour lost and no jolt. And to a shot it is a wall: from
/// the bottom of a dip, fired level at a rise that stands higher than the
/// cockpit within 150 m, the shots land on the relief.
fn relief_wall(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let spots = probe.relief_spots(RELIEF_SEARCH, RELIEF_SEARCH_STEP);
    // The steepest spot with 40 m of open relief either way along its slope.
    let reach = 4_000.0;
    let mut steepest: Option<(Spot, f32, f32, f32)> = None;
    for spot in &spots {
        let (Some(east), Some(west), Some(north), Some(south)) = (
            probe.open_relief(spot.x + 400.0, spot.z),
            probe.open_relief(spot.x - 400.0, spot.z),
            probe.open_relief(spot.x, spot.z + 400.0),
            probe.open_relief(spot.x, spot.z - 400.0),
        ) else {
            continue;
        };
        let (gx, gz) = ((east - west) / 800.0, (north - south) / 800.0);
        let slope = gx.hypot(gz);
        if slope <= 0.0 || steepest.is_some_and(|(_, s, _, _)| slope <= s) {
            continue;
        }
        let (ux, uz) = (gx / slope, gz / slope);
        let back = Spot {
            x: spot.x - ux * reach,
            z: spot.z - uz * reach,
            h: 0.0,
        };
        if probe.relief_line(back, ux, uz, 2.0 * reach).is_some() {
            steepest = Some((*spot, slope, ux, uz));
        }
    }
    let Some((wall, slope, ux, uz)) = steepest else {
        probe.check("a slope of open relief with 40 m either side", false);
        return;
    };
    let foot = Spot {
        x: wall.x - ux * reach,
        z: wall.z - uz * reach,
        h: probe
            .open_relief(wall.x - ux * reach, wall.z - uz * reach)
            .unwrap_or(0.0),
    };
    let top = Spot {
        x: wall.x + ux * reach,
        z: wall.z + uz * reach,
        h: 0.0,
    };
    probe.client.runtime.pilots[0].cockpit_view = true;
    let before = probe.client.runtime.pilots[0].mech.sections;
    let walls = probe.player_walls();
    let jolts = probe.count("jolt: collision");
    let reached = probe.walk(foot, top, 2.0 * reach - 500.0, 2_000);
    let after = probe.client.runtime.pilots[0].mech.sections;
    probe.check(
        format!(
            "run at the steepest relief near the player ({:.1}° at its middle) at full throttle, it climbs {:.0} m of the 80",
            slope.atan().to_degrees(),
            reached / 100.0
        ),
        reached >= 2.0 * reach - 500.0,
    );
    probe.check("the player meets no wall", probe.player_walls() == walls);
    probe.check(
        "no section loses armour",
        (0..8).all(|s| after[s].front_armor == before[s].front_armor),
    );
    probe.check("no collision jolt", probe.count("jolt: collision") == jolts);

    // To a shot: the nearest rise of open relief that stands 12 m over
    // the ground the player stands on, higher than a Catapult's cockpit,
    // within 250 m.
    let wide = probe.relief_spots(RELIEF_WIDE_SEARCH, RELIEF_WIDE_STEP);
    let mut best: Option<(Spot, Spot, f32)> = None;
    for start in &wide {
        for k in 0..16 {
            let angle = k as f32 * std::f32::consts::PI / 8.0;
            let (dx, dz) = (angle.sin(), angle.cos());
            let Some(line) = probe.relief_line(*start, dx, dz, 25_000.0) else {
                continue;
            };
            let Some(step) = line.iter().position(|h| h - start.h > 1_200.0) else {
                continue;
            };
            let d = (step + 1) as f32 * RELIEF_SEARCH_STEP;
            if best.is_some_and(|(_, _, nearest)| nearest <= d) {
                continue;
            }
            let rise = Spot {
                x: start.x + dx * d,
                z: start.z + dz * d,
                h: line[step],
            };
            best = Some((*start, rise, d));
        }
    }
    let Some((dip, rise, _)) = best else {
        probe.check(
            "a rise of open relief 12 m over the ground within 250 m, within 1.2 km",
            false,
        );
        return;
    };
    probe.place_player(dip.at(dip.h), rise.at(rise.h));
    probe.client.runtime.pilots[0].mech.supported = true;
    let landed = probe.shots_on_the_relief();
    let fire = ActionState {
        fire_all: true,
        ..ActionState::default()
    };
    probe.run(600, &fire);
    probe.run(300, &ActionState::default());
    let shots = probe.shots_on_the_relief() - landed;
    probe.check(
        format!(
            "fired level from the relief at {:.0} at a rise to {:.0} {:.0} m off, {shots} shots land on the relief",
            dip.h,
            rise.h,
            (rise.x - dip.x).hypot(rise.z - dip.z) / 100.0
        ),
        shots > 0,
    );
}

/// **Every actor's feet on the drawn ground** (G4, ADR 0048 section 9):
/// with the relief drawn in place of the floor, every Mech, the player's
/// and the AI's, dropped onto a spot of open relief near the player (rises
/// and dips in turn, a teleport standing in for the walk there), then ten
/// seconds of the mission's own movement: the ground drawn under each is
/// the simulation's, its level-0 height (the device's triangles,
/// interpolated as it draws them) equal to the relief's own surface under it
/// to the bit, or zero over a flat cell; and every Mech standing on that
/// ground (its support the relief's or the floor's, not a structure's or a
/// sheet's) stands at the drawn height, most of them off the floor plane.
/// Also says, for each, the level the frame draws it at from the player's
/// eye and how far that level's ground lies from it.
fn relief_feet(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    let drawn = probe.client.relief_ground.is_some();
    probe.check("the ground is drawn in place of the floor", drawn);
    if !drawn || !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    // Spots of open relief, the highest rises and the deepest dips by
    // turns, at least 40 m apart, one a Mech.
    let spots = probe.relief_spots(RELIEF_WIDE_SEARCH, RELIEF_WIDE_STEP);
    let mut rises: Vec<Spot> = spots.iter().copied().filter(|s| s.h > 0.0).collect();
    let mut dips: Vec<Spot> = spots.iter().copied().filter(|s| s.h < 0.0).collect();
    rises.sort_by(|a, b| b.h.total_cmp(&a.h));
    dips.sort_by(|a, b| a.h.total_cmp(&b.h));
    let mut chosen: Vec<Spot> = Vec::new();
    let (mut rises, mut dips) = (rises.into_iter(), dips.into_iter());
    loop {
        let (rise, dip) = (rises.next(), dips.next());
        if rise.is_none() && dip.is_none() {
            break;
        }
        for spot in [rise, dip].into_iter().flatten() {
            if chosen
                .iter()
                .all(|c| (c.x - spot.x).hypot(c.z - spot.z) >= 4_000.0)
            {
                chosen.push(spot);
            }
        }
    }
    let wanted = 1 + probe.client.runtime.ai.len();
    if chosen.len() < wanted {
        probe.check(
            format!(
                "{wanted} spots of open relief 40 m apart within 1.2 km ({} found)",
                chosen.len()
            ),
            false,
        );
        return;
    }
    let toward = |spot: Spot| Vector3 {
        x: spot.x + 100.0,
        y: spot.h,
        z: spot.z,
    };
    probe.place_player(chosen[0].at(chosen[0].h), toward(chosen[0]));
    probe.client.runtime.pilots[0].mech.supported = true;
    for (ai, spot) in probe.client.runtime.ai.iter_mut().zip(&chosen[1..]) {
        let at = spot.at(spot.h);
        ai.mech.position = at;
        ai.mech.integrated_position = at;
        ai.previous_position = at;
        ai.mech.motion_x.velocity = 0.0;
        ai.mech.motion_y.velocity = 0.0;
        ai.mech.motion_z.velocity = 0.0;
    }
    probe.run(1_810, &ActionState::default());
    let runtime = &probe.client.runtime;
    let Some(ground) = probe.client.relief_ground.as_ref() else {
        return;
    };
    let eye = runtime.pilots[0].mech.position;
    let selected = ground.select(crate::relief_ground::chosen_from([
        f64::from(eye.x),
        f64::from(eye.y),
        f64::from(eye.z),
    ]));
    let field = runtime.support.relief();
    let mut actors: Vec<(String, mercs_sim::mech::MechState)> =
        vec![("the player".to_owned(), runtime.pilots[0].mech.clone())];
    actors.extend(
        runtime
            .ai
            .iter()
            .map(|ai| (format!("actor {}", ai.actor_index), ai.mech.clone())),
    );
    let (mut exact, mut standing, mut elsewhere, mut airborne) = (0, 0, 0, 0);
    let mut raised = 0;
    let mut worst_feet = 0.0f32;
    let mut lines = Vec::new();
    for (name, mech) in &actors {
        let p = mech.position;
        let (x, z) = (f64::from(p.x), f64::from(p.z));
        let drawn0 = ground.drawn_height(x, z);
        let simulated = field.and_then(|f| f.height_at(p.x, p.z)).unwrap_or(0.0);
        let same = drawn0.to_bits() == simulated.to_bits() || (drawn0 == 0.0 && simulated == 0.0);
        exact += usize::from(same);
        let support = runtime.support.height_at(p.x, p.z, p.y);
        let level = selected
            .iter()
            .find(|s| s.id.distance(x, z) == 0.0)
            .map(|s| s.id);
        let at_level = level.map_or(drawn0, |id| ground.drawn_height_at(id, x, z));
        let on_ground = (support - drawn0).abs() <= 1.0;
        let feet = p.y - drawn0;
        if !mech.supported {
            airborne += 1;
        } else if on_ground {
            standing += 1;
            raised += usize::from(drawn0 != 0.0);
            worst_feet = worst_feet.max(feet.abs());
        } else {
            elsewhere += 1;
        }
        lines.push(format!(
            "{name} at ({:.0}, {:.0}), {:.0} m from the eye: drawn {drawn0:.2}, simulated {simulated:.2}{}, support {support:.2}, feet {feet:+.2}, {}; drawn at level {} there, {:+.2} units off level 0",
            p.x,
            p.z,
            (p.x - eye.x).hypot(p.z - eye.z) / 100.0,
            if same { " (equal)" } else { " (DIFFER)" },
            if mech.supported {
                if on_ground { "on the ground" } else { "on a structure or sheet" }
            } else {
                "in the air"
            },
            level.map_or("none".to_owned(), |id| id.level.to_string()),
            at_level - drawn0,
        ));
    }
    for line in lines {
        println!("  relief-feet: {line}");
    }
    probe.check(
        format!(
            "the drawn ground under all {} Mechs is the simulation's relief to the bit ({exact} equal)",
            actors.len()
        ),
        exact == actors.len(),
    );
    probe.check(
        format!(
            "{standing} Mechs standing on the ground stand on the drawn height (the most off {worst_feet:.3} units), {raised} of them off the floor plane; {elsewhere} on structures or sheets, {airborne} in the air"
        ),
        standing > 0 && worst_feet <= 1.0 && raised * 2 >= standing,
    );
}

/// **The drawn relief, as pictures** (G4): the views of
/// [`ground_review`], after the gate, written into `MERCS_RENDER_OUT`;
/// every view asked for is written. The ground detail is the flight's own.
fn ground_review(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let (written, asked) = ground_review::run(&mut probe.client);
    probe.check(
        format!("{written} of {asked} review views written"),
        asked > 0 && written == asked,
    );
}

/// **The river, as pictures** (item 11): the views of [`river_review`],
/// after the gate, written into `MERCS_RENDER_OUT`; every view asked for
/// is written. Needs the ground detail on and a scene with a river
/// (recipe 7).
fn river_review(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let (written, asked) = river_review::run(&mut probe.client);
    probe.check(
        format!("{written} of {asked} river views written"),
        asked > 0 && written == asked,
    );
}

/// **The water and a Mech in it, staged before fixed cameras** (the water
/// lane): the acts of [`water_review`], after the gate, written into
/// `MERCS_RENDER_OUT`; every frame asked for is written. Needs the ground
/// detail on and a scene with a river.
fn water_review(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let (written, asked) = water_review::run(&mut probe.client);
    probe.check(
        format!("{written} of {asked} water review frames written"),
        asked > 0 && written == asked,
    );
}

/// **The water's cooling and the AI's way to it** (item 11): see
/// [`river_cooling`]. The player sheds the water's share more in the
/// river than on dry ground; a hot veteran walks into the water and lets
/// go once cool; a regular, the control, never wades.
fn river_cooling(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match river_cooling::run(probe) {
        Ok(m) => {
            let ratio = m.shed_wet / m.shed_dry.max(1e-6);
            probe.check(
                format!(
                    "the player in {:.2} m of water shed {:.2} heat in 5 s against {:.2} dry: x{ratio:.3}, the water's share {:.3}",
                    m.depth / 100.0,
                    m.shed_wet,
                    m.shed_dry,
                    m.share
                ),
                m.shed_dry > 0.0 && m.share > 0.0 && (ratio - (1.0 + m.share)).abs() < 0.02,
            );
            for (skill, reached, least, let_go, heat) in m.seekers {
                let veteran = mercs_sim::water_seeking::BEST_SKILLS.contains(&skill);
                probe.check(
                    format!(
                        "skill {skill} from 75 heat 200 m off the river: {} the water (nearest {:.0} m), let go {}, heat {heat:.1}",
                        if reached { "waded into" } else { "kept out of" },
                        least / 100.0,
                        let_go.map_or_else(|| "never".to_owned(), |t| format!("at {:.1} s", t as f32 / 181.0)),
                    ),
                    if veteran {
                        reached && let_go.is_some() && heat < mercs_sim::water_seeking::COOLED
                    } else {
                        !reached
                    },
                );
            }
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **The world's shading, as pictures** (N04): the fixed views and the
/// distance sweep of [`shading_review`], after the gate, written into
/// `MERCS_RENDER_OUT`. Unlike the ground review it runs with the ground
/// detail off as well as on, so both can be compared from one camera.
fn shading_review(probe: &mut Probe) {
    // `MERCS_REVIEW_FROM_START=1` (G10): from the mission's first tick, not
    // the gate, so a start (gra1's spawns) can be filmed.
    let from_start = std::env::var("MERCS_REVIEW_FROM_START").is_ok_and(|v| v == "1");
    if !from_start && !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let (written, asked) = shading_review::run(&mut probe.client);
    probe.check(
        format!("{written} of {asked} shading views written"),
        asked > 0 && written == asked,
    );
}

/// **Shots at a realigned hull** (A5, the owner's Q1): fired from 40 m at
/// three points along each hull's drawn length, after the gate. With the
/// correction no shot passes the drawn hull; as authored
/// (`MERCS_WORLD_REALIGN=off`), the nose's point is open ground and its
/// shots pass, the control. See [`hull_shot`].
fn hull_shot(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match hull_shot::run(&mut probe.client) {
        Ok(out) => {
            // Shots are seen at a point only while some fly near it, and a
            // hull destroyed early stops the count; the verdict is on what
            // was seen.
            for aim in &out.aims {
                let passes = !out.realigned || aim.past == 0;
                probe.check(
                    format!(
                        "{} {}: {} sightings on the hull, {} past it{}",
                        aim.hull,
                        aim.point,
                        aim.on_hull,
                        aim.past,
                        if out.realigned {
                            " (realigned: none past the drawn hull)"
                        } else {
                            " (as authored)"
                        }
                    ),
                    passes,
                );
            }
            let seen = out.aims.iter().filter(|a| a.on_hull + a.past > 0).count();
            probe.check(
                format!("shots seen at {seen} of {} points", out.aims.len()),
                seen > 0,
            );
            if !out.realigned {
                probe.check(
                    "the control: as authored, a nose's shots pass through the drawn hull",
                    out.aims.iter().any(|a| a.point == "nose" && a.past > 0),
                );
            }
            probe.check(
                format!("{} frames written", out.written),
                std::env::var("MERCS_RENDER_OUT").is_err() || out.written > 0,
            );
        }
        Err(reason) => probe.check(format!("hull shot: {reason}"), false),
    }
}

/// **The target's box on a hovering helicopter, as pictures** (N03): the
/// clip of [`target_review`], after the gate, written into
/// `MERCS_RENDER_OUT`. Every view whose box is on the screen must hold the
/// helicopter's model; under the original's anchor the old centre must miss
/// it somewhere, the control.
/// **`--probe recoil-review`: the cockpit's recoil from the seat**
/// (`recoil`, ADR 0228): the rest, each record's peak at each strength and
/// one kick's strip, into `MERCS_RENDER_OUT`. See `probe/recoil_review.rs`.
fn recoil_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match recoil_review::run(&mut probe.client) {
        Ok(out) => {
            println!("recoil review: {out:?}");
            probe.check(
                format!("{} of {} pictures written", out.written, out.asked),
                out.asked > 0 && out.written == out.asked,
            );
            probe.check(
                format!(
                    "{} of {} kicked pictures differ from the rest",
                    out.differing, out.kicked
                ),
                out.differing == out.kicked,
            );
            probe.check(
                format!(
                    "the reticle moved off the middle in {} of {} pictures pitched a tenth of a degree or more",
                    out.reticle_moved, out.pitched
                ),
                out.reticle_moved == out.pitched,
            );
            probe.check(
                format!(
                    "the reticle marked the unkicked aim in {} of {} pictures",
                    out.on_aim, out.asked
                ),
                out.on_aim == out.asked,
            );
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

fn target_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match target_review::run(&mut probe.client) {
        Ok(out) => {
            println!("target review: {out:?}");
            probe.check(
                format!("{} pictures written for {} frames", out.written, out.frames),
                out.written > 0,
            );
            probe.check(
                format!(
                    "{} of {} boxes on the screen hold the helicopter",
                    out.held, out.on_screen
                ),
                out.on_screen > 0 && out.held == out.on_screen,
            );
            if crate::target_anchor::anchor() == crate::target_anchor::Anchor::Origin {
                probe.check(
                    format!(
                        "the control: the old centre held {} of the {}",
                        out.held_before, out.on_screen
                    ),
                    out.held_before < out.on_screen,
                );
            }
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A Mech on a roof tier, as pictures** (round twelve, ADR 0173): the
/// stills of [`tier_review`], after the gate, written into
/// `MERCS_RENDER_OUT`. A tier must be drawn; the Mech stood on its top must
/// stay there (it is solid); its drawn top must be the solid one; and the
/// frame must change with the dressing set aside, the control (what a
/// flight that drew no tiers showed).
fn tier_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match tier_review::run(&mut probe.client) {
        Ok(out) => {
            println!("tier review: {out:?}");
            probe.check(
                format!(
                    "{} roof tiers are drawn ({})",
                    out.tiers,
                    if out.alone {
                        "alone, the World dressing off"
                    } else {
                        "with the dressing"
                    }
                ),
                out.tiers > 0,
            );
            probe.check(
                format!(
                    "the Mech stands on the tier's top: its feet at {:.0}, the top {:.0}, the roof {:.0}",
                    out.stood, out.solid_top, out.foot[1]
                ),
                (out.stood - out.solid_top).abs() < 30.0
                    && f64::from(out.solid_top) > out.foot[1] + 100.0,
            );
            probe.check(
                format!(
                    "the tier is drawn to its solid top: {:.0} against {:.0}",
                    out.drawn_top, out.solid_top
                ),
                (out.drawn_top - f64::from(out.solid_top)).abs() < 60.0,
            );
            probe.check(
                format!(
                    "the control: {} pixels change with the dressing set aside",
                    out.differ
                ),
                out.differ > 1_000,
            );
            probe.check(
                format!("{} pictures written", out.written),
                out.written == 2,
            );
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **An actor's target box at four bearings, before and after** (A7, the
/// owner's Q23 of stage 2b): the pictures of [`actor_box_review`], after
/// the gate, written into `MERCS_RENDER_OUT`. Every chassis asked for must
/// be found and drawn twice a bearing; under the original's depth rule no
/// box may sit at the floor. The spread of one target's box over its
/// bearings is printed (the target walks a little between bearings), and
/// the axis rule's floor count beside it, the control.
fn actor_box_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match actor_box_review::run(&mut probe.client) {
        Ok(out) => {
            println!("actor box review: {out:?}");
            probe.check(
                format!("{} of {} chassis found", out.found, out.asked),
                out.asked > 0 && out.found == out.asked,
            );
            probe.check(
                format!("{} pictures written for {} views", out.written, out.views),
                out.views > 0 && out.written == 2 * out.views,
            );
            let depth = 1;
            probe.check(
                format!(
                    "the depth rule: {} of {} boxes at the floor, spread {} px",
                    out.floored[depth], out.on_screen[depth], out.spread[depth]
                ),
                out.on_screen[depth] == out.views && out.floored[depth] == 0,
            );
            println!(
                "actor box review: the axis rule (the control): {} of {} boxes at the floor, spread {} px",
                out.floored[0], out.on_screen[0], out.spread[0]
            );
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **The target's box in a headset's eye at three ranges under each size
/// rule, beside the desktop's** (B8, the owner's Q20 of stage 3): the
/// pictures and `boxes.json` of [`vr_box_review`], after the gate. The
/// chassis asked for must be found and every frame drawn; at each range the
/// head HUD's rule must draw the box smaller than the eye's height rule
/// (today's), the control.
fn vr_box_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match vr_box_review::run(&mut probe.client) {
        Ok(out) => {
            println!("vr box review: {out:?}");
            probe.check("the chassis found", out.found);
            probe.check(
                format!("{} of {} frames written", out.written, out.frames),
                out.frames > 0 && out.written == out.frames,
            );
            let of = |word: &str| out.drawn.iter().find(|(w, _)| w == word).map(|(_, d)| d);
            if let (Some(eye), Some(hud)) = (of("eye"), of("hud")) {
                probe.check(
                    format!(
                        "the head HUD's rule draws the box smaller than the eye's at every range ({hud:?} against {eye:?} degrees)"
                    ),
                    eye.len() == out.ranges && eye.iter().zip(hud).all(|(e, h)| h < e),
                );
            }
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **Classic's HUD in a headset** (B9, the owner's Q4 of stage 4): the
/// pictures and `marks.json` of [`vr_classic_review`], after the gate. The
/// chassis asked for must be found, every frame drawn, and the target seen
/// in some frame (each eye's box is drawn where that eye projects it).
fn vr_classic_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match vr_classic_review::run(&mut probe.client) {
        Ok(out) => {
            println!("vr classic review: {out:?}");
            probe.check("the chassis found", out.found);
            probe.check(
                format!("{} of {} frames written", out.written, out.frames),
                out.frames > 0 && out.written == out.frames,
            );
            probe.check(
                format!("the target seen in {} frames", out.seen),
                out.seen > 0,
            );
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A walk under every flyer, alive and dead** (V9): the log and pictures
/// of [`helicopter_review::run`], after the gate. With a vehicle's pairs at
/// their origins (both builds' frame, both presets' rule) the player never
/// meets a craft drawn off the ground and its wreck stays whole; under
/// `MERCS_PAIR_FRAME=positions` with `MERCS_FLYER_CLASS=rest` (the control,
/// the rules before `RULE` 30) an `AIRCRFTA`, whose frame is on the ground,
/// is met from below and its wreck comes apart 100 m up.
fn helicopter_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match helicopter_review::run(&mut probe.client) {
        Ok(out) => {
            for craft in &out.craft {
                println!("helicopter review: {craft:?}");
            }
            let n = out.craft.len();
            let met = out
                .craft
                .iter()
                .filter(|c| c.met_alive + c.met_dead > 0)
                .count();
            let apart = out.craft.iter().filter(|c| c.scattered).count();
            probe.check(
                format!("{met} of {n} flyers met from the ground, {apart} wrecks came apart"),
                n > 0 && met == 0 && apart == 0,
            );
            println!("helicopter review: {} pictures written", out.written);
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A flyer killed in the air by its head, falling and coming apart**
/// (V10): the log and pictures of [`flyer_fall_review::run`], after the
/// gate. Under the correction (both presets) the wreck reaches the ground,
/// its drawn lowest point on it, and comes apart there, its burn come down
/// with it; under `MERCS_FLYER_WRECKS=hover` (the control, both original
/// builds' rule) it hovers where it died, whole.
fn flyer_fall_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let falls = probe.client.runtime.flyer_wrecks == mercs_sim::flyer_wrecks::FlyerWrecks::Fall;
    match flyer_fall_review::run(&mut probe.client) {
        Ok(out) => {
            println!("flyer fall review: {out:?}");
            if falls {
                probe.check(
                    format!(
                        "{} (class {}) shot down {:.0} up: landed at {:?} at {:.2} a tick, came apart at {:?}, its wreck {:.0} over the ground after, its burn down {:.0}",
                        out.chassis,
                        out.class,
                        out.height,
                        out.landed,
                        out.impact,
                        out.scattered,
                        out.rest_height,
                        out.burn_drop
                    ),
                    out.height > 100.0
                        && out.landed.is_some()
                        // It comes apart where it lands harder than the
                        // landing scatter's threshold, as the original's
                        // wreck does, and lands whole if softer.
                        && if out.impact < mercs_sim::audio::LANDING_SOUND_SPEED {
                            out.scattered.is_some_and(|s| out.landed.is_some_and(|l| s <= l + 1))
                        } else {
                            out.scattered.is_none()
                        }
                        && out.rest_height.abs() < 200.0
                        // Its burn follows it for as long as it burns; one
                        // that falls alive has none.
                        && (out.engine || out.burn_drop
                            > 0.95
                                * out.height.min(
                                    0.5 * mercs_sim::movement::CLASSIC_GRAVITY_MAGNITUDE
                                        * (mercs_sim::effects::WRECK_BURN_TICKS as f32).powi(2),
                                )),
                );
            } else {
                probe.check(
                    format!(
                        "{} (class {}) killed by the head {:.0} up: hovers, {:.0} up after, whole: {}",
                        out.chassis,
                        out.class,
                        out.height,
                        out.rest_height,
                        out.scattered.is_none()
                    ),
                    out.scattered.is_none() && (out.rest_height - out.height).abs() < 1.0,
                );
            }
            println!("flyer fall review: {} pictures written", out.written);
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A helicopter's rotor as it turns** (V11): the frame sequences of
/// [`rotor_review::run`], after the gate, from below, from above and on the
/// wreck; it passes when every frame was written, and under the flipbook
/// when the registry clock moved the rotor's frame over them.
/// [`class2_review::run`], after the gate: one placement's class 2 faces
/// (a rotor craft or a lattice tower) as a frame sequence.
fn class2_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match class2_review::run(&mut probe.client) {
        Ok(out) => probe.check(
            format!(
                "{}'s {} class 2 faces: {} frames written, moved {}",
                out.placement, out.faces, out.written, out.moved
            ),
            out.faces > 0,
        ),
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

fn rotor_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match rotor_review::run(&mut probe.client) {
        Ok(out) => {
            let moved = out.frames_seen.windows(2).any(|pair| pair[0] != pair[1]);
            let flipbook = out.look == Some(mercs_campaign::ruleset::Rotor::Flipbook);
            probe.check(
                format!(
                    "{}'s rotor ({:?}): {} frames written, the registry's frames {:?}",
                    out.chassis,
                    out.look,
                    out.written,
                    {
                        let mut seen = out.frames_seen.clone();
                        seen.dedup();
                        seen
                    }
                ),
                out.written > 0 && (!flipbook || moved),
            );
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **LRMs against a helicopter** (V11): the volleys [`lrm_review::run`]
/// counts to kill the scene's first flyer, after the gate. It passes when
/// the craft dies inside the review (or, held, when its volleys are fired),
/// and, under both builds' splash centre, when a burst reached it from its
/// origin alone.
fn lrm_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match lrm_review::run(&mut probe.client) {
        Ok(out) => {
            let origin = out.centre == Some(mercs_sim::splash_centre::SplashCentre::Origin);
            probe.check(
                format!(
                    "{} killed after {} LRM 15 volleys ({} missiles) in {:?} ticks (held: {:?}), splash centre {:?}; the flyer census [tests, both, position alone, origin alone] {:?}; its centre torso {:?}",
                    out.chassis,
                    out.volleys,
                    out.missiles,
                    out.killed_after,
                    out.held,
                    out.centre,
                    out.census,
                    out.centre_torso
                ),
                (out.killed_after.is_some() || out.held.is_some())
                    && (!origin || out.census[3] > 0),
            );
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A Mech killed in mid-jump** (V11): the log and pictures of
/// [`wreck_fire_review::run`], after the gate. Under both builds' burn the
/// fire stays at the wreck's origin all the way down; under
/// `MERCS_WRECK_BURN=at-death` (the control) it stays where the Mech died.
/// **A Mech walking through a tree, or the player shooting one, the tree
/// toppling** (item 10): the log and pictures of [`tree_break_review::run`],
/// after the gate. Passes when its target broke or caught fire.
fn tree_break_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match tree_break_review::run(&mut probe.client) {
        Ok(out) => {
            probe.check(
                format!(
                    "{} walked through a tree {:.1} m tall at {:?}: the tree broke at tick {:?} ({:?}), its fall x{:.2} the default's, {} broken in all, {} trees burning",
                    out.chassis,
                    out.height / 100.0,
                    out.tree,
                    out.first_break,
                    out.cause,
                    out.pace.unwrap_or(f64::NAN),
                    out.broken,
                    out.burning
                ),
                out.first_break.is_some() || out.burning > 0,
            );
            println!("tree break review: {} pictures written", out.written);
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A burst of debris on the ground** (item 13): the log and pictures of
/// [`debris_review::run`].
fn debris_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match debris_review::run(&mut probe.client) {
        Ok(out) => {
            probe.check(
                format!(
                    "a burst on the ground at {:?}: the pool answered {}, {} cards live, {} throws",
                    out.at, out.spawned, out.cards, out.throws
                ),
                out.cards > 0 || (!out.spawned.is_empty() && !out.spawned.contains("Refused")),
            );
            println!("debris review: {} pictures written", out.written);
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

fn wreck_fire_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match wreck_fire_review::run(&mut probe.client) {
        Ok(out) => {
            let follows = out.rule == Some(mercs_sim::wreck_burn::WreckBurn::Follows);
            probe.check(
                format!(
                    "{} killed in mid-jump: down after {:?} ticks, the wreck down {:.0}, its burn down {:.0}, the burn over its origin {:?} at the death and {:?} down ({:?})",
                    out.chassis,
                    out.down,
                    out.wreck_drop,
                    out.burn_drop,
                    out.burn_over_origin_at_death,
                    out.burn_over_origin_down,
                    out.rule
                ),
                out.down.is_some()
                    && out.wreck_drop > 1_000.0
                    && if follows {
                        (out.burn_drop - out.wreck_drop).abs() < 1.0
                            && out.burn_over_origin_down.is_some_and(|d| d.abs() < 1.0)
                    } else {
                        out.burn_drop.abs() < 1.0
                    },
            );
            println!("wreck fire review: {} pictures written", out.written);
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A head kill on an AI Mech** (V9): the log and pictures of
/// [`helicopter_review::run_head_kill`], after the gate. Under both builds'
/// rule every node the head lists is thrown; under `MERCS_HEAD_THROW=kept`
/// (the control) none is.
fn head_kill_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let thrown_rule = probe.client.runtime.head_throw == mercs_sim::head_throw::HeadThrow::Thrown;
    match helicopter_review::run_head_kill(&mut probe.client) {
        Ok(out) => {
            if let Some((chassis, ticks, listed, thrown)) = &out.head {
                let all = listed.iter().all(|node| thrown.contains(node));
                let none = listed.iter().all(|node| !thrown.contains(node));
                probe.check(
                    format!(
                        "{chassis} killed by the head after {ticks} ticks: {} of {} head nodes thrown",
                        listed.iter().filter(|node| thrown.contains(node)).count(),
                        listed.len()
                    ),
                    if thrown_rule { all } else { none },
                );
            }
            println!("head kill review: {} pictures written", out.written);
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **An emplacement standing, locked and shot down** (A7, the owner's Q24
/// of stage 2b): the log and pictures of [`turret_review`], after the gate.
/// Under the original's rule every turret stands at the start, is held as
/// the target once awake (the missile lock counted), and dies to the
/// player's fire, credited to the player; under the
/// rule before `RULE` version 27 (`MERCS_EMPTY_SECTIONS=lost`, the control)
/// sig2scn1's are wrecks before anything is fired.
fn turret_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match turret_review::run(&mut probe.client) {
        Ok(out) => {
            for turret in &out.turrets {
                println!(
                    "turret review: actor {}: a wreck at the start {}, held {}, locked {}, destroyed at {:?}, the player's {}",
                    turret.actor,
                    turret.wrecked_at_start,
                    turret.held,
                    turret.locked,
                    turret.destroyed_at,
                    turret.credited_to_player
                );
            }
            let n = out.turrets.len();
            let count =
                |f: fn(&turret_review::Turret) -> bool| out.turrets.iter().filter(|t| f(t)).count();
            if out.standing {
                probe.check(
                    format!(
                        "{} of {n} turrets stand at the start",
                        count(|t| !t.wrecked_at_start)
                    ),
                    n > 0 && count(|t| !t.wrecked_at_start) == n,
                );
                // The missile lock also needs a sight line (ADR 0051), which
                // a low wall can take from where the review stands: counted,
                // not required.
                probe.check(
                    format!(
                        "{} of {n} turrets held as the target ({} with the missile lock made)",
                        count(|t| t.held),
                        count(|t| t.held && t.locked)
                    ),
                    count(|t| t.held) == n,
                );
                probe.check(
                    format!(
                        "{} of {n} turrets destroyed by the player's fire",
                        count(|t| t.destroyed_at.is_some() && t.credited_to_player)
                    ),
                    count(|t| t.destroyed_at.is_some() && t.credited_to_player) == n,
                );
            } else {
                println!(
                    "turret review: the control, {} of {n} turrets wrecks at the start",
                    count(|t| t.wrecked_at_start)
                );
            }
            println!("turret review: {} pictures written", out.written);
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **A static's target box under each rule, side by side** (A6, the
/// owner's Q22 of stage 1): the pictures of [`static_box_review`], after the
/// gate, written into `MERCS_RENDER_OUT`. Every static asked for must be
/// found and drawn three times; the boxes' verdicts are printed and written,
/// not judged here, since the comparison is the owner's to make.
fn static_box_review(probe: &mut Probe) {
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    match static_box_review::run(&mut probe.client) {
        Ok(out) => {
            println!("static box review: {out:?}");
            probe.check(
                format!("{} of {} statics found", out.found, out.asked),
                out.asked > 0 && out.found == out.asked,
            );
            probe.check(
                format!("{} pictures written for {} statics", out.written, out.found),
                out.found > 0 && out.written == 3 * out.found,
            );
            for (rule, name) in crate::static_box::Rule::ALL.into_iter().enumerate() {
                println!(
                    "static box review: {}: {} on the screen, {} hold the middle, {} hold the whole",
                    name.word(),
                    out.on_screen[rule],
                    out.middle[rule],
                    out.whole[rule]
                );
            }
        }
        Err(reason) => probe.check(format!("the review ran ({reason})"), false),
    }
}

/// **The dressing changes nothing in play** (D4, ADR 0050): the mission
/// built with the props on and again with them off steps to the same state,
/// checkpoint for checkpoint, through a start-up, a walk and volleys; the
/// simulation's colliders and support are the same; and a volley fired
/// through a tree's trunk flies on past it.
fn dressing(probe: &mut Probe) {
    use crate::flight_record::state_hash;
    let Some(mut twin) = probe.twin.take() else {
        probe.check(
            "the mission builds a second time with the dressing off",
            false,
        );
        return;
    };
    twin.run_log = runlog::RunLog::capturing();
    let placed = probe.client.dressing.as_ref().map_or(0, |d| d.placed());
    // The twin draws the roof tiers alone on a city map under Enhanced's
    // rules (round twelve), which breaks nothing.
    probe.check(
        format!("the dressing is on and placed {placed} props, and off in the twin"),
        placed > 0 && twin.dressing.as_ref().is_none_or(|d| !d.breaks()),
    );
    let (on, off) = (&probe.client.runtime, &twin.runtime);
    probe.check(
        format!(
            "the simulation's world is the same: {} colliders, {} polygons, {} support boxes and {} support polygons with the props on and off",
            on.scenery.len(),
            on.scenery_polygons.len(),
            on.support.boxes().len(),
            on.support.polygons().len()
        ),
        on.scenery.len() == off.scenery.len()
            && on.scenery_polygons.len() == off.scenery_polygons.len()
            && on.support.boxes().len() == off.support.boxes().len()
            && on.support.polygons().len() == off.support.polygons().len(),
    );
    // Side by side: idle to the gate, then a walk, a turn and volleys, the
    // state's hash compared every second.
    let script = |tick: i32| -> ActionState {
        if tick < 1_700 {
            ActionState::default()
        } else if tick < 2_600 {
            ActionState {
                throttle: 1.0,
                turn: if tick < 2_100 { 0.3 } else { -0.2 },
                ..ActionState::default()
            }
        } else {
            ActionState {
                throttle: 0.5,
                fire_all: tick % 200 < 20,
                ..ActionState::default()
            }
        }
    };
    let (mut compared, mut differ) = (0, 0);
    for tick in 0..3_600 {
        let actions = script(tick);
        probe.step(&actions);
        twin.step(&actions);
        twin.leave_cockpit_due();
        if tick % 181 == 180 {
            compared += 1;
            differ += usize::from(state_hash(&probe.client.runtime) != state_hash(&twin.runtime));
        }
    }
    probe.check(
        format!(
            "the state matches with the props on and off at {compared} checkpoints over 20 s ({differ} differ)"
        ),
        compared > 0 && differ == 0,
    );
    // **A shot through a tree**: the nearest tree with nothing the
    // simulation sees for 40 m either side of it, fired at from 40 m.
    let trees = probe
        .client
        .dressing
        .as_ref()
        .map_or_else(Vec::new, |d| d.trees());
    let runtime = &probe.client.runtime;
    let me = runtime.pilots[0].mech.position;
    let clear = |from: Vector3, to: Vector3| {
        runtime.scenery.iter().all(|target| {
            mercs_sim::projectiles::segment_hit(from, to, target, &runtime.scenery_polygons)
                .is_none()
        })
    };
    let mut candidates: Vec<([f64; 3], f64)> = trees
        .into_iter()
        .filter(|(at, height)| at[1].abs() < 1.0 && *height > 500.0)
        .collect();
    candidates.sort_by(|a, b| {
        let d = |t: &[f64; 3]| (t[0] - f64::from(me.x)).hypot(t[2] - f64::from(me.z));
        d(&a.0).total_cmp(&d(&b.0))
    });
    #[allow(clippy::cast_possible_truncation)]
    let chosen = candidates.iter().take(400).find_map(|(at, height)| {
        let tree = Vector3 {
            x: at[0] as f32,
            y: at[1] as f32,
            z: at[2] as f32,
        };
        let (dx, dz) = (tree.x - me.x, tree.z - me.z);
        let length = dx.hypot(dz).max(1.0);
        let (ux, uz) = (dx / length, dz / length);
        let start = Vector3 {
            x: tree.x - ux * 4_000.0,
            y: 0.0,
            z: tree.z - uz * 4_000.0,
        };
        let past = Vector3 {
            x: tree.x + ux * 4_000.0,
            y: 0.0,
            z: tree.z + uz * 4_000.0,
        };
        let lift = |p: Vector3, y: f32| Vector3 { y, ..p };
        let open = [150.0, 400.0, 900.0]
            .iter()
            .all(|&y| clear(lift(start, y), lift(past, y)));
        open.then_some((tree, start, (ux, uz), *height))
    });
    let Some((tree, start, (ux, uz), height)) = chosen else {
        probe.check("a tree with open ground 40 m either side of it", false);
        return;
    };
    probe.place_player(start, tree);
    let fire = ActionState {
        fire_all: true,
        ..ActionState::default()
    };
    // Every player shot's furthest reach past the tree along the line, and
    // how often one was seen inside the trunk's column, below the crown.
    let column = 400.0f32;
    let mut beyond = 0.0f32;
    let mut through = 0usize;
    let source = probe.client.runtime.player_shot_source();
    #[allow(clippy::cast_possible_truncation)]
    let top = height as f32;
    for tick in 0..420 {
        let actions = if tick < 30 {
            fire
        } else {
            ActionState::default()
        };
        probe.step(&actions);
        for shot in probe.client.runtime.projectiles.iter() {
            if shot.source != source {
                continue;
            }
            let (px, pz) = (shot.position.x - tree.x, shot.position.z - tree.z);
            let along = px * ux + pz * uz;
            let across = (px * uz - pz * ux).abs();
            if across < column && shot.position.y < top {
                if along.abs() < column {
                    through += 1;
                }
                beyond = beyond.max(along);
            }
        }
    }
    probe.check(
        format!(
            "a volley fired at a tree {:.0} m tall from 40 m: {through} shot positions inside its trunk's 4 m column, the furthest {:.0} m past it",
            height / 100.0,
            beyond / 100.0
        ),
        through > 0 && beyond > column,
    );
}

// ------------------------------------------------------- the remade sheets

/// A Catapult's eye over its feet, world units: where a level shot's
/// crosshair meets a wall.
const SHEET_EYE: f32 = 1_100.0;

/// **One remade sheet as the flight has it**: its triangles as the GPU
/// world draws them (`world_assets`' own faces, placed by its own
/// arithmetic), and the original's at the same placement as the archive's
/// world holds them, with the original's target for a control ray.
struct DrawnSheet {
    poly: String,
    drawn: Surface,
    original: Vec<[Vector3; 3]>,
    original_target: mercs_sim::projectiles::Target,
    /// The original's own range in the world's polygons, as its target
    /// carried it before the remade collision took its place.
    original_range: mercs_sim::projectiles::PolygonRange,
}

/// **Triangles found by where they are**: a grid of 16 m cells over their
/// footprint, each holding the triangles whose footprint touches it, so a
/// height under a point tests a handful of a sheet's 275,000.
struct Surface {
    triangles: Vec<[Vector3; 3]>,
    low: [f32; 2],
    high: [f32; 2],
    columns: usize,
    cells: Vec<Vec<u32>>,
}

/// A [`Surface`]'s cell, world units.
const SURFACE_CELL: f32 = 1_600.0;

impl Surface {
    fn new(triangles: Vec<[Vector3; 3]>) -> Self {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in triangles.iter().flatten() {
            low = [low[0].min(p.x), low[1].min(p.z)];
            high = [high[0].max(p.x), high[1].max(p.z)];
        }
        let columns = ((high[0] - low[0]) / SURFACE_CELL) as usize + 1;
        let rows = ((high[1] - low[1]) / SURFACE_CELL) as usize + 1;
        let mut cells = vec![Vec::new(); columns * rows];
        let cell = |v: f32, origin: f32| ((v - origin) / SURFACE_CELL) as usize;
        for (index, t) in triangles.iter().enumerate() {
            let (x0, x1) = (
                t[0].x.min(t[1].x).min(t[2].x),
                t[0].x.max(t[1].x).max(t[2].x),
            );
            let (z0, z1) = (
                t[0].z.min(t[1].z).min(t[2].z),
                t[0].z.max(t[1].z).max(t[2].z),
            );
            for r in cell(z0, low[1])..=cell(z1, low[1]) {
                for c in cell(x0, low[0])..=cell(x1, low[0]) {
                    cells[r * columns + c].push(index as u32);
                }
            }
        }
        Self {
            triangles,
            low,
            high,
            columns,
            cells,
        }
    }

    /// The highest surface over `(x, z)` at or below `below`.
    fn height(&self, x: f32, z: f32, below: f32) -> Option<f32> {
        self.height_stood(x, z, below, false)
    }

    /// The highest surface over `(x, z)` at or below `below` that the support
    /// stands on: with `from_above` (W15's rule), only a face whose plane
    /// faces up.
    fn height_stood(&self, x: f32, z: f32, below: f32, from_above: bool) -> Option<f32> {
        if x < self.low[0] || x > self.high[0] || z < self.low[1] || z > self.high[1] {
            return None;
        }
        let c = ((x - self.low[0]) / SURFACE_CELL) as usize;
        let r = ((z - self.low[1]) / SURFACE_CELL) as usize;
        let near: Vec<[Vector3; 3]> = self.cells[r * self.columns + c]
            .iter()
            .map(|&i| self.triangles[i as usize])
            .collect();
        surface_at(&near, x, z, below, from_above)
    }
}

fn to_vector(p: mercs_render::math::Vec3) -> Vector3 {
    Vector3 {
        x: p.x,
        y: p.y,
        z: p.z,
    }
}

/// The highest of `triangles`' surfaces over `(x, z)` at or below `below`,
/// interpolated as the support interpolates a polygon; with `from_above`,
/// only a face whose plane faces up (negative `area`), as the support's
/// `polygon_height_at` judges it under W15's rule.
fn surface_at(
    triangles: &[[Vector3; 3]],
    x: f32,
    z: f32,
    below: f32,
    from_above: bool,
) -> Option<f32> {
    let mut best: Option<f32> = None;
    for [a, b, c] in triangles {
        if x < a.x.min(b.x).min(c.x)
            || x > a.x.max(b.x).max(c.x)
            || z < a.z.min(b.z).min(c.z)
            || z > a.z.max(b.z).max(c.z)
        {
            continue;
        }
        let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
        if area.abs() < f32::EPSILON || (from_above && area >= 0.0) {
            continue;
        }
        let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
        let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
        let w = 1.0 - u - v;
        if u < 0.0 || v < 0.0 || w < 0.0 {
            continue;
        }
        let h = u * a.y + v * b.y + w * c.y;
        if h <= below && best.is_none_or(|best| h > best) {
            best = Some(h);
        }
    }
    best
}

/// A triangle's unit normal by its winding (the side a shot meets).
fn facing(t: &[Vector3; 3]) -> Vector3 {
    let [a, b, c] = t;
    let (e1, e2) = (
        [b.x - a.x, b.y - a.y, b.z - a.z],
        [c.x - a.x, c.y - a.y, c.z - a.z],
    );
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2])
        .sqrt()
        .max(f32::MIN_POSITIVE);
    Vector3 {
        x: n[0] / length,
        y: n[1] / length,
        z: n[2] / length,
    }
}

fn centre(t: &[Vector3; 3]) -> Vector3 {
    Vector3 {
        x: (t[0].x + t[1].x + t[2].x) / 3.0,
        y: (t[0].y + t[1].y + t[2].y) / 3.0,
        z: (t[0].z + t[1].z + t[2].z) / 3.0,
    }
}

fn along(from: Vector3, direction: Vector3, distance: f32) -> Vector3 {
    Vector3 {
        x: from.x + direction.x * distance,
        y: from.y + direction.y * distance,
        z: from.z + direction.z * distance,
    }
}

impl Probe {
    /// **The remade sheets the flight draws**, as checks: the lever drew
    /// them, and the flight collides with them (no target in the runtime is
    /// the original's for their placements any more).
    fn remade_sheets(&mut self) -> Vec<DrawnSheet> {
        let Some(matched) = self.client.world_assets.clone() else {
            self.check(
                format!(
                    "the world's remade assets are drawn ({}=remade, {} the packages)",
                    crate::world_assets::LEVER,
                    crate::world_assets::DIR_LEVER
                ),
                false,
            );
            return Vec::new();
        };
        let world = &self.client.world;
        let mut sheets = Vec::new();
        for substitute in matched.substitutes.iter().filter(|s| s.package.sheet) {
            let Some(index) = world
                .scenery_keys
                .iter()
                .position(|key| *key == substitute.placement)
            else {
                continue;
            };
            let target = world.scenery[index];
            let Some(range) = target.polygons else {
                continue;
            };
            let start = range.start as usize;
            sheets.push(DrawnSheet {
                poly: substitute.package.poly.clone(),
                drawn: Surface::new(
                    substitute
                        .faces()
                        .iter()
                        .map(|f| [0, 1, 2].map(|c| to_vector(f.positions[c])))
                        .collect(),
                ),
                original: world.scenery_polygons[start..start + range.count as usize].to_vec(),
                // Its range rebased onto `original`, which holds only its own.
                original_target: mercs_sim::projectiles::Target {
                    polygons: Some(mercs_sim::projectiles::PolygonRange {
                        start: 0,
                        count: range.count,
                    }),
                    ..target
                },
                original_range: range,
            });
        }
        // **By the original's own range, not the rebased one**: every
        // rebased range starts at 0, so a sheet whose triangle count was
        // that of the scene's first scenery target read as not in place
        // (`TLAMTNJB` beside `TLAMTNAA`, 158 each, on dom1, med1 and myb1).
        let swapped = sheets
            .iter()
            .filter(|s| {
                !self
                    .client
                    .runtime
                    .scenery
                    .iter()
                    .any(|t| t.polygons == Some(s.original_range))
            })
            .count();
        self.check(
            format!(
                "{} remade sheets drawn, {swapped} of them in place of the original's collision",
                sheets.len()
            ),
            !sheets.is_empty() && swapped == sheets.len(),
        );
        sheets
    }

    /// The nearest a segment meets the runtime's scenery, as a shot would.
    fn nearest_hit(&self, from: Vector3, to: Vector3) -> Option<f32> {
        let runtime = &self.client.runtime;
        runtime
            .scenery
            .iter()
            .enumerate()
            .filter(|(i, _)| !runtime.scenery_removed.contains(i))
            .filter_map(|(_, t)| {
                mercs_sim::projectiles::segment_hit(from, to, t, &runtime.scenery_polygons)
            })
            .map(|hit| hit.distance)
            .min_by(f32::total_cmp)
    }
}

/// **A Mech stands on a remade sheet at its drawn height** (W5): over every
/// sheet, every 16 m, the support under the drawn surface is the drawn
/// surface; and dropped onto the walkable spot where the carving took the
/// most from the original's surface, the Mech lands on the drawn surface,
/// where the original would have held it metres up in the air.
fn sheet_stand(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    let sheets = probe.remade_sheets();
    if sheets.is_empty() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let step = 1_600.0;
    let (mut points, mut equal, mut largest, mut carve_most) = (0usize, 0usize, 0.0f32, 0.0f32);
    // The walkable spot carved deepest, and by how much.
    let mut deepest: Option<(Vector3, f32)> = None;
    // The drawn surface as the support takes it: under W15's rule (both
    // builds') an overhang's downward face holds nothing up, so the support
    // under one is the surface below it, not the overhang.
    let from_above = probe.client.runtime.support.from_above();
    for sheet in &sheets {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in sheet.drawn.triangles.iter().flatten() {
            lo = [lo[0].min(p.x), lo[1].min(p.z)];
            hi = [hi[0].max(p.x), hi[1].max(p.z)];
        }
        let columns = ((hi[0] - lo[0]) / step) as i32;
        let rows = ((hi[1] - lo[1]) / step) as i32;
        for j in 0..=rows {
            for i in 0..=columns {
                let (x, z) = (lo[0] + i as f32 * step, lo[1] + j as f32 * step);
                let Some(drawn) = sheet.drawn.height_stood(x, z, f32::MAX, from_above) else {
                    continue;
                };
                // Only where the sheet is the highest surface the support
                // could find there (no structure's box over it).
                let support = probe.client.runtime.support.height_at(x, z, drawn);
                if support > drawn + 1.0 {
                    continue;
                }
                points += 1;
                let difference = (support - drawn).abs();
                largest = largest.max(difference);
                equal += usize::from(difference <= 1.0);
                let original = surface_at(&sheet.original, x, z, f32::MAX, false);
                let carved = original.map_or(0.0, |o| o - drawn);
                carve_most = carve_most.max(carved);
                // Walkable, and the drawn surface round it too.
                let flat = [(400.0, 0.0), (-400.0, 0.0), (0.0, 400.0), (0.0, -400.0)]
                    .iter()
                    .all(|(dx, dz)| {
                        sheet
                            .drawn
                            .height(x + dx, z + dz, f32::MAX)
                            .is_some_and(|h| (h - drawn).abs() < 400.0 * 0.5)
                    });
                if flat && carved > deepest.map_or(100.0, |(_, c)| c) {
                    deepest = Some((Vector3 { x, y: drawn, z }, carved));
                }
            }
        }
    }
    probe.check(
        format!(
            "over {points} points of the drawn sheets, every 16 m, the support is the drawn surface at {equal} \
             (largest difference {largest:.2} cm); the original's surface stood up to {:.1} m above it",
            carve_most / 100.0
        ),
        points > 100 && equal == points,
    );
    let Some((spot, carved)) = deepest else {
        probe.check("a walkable spot the carving lowered by a metre", false);
        return;
    };
    let landed_before = probe.count("the player lands");
    let up = Vector3 {
        y: spot.y + 400.0,
        ..spot
    };
    probe.place_player(
        up,
        Vector3 {
            z: up.z + 1.0,
            ..up
        },
    );
    probe.client.runtime.pilots[0].mech.supported = false;
    probe.client.runtime.pilots[0].mech.motion_y.velocity = -5.0;
    let idle = ActionState::default();
    for _ in 0..1_000 {
        probe.step(&idle);
        if probe.count("the player lands") > landed_before {
            break;
        }
    }
    probe.run(60, &idle);
    let at = probe.client.runtime.pilots[0].mech.position;
    let line = probe
        .lines()
        .iter()
        .filter(|l| l.contains("the player lands"))
        .nth(landed_before)
        .cloned()
        .unwrap_or_default();
    probe.check(
        format!(
            "dropped on the drawn surface at {:.0}, {:.1} m under the original's, it lands: {}",
            spot.y,
            carved / 100.0,
            line.trim()
        ),
        !line.is_empty(),
    );
    let drawn_here = sheets
        .iter()
        .filter_map(|s| s.drawn.height(at.x, at.z, at.y + 100.0))
        .max_by(f32::total_cmp);
    probe.check(
        format!(
            "and stands at {:.1} on the drawn surface at {} (the original's {:.1} m above it)",
            at.y,
            drawn_here.map_or("nothing".to_owned(), |h| format!("{h:.1}")),
            carved / 100.0
        ),
        drawn_here.is_some_and(|h| (at.y - h).abs() <= 5.0),
    );
}

/// **A shot stops on the drawn surface** (W5): where the carving is
/// deepest, a ray cast at the sheet as a shot is cast meets the drawn
/// surface, where the same ray against the original's target stops on the
/// original's surface in front of it; and the player's own shots, fired
/// level from 60 m at the deepest carving at a cockpit's height, fly past
/// the original's surface into the gully and stop on the drawn one.
fn sheet_shot(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    let sheets = probe.remade_sheets();
    if sheets.is_empty() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let back = 4_000.0;
    // A point on the drawn surface carved behind the original's: the
    // sheet, the point, the original's surface in front of it along the
    // original's facing, that facing, and the depth between them.
    #[derive(Clone, Copy)]
    struct Carving {
        sheet: usize,
        drawn: Vector3,
        original: Vector3,
        facing: Vector3,
        depth: f32,
    }
    let mut deepest: Option<Carving> = None;
    let mut level: Option<Carving> = None;
    let floor = probe.client.runtime.pilots[0].mech.position.y.max(0.0);
    for (s, sheet) in sheets.iter().enumerate() {
        for t in sheet.drawn.triangles.iter().step_by(37) {
            let n = facing(t);
            let c = centre(t);
            // Back along the drawn face's own facing to the original's
            // surface, taken only where the two face nearly alike, so the
            // depth is the carving's and not a glancing chord.
            let Some(hit) = mercs_sim::projectiles::segment_hit(
                along(c, n, back),
                along(c, n, -100.0),
                &sheet.original_target,
                &sheet.original,
            ) else {
                continue;
            };
            let o = hit.normal;
            // Undersides and overhangs face down; a carving faces out.
            if n.y < -0.3 || n.x * o.x + n.y * o.y + n.z * o.z < 0.95 {
                continue;
            }
            let original = along(c, n, back - hit.distance);
            let depth =
                (original.x - c.x) * o.x + (original.y - c.y) * o.y + (original.z - c.z) * o.z;
            let carving = Carving {
                sheet: s,
                drawn: c,
                original,
                facing: o,
                depth,
            };
            if deepest.is_none_or(|d| depth > d.depth) {
                deepest = Some(carving);
            }
            if o.y.abs() < 0.3
                && (SHEET_EYE - 300.0..SHEET_EYE + 300.0).contains(&(c.y - floor))
                && level.is_none_or(|d| depth > d.depth)
            {
                level = Some(carving);
            }
        }
    }
    let Some(d) = deepest else {
        probe.check("a drawn surface carved behind the original's", false);
        return;
    };
    let out = along(d.drawn, d.facing, back);
    let hit = probe.nearest_hit(out, along(d.drawn, d.facing, -100.0));
    let original = mercs_sim::projectiles::segment_hit(
        out,
        along(d.drawn, d.facing, -100.0),
        &sheets[d.sheet].original_target,
        &sheets[d.sheet].original,
    )
    .map_or(f32::NAN, |h| h.distance);
    probe.check(
        format!(
            "a ray at {}'s deepest carving, {:.1} m behind the original's surface, stops {} m out, on the drawn surface; against the original's it stops {:.2} m out",
            sheets[d.sheet].poly,
            d.depth / 100.0,
            hit.map_or("never".to_owned(), |h| format!("{:.2}", (back - h) / 100.0)),
            (back - original) / 100.0
        ),
        d.depth > 1_500.0 && hit.is_some_and(|h| (h - back).abs() <= 50.0),
    );
    // The player's shots, fired level from 60 m at the deepest carving at
    // its cockpit's height.
    let Some(d) = level else {
        probe.check("a carving at a cockpit's height", false);
        return;
    };
    let standoff = 6_000.0;
    let horizontal = (d.facing.x * d.facing.x + d.facing.z * d.facing.z)
        .sqrt()
        .max(f32::MIN_POSITIVE);
    let (hx, hz) = (d.facing.x / horizontal, d.facing.z / horizontal);
    let (x, z) = (d.drawn.x + hx * standoff, d.drawn.z + hz * standoff);
    let ground = probe.client.runtime.support.height_at(x, z, floor);
    probe.place_player(
        Vector3 { x, y: ground, z },
        Vector3 {
            x: d.drawn.x,
            y: ground,
            z: d.drawn.z,
        },
    );
    probe.client.runtime.pilots[0].mech.supported = true;
    probe.client.runtime.pilots[0].cockpit_view = true;
    // How far a point is behind the original's surface there.
    let behind = |p: Vector3| {
        (d.original.x - p.x) * d.facing.x
            + (d.original.y - p.y) * d.facing.y
            + (d.original.z - p.z) * d.facing.z
    };
    let source = probe.client.runtime.player_shot_source();
    let fire = ActionState {
        fire_all: true,
        ..ActionState::default()
    };
    let (mut seen, mut past, mut deepest_past) = (0usize, 0usize, 0.0f32);
    for tick in 0..900 {
        let actions = if tick < 600 {
            fire
        } else {
            ActionState::default()
        };
        probe.step(&actions);
        for shot in probe.client.runtime.projectiles.iter() {
            if shot.source != source
                || (shot.position.x - d.drawn.x).hypot(shot.position.z - d.drawn.z) >= 2_000.0
            {
                continue;
            }
            seen += 1;
            let depth = behind(shot.position);
            if depth > 0.0 {
                past += 1;
                deepest_past = deepest_past.max(depth);
            }
        }
    }
    probe.check(
        format!(
            "fired level from {:.0} m at {}'s carving {:.1} m behind the original's surface at a cockpit's height: {seen} sightings within 20 m, \
             {past} past the original's surface, the deepest {:.1} m behind it",
            standoff / 100.0,
            sheets[d.sheet].poly,
            d.depth / 100.0,
            deepest_past / 100.0
        ),
        d.depth > 300.0 && past > 0 && deepest_past > 100.0 && deepest_past <= d.depth + 100.0,
    );
}

/// `MERCS_SHEET_BORE=<x0>,<z0>,<x1>,<z1>,<half width>,<crown>`: a bore
/// through a remade sheet for [`sheet_bore`], world units: the feet of its
/// two portals on its middle line, its half width at the floor and its
/// roof's height at the middle.
pub const SHEET_BORE_LEVER: &str = "MERCS_SHEET_BORE";

/// **A Mech in a bore** (med1scn1's road under range A; the owner's
/// checklists 27 and 29: "a tunnel through range A for the road", "I'd
/// like to make the tunnel real"), flown and not read off the mesh:
///
/// - **through it**: walked at full throttle from 60 m outside one portal
///   to 60 m outside the other, along the middle and along a line each side
///   at 55% of the half width, each way. The Mech arrives, its feet never
///   leave the floor's height by more than half a metre, and it meets no
///   wall;
/// - **held by the walls**: from the middle of the bore's length, walked
///   at each wall for six seconds. Its middle stays inside the half width
///   and on the floor;
/// - **held by the roof**: from the middle and from 3 m inside each
///   portal near a wall, the jets held for eight seconds and then let go
///   for eight. Its feet never rise past the crown, it comes down on the
///   floor inside the bore, and is never put on the mountain;
/// - **held by the headwall**: walked from the cutting at the rock beside
///   each mouth. It stops at the headwall, on the floor.
///
/// Named only: it moves the player and needs its lever.
fn sheet_bore(probe: &mut Probe) {
    let Some(values) = std::env::var(SHEET_BORE_LEVER).ok().and_then(|v| {
        let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        (n.len() == 6).then_some(n)
    }) else {
        probe.check(
            format!("{SHEET_BORE_LEVER} names a bore: x0,z0,x1,z1,half width,crown"),
            false,
        );
        return;
    };
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let (x0, z0, x1, z1, half, crown) = (
        values[0], values[1], values[2], values[3], values[4], values[5],
    );
    let length = (x1 - x0).hypot(z1 - z0);
    let (ax, az) = ((x1 - x0) / length, (z1 - z0) / length);
    // A point `u` along the bore from the first portal and `w` across it.
    let at = |u: f32, w: f32| (x0 + ax * u - az * w, z0 + az * u + ax * w);
    let along = |x: f32, z: f32| {
        (
            (x - x0) * ax + (z - z0) * az,
            -(x - x0) * az + (z - z0) * ax,
        )
    };
    let floor = {
        let (x, z) = at(length * 0.5, 0.0);
        probe.client.runtime.support.height_at(x, z, 0.0)
    };
    let spot = |u: f32, w: f32| {
        let (x, z) = at(u, w);
        Spot { x, z, h: floor }
    };
    // One run: the player placed at `from` facing `to`, `actions` held for
    // `ticks` or until it is within 4 m of `to`. What it did: where it
    // ended (u, w, y), its feet's lowest and highest, the farthest it got
    // across the bore, the walls it met and its landings.
    struct Run {
        end: (f32, f32, f32),
        low: f32,
        high: f32,
        widest: f32,
        walls: usize,
        landings: usize,
        ticks: i32,
    }
    let fly =
        |probe: &mut Probe, from: Spot, to: Spot, phases: &[(ActionState, i32)], arrive: bool| {
            probe.place_player(from.at(from.h), to.at(to.h));
            probe.client.runtime.pilots[0].mech.supported = true;
            let (walls, landings) = (probe.player_walls(), probe.count("the player lands"));
            let mut run = Run {
                end: (0.0, 0.0, 0.0),
                low: f32::MAX,
                high: f32::MIN,
                widest: 0.0,
                walls: 0,
                landings: 0,
                ticks: 0,
            };
            'phases: for (actions, ticks) in phases {
                for _ in 0..*ticks {
                    probe.step(actions);
                    run.ticks += 1;
                    let me = probe.client.runtime.pilots[0].mech.position;
                    let (u, w) = along(me.x, me.z);
                    run.low = run.low.min(me.y);
                    run.high = run.high.max(me.y);
                    if (0.0..=length).contains(&u) {
                        run.widest = run.widest.max(w.abs());
                    }
                    run.end = (u, w, me.y);
                    if arrive && (me.x - to.x).hypot(me.z - to.z) <= 400.0 {
                        break 'phases;
                    }
                }
            }
            run.walls = probe.player_walls() - walls;
            run.landings = probe.count("the player lands") - landings;
            run
        };
    let walk = ActionState {
        throttle: 1.0,
        ..ActionState::default()
    };
    let idle = ActionState::default();
    let jets = ActionState {
        jump: true,
        ..ActionState::default()
    };
    let metres = |v: f32| v / 100.0;
    // Through it, each way, on three lines.
    let outside = 6_000.0;
    for w in [0.0, 0.55 * half, -0.55 * half] {
        for (from, to) in [(-outside, length + outside), (length + outside, -outside)] {
            let run = fly(probe, spot(from, w), spot(to, w), &[(walk, 20_000)], true);
            let arrived = (run.end.0 - to).abs() <= 500.0;
            probe.check(
                format!(
                    "walked through the bore {:.0} m off its middle from {:.0} m to {:.0} m along it: ended at {:.1} m \
                     after {} ticks, its feet from {:.2} to {:.2} m over the floor, {:.1} m off the middle at most \
                     inside, {} walls met, {} landings",
                    metres(w),
                    metres(from),
                    metres(to),
                    metres(run.end.0),
                    run.ticks,
                    metres(run.low - floor),
                    metres(run.high - floor),
                    metres(run.widest),
                    run.walls,
                    run.landings
                ),
                arrived
                    && (run.low - floor).abs() <= 50.0
                    && (run.high - floor).abs() <= 50.0
                    && run.widest < half
                    && run.walls == 0
                    && run.landings == 0,
            );
        }
    }
    // Held by the walls.
    for side in [1.0f32, -1.0] {
        let run = fly(
            probe,
            spot(length * 0.5, 0.0),
            spot(length * 0.5, side * (half + 6_000.0)),
            &[(walk, 1_090)],
            false,
        );
        probe.check(
            format!(
                "walked at the bore's wall from its middle for six seconds: ended {:.1} m across it (the wall \
                 at {:.1} m), its feet from {:.2} to {:.2} m over the floor, {} walls met",
                metres(run.end.1),
                metres(side * half),
                metres(run.low - floor),
                metres(run.high - floor),
                run.walls
            ),
            run.end.1.abs() < half
                && run.widest < half
                && (run.high - floor).abs() <= 50.0
                && (run.low - floor).abs() <= 50.0,
        );
    }
    // Held by the roof.
    for (name, u, w) in [
        ("the middle of the bore", length * 0.5, 0.0),
        (
            "3 m inside the first portal, near the wall",
            300.0,
            0.6 * half,
        ),
        (
            "3 m inside the second portal, near the wall",
            length - 300.0,
            -0.6 * half,
        ),
    ] {
        let run = fly(
            probe,
            spot(u, w),
            spot(u + 1_000.0, w),
            &[(jets, 1_450), (idle, 1_450)],
            false,
        );
        probe.check(
            format!(
                "the jets held for eight seconds at {name}: its feet rose {:.1} m (the crown at {:.1} m), and \
                 it ended {:.2} m over the floor, {:.1} m along the bore and {:.1} m across it",
                metres(run.high - floor),
                metres(crown),
                metres(run.end.2 - floor),
                metres(run.end.0),
                metres(run.end.1)
            ),
            run.high - floor < crown
                && run.high - floor > 100.0
                && (run.end.2 - floor).abs() <= 50.0
                && run.end.1.abs() < half
                && (0.0..=length).contains(&run.end.0),
        );
    }
    // Held by the headwall, beside each mouth.
    for (from, to, inside) in [
        (-3_000.0, 4_000.0, 1.0f32),
        (length + 3_000.0, length - 4_000.0, -1.0),
    ] {
        let w = half + 100.0;
        let run = fly(probe, spot(from, w), spot(to, w), &[(walk, 1_090)], false);
        let foot = if inside > 0.0 { 0.0 } else { length };
        let past = (run.end.0 - foot) * inside;
        probe.check(
            format!(
                "walked from the cutting at the rock beside the mouth, {:.1} m off the middle: stopped {:.1} m \
                 short of the headwall's foot, its feet from {:.2} to {:.2} m over the floor, {} walls met",
                metres(w),
                metres(-past),
                metres(run.low - floor),
                metres(run.high - floor),
                run.walls
            ),
            past < 0.0 && (run.high - floor).abs() <= 50.0 && run.walls > 0,
        );
    }
}

/// The facing a Mech's feet may meet and still be on the ground, not
/// against a wall (`mercs_sim::collision::GROUND_CONTACT_NORMAL_Y`, 45°).
const GROUND_FACET_Y: f32 = mercs_sim::collision::GROUND_CONTACT_NORMAL_Y;

/// **Walking up a sheet's slope and over its border onto the relief**
/// (W5): the greatest climb from the relief onto a remade sheet whose every
/// drawn facet underfoot, every metre, is ground to a Mech's feet (under
/// 45°), walked up at full throttle and back down. The Mech follows the
/// drawn surface and the relief beyond its border, never leaves the
/// ground, meets no wall and takes no landing. How much of each sheet's
/// upward surface is too steep to be ground is reported: the carving's
/// steps and gullies are walls to a Mech that walks into them.
fn sheet_climb(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    let sheets = probe.remade_sheets();
    if sheets.is_empty() {
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    // The share of each sheet's upward-facing surface, by area seen from
    // above, that is ground: drawn and original.
    let ground_share = |triangles: &[[Vector3; 3]]| {
        let (mut up, mut ground) = (0.0f64, 0.0f64);
        for t in triangles {
            let n = facing(t);
            if n.y <= 0.0 {
                continue;
            }
            let [a, b, c] = t;
            let area =
                f64::from(((b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z)).abs()) * 0.5;
            up += area;
            if n.y > GROUND_FACET_Y {
                ground += area;
            }
        }
        if up > 0.0 { ground / up } else { 0.0 }
    };
    let shares: Vec<String> = sheets
        .iter()
        .map(|s| {
            format!(
                "{} {:.0}% (the original's {:.0}%)",
                s.poly,
                ground_share(&s.drawn.triangles) * 100.0,
                ground_share(&s.original) * 100.0
            )
        })
        .collect();
    probe.check(
        format!(
            "the share of each sheet's upward surface a Mech's feet meet as ground: {}",
            shares.join(", ")
        ),
        true,
    );
    let step = 400.0;
    let beyond = 4_000.0;
    let before = (beyond / step) as usize;
    // (outside on the relief, on the sheet, the rise, the steepest step, the
    // route's height 4 m short of the top, where the walk stops).
    let mut candidates: Vec<(Spot, Spot, f32, f32, f32)> = Vec::new();
    let (mut routes, mut walled) = (0usize, 0usize);
    for sheet in &sheets {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in sheet.drawn.triangles.iter().flatten() {
            lo = [lo[0].min(p.x), lo[1].min(p.z)];
            hi = [hi[0].max(p.x), hi[1].max(p.z)];
        }
        let (cx, cz) = ((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5);
        let reach = (hi[0] - lo[0]).max(hi[1] - lo[1]) * 0.75;
        for k in 0..64 {
            let angle = k as f32 * std::f32::consts::PI / 32.0;
            let (dx, dz) = (angle.sin(), angle.cos());
            // From outside the sheet inward, every 4 m: the support, and
            // whether it is the drawn sheet's surface.
            let samples = (reach / step) as i32;
            let mut path: Vec<(f32, f32, f32, bool)> = Vec::new();
            for s in 0..=samples {
                let d = reach - s as f32 * step;
                let (x, z) = (cx + dx * d, cz + dz * d);
                let on = sheet.drawn.height(x, z, f32::MAX);
                let h = probe
                    .client
                    .runtime
                    .support
                    .height_at(x, z, on.unwrap_or(0.0));
                path.push((x, z, h, on.is_some_and(|o| (o - h).abs() <= 1.0)));
            }
            // The first sample on the sheet, with 40 m of ground before it.
            let Some(border) = path.iter().position(|p| p.3) else {
                continue;
            };
            if border < before {
                continue;
            }
            let first = border - before;
            // Onto the sheet while the ground underfoot never rises or falls
            // faster than 45° (a facet steeper is a wall to a Mech's feet),
            // every 25 cm along the line and along two beside it 2.5 m off,
            // a Mech's breadth: at most 120 m.
            let support =
                |x: f32, z: f32, near: f32| probe.client.runtime.support.height_at(x, z, near);
            let walkable = |a: (f32, f32, f32, bool), b: (f32, f32, f32, bool)| {
                [-250.0f32, 0.0, 250.0].iter().all(|side| {
                    let (sx, sz) = (dz * side, -dx * side);
                    let mut last = support(a.0 + sx, a.1 + sz, a.2);
                    (1..=16).all(|m| {
                        let f = m as f32 / 16.0;
                        let (x, z) = (a.0 + (b.0 - a.0) * f + sx, a.1 + (b.1 - a.1) * f + sz);
                        let h = support(x, z, last);
                        let ok = (h - last).abs() < step / 16.0;
                        last = h;
                        ok
                    })
                })
            };
            if !path[first..=border]
                .windows(2)
                .all(|w| walkable(w[0], w[1]))
            {
                continue;
            }
            let mut end = border;
            while end + 1 < path.len()
                && path[end + 1].3
                && end + 1 - border <= 30
                && walkable(path[end], path[end + 1])
            {
                end += 1;
            }
            routes += 1;
            if end - border < 5 {
                walled += 1;
                continue;
            }
            // The climb is to the route's highest point: a ring's rim is
            // walked over and on down into its bowl (lut1scn1's craters,
            // their pits under the floor), and a route that ended there
            // rose nothing and gave no climb at all.
            let end = (border..=end)
                .max_by(|a, b| path[*a].2.total_cmp(&path[*b].2))
                .unwrap_or(end);
            if end == border {
                continue;
            }
            let steepest = path[first..=end]
                .windows(2)
                .map(|w| (w[1].2 - w[0].2).abs() / step)
                .fold(0.0f32, f32::max);
            if steepest > 0.7 {
                continue;
            }
            let rise = path[end].2 - path[first].2;
            if rise > 300.0 {
                let spot = |p: &(f32, f32, f32, bool)| Spot {
                    x: p.0,
                    z: p.1,
                    h: p.2,
                };
                candidates.push((
                    spot(&path[first]),
                    spot(&path[end]),
                    rise,
                    steepest,
                    path[end - 1].2,
                ));
            }
        }
    }
    // **Tried by walking them**, the greatest rise first: a carved face can
    // stop a Mech's body where the ground under its feet would carry it, so
    // the route is the first a Mech is seen to climb, and how many stopped
    // it is said.
    candidates.sort_by(|a, b| b.2.total_cmp(&a.2));
    let tries = candidates.len().min(12);
    let mut stopped = 0usize;
    let mut climbed = None;
    for &(low, high, rise, steepest, short) in candidates.iter().take(tries) {
        let length = (high.x - low.x).hypot(high.z - low.z);
        let (walls, landed) = (probe.player_walls(), probe.count("the player lands"));
        let reached = probe.walk(low, high, length - 400.0, 3_000);
        let at = probe.client.runtime.pilots[0].mech.position;
        // The walk stops 4 m short of the top, so its feet are held to the
        // route's height there, not to the top's: a route whose last 4 m
        // rise more than 1.5 m is climbed as any other.
        let on_top = reached >= length - 400.0
            && (at.y - short).abs() <= 150.0
            && (at.x - high.x).hypot(at.z - high.z) <= 800.0;
        // `MERCS_PROBE_TRACE=1`: what each try came to (sig2scn1's four mesas
        // made anew stopped all twelve, and the one line said nothing of
        // where or by what).
        if std::env::var("MERCS_PROBE_TRACE").is_ok() {
            println!(
                "sheet-climb try: from {:.0},{:.0} at {:.1} m to {:.0},{:.0} at {:.1} m (rise {:.1} m, steepest {:.2}): \
                 walked {:.1} of {:.1} m, stands at {:.0},{:.0} at {:.1} m (the route's height there {:.1} m), \
                 {} walls met, {} landings",
                low.x / 100.0,
                low.z / 100.0,
                low.h / 100.0,
                high.x / 100.0,
                high.z / 100.0,
                high.h / 100.0,
                rise / 100.0,
                steepest,
                reached / 100.0,
                (length - 400.0) / 100.0,
                at.x / 100.0,
                at.z / 100.0,
                at.y / 100.0,
                short / 100.0,
                probe.player_walls() - walls,
                probe.count("the player lands") - landed
            );
        }
        if on_top && probe.player_walls() == walls && probe.count("the player lands") == landed {
            climbed = Some((low, high, rise, steepest));
            break;
        }
        stopped += 1;
    }
    probe.check(
        format!(
            "of the {tries} greatest climbs of three metres from the relief onto the sheets, walked, \
             {stopped} stopped short of the top ({walled} of {routes} bearings onto the sheets \
             meet ground steeper than 45° within 20 m of the border)"
        ),
        climbed.is_some(),
    );
    let Some((low, high, rise, steepest)) = climbed else {
        return;
    };
    let length = (high.x - low.x).hypot(high.z - low.z);
    for (what, from, to) in [("up", low, high), ("down", high, low)] {
        let landed = probe.count("the player lands");
        let walls = probe.player_walls();
        let hard = probe.count("hard landing");
        let grounds = probe.count("the player's ground is");
        let reached = probe.walk(from, to, length - 400.0, 3_000);
        let at = probe.client.runtime.pilots[0].mech.position;
        let support = probe.client.runtime.support.height_at(at.x, at.z, at.y);
        // What is drawn under it where the walk stops, 4 m short of the
        // route's end: a sheet's drawn surface, and on the way down the
        // relief where no sheet lies under it. **The walk down may stop
        // still on the sheet's foot** (rog1, med1 and myb1: 1.4 to 5.4 m up
        // it), where the relief under the footprint is flat; the probe held
        // the feet to that relief and failed a Mech standing on its ground.
        let on_sheet = sheets
            .iter()
            .filter_map(|s| s.drawn.height(at.x, at.z, at.y + 100.0))
            .max_by(f32::total_cmp);
        let surface = if what == "up" {
            on_sheet
        } else {
            let relief = probe
                .client
                .runtime
                .support
                .relief()
                .and_then(|r| r.height_at(at.x, at.z))
                .unwrap_or(0.0);
            Some(on_sheet.map_or(relief, |sheet| sheet.max(relief)))
        };
        probe.check(
            format!(
                "walked {what} {:.1} m over {:.0} m between the relief and the sheet (steepest 4 m step {:.1}°; \
                 the route the walks above found), it covers {:.0} m",
                rise / 100.0,
                length / 100.0,
                steepest.atan().to_degrees(),
                reached / 100.0
            ),
            reached >= length - 400.0,
        );
        probe.check(
            format!(
                "the log follows the ground {what}: {} lines",
                probe.count("the player's ground is") - grounds
            ),
            probe.count("the player's ground is") > grounds,
        );
        probe.check(
            format!(
                "it stands on {} at the end ({:.1} on {support:.1}, the surface {})",
                if what == "up" {
                    "the drawn sheet"
                } else if on_sheet.is_some() {
                    "the drawn ground (a sheet's foot)"
                } else {
                    "the relief"
                },
                at.y,
                surface.map_or("missing".to_owned(), |g| format!("{g:.1}"))
            ),
            (at.y - support).abs() <= 5.0 && surface.is_some_and(|g| (g - support).abs() <= 5.0),
        );
        probe.check(
            "it never leaves the ground",
            probe.count("the player lands") == landed,
        );
        probe.check(
            "no wall and no hard landing",
            probe.player_walls() == walls && probe.count("hard landing") == hard,
        );
    }
}

/// The remade sheets a probe works on: `MERCS_PROBE_SHEETS` (names, comma
/// separated) where it is set, else all of them.
fn sheets_asked(sheets: Vec<DrawnSheet>) -> Vec<DrawnSheet> {
    sheets
        .into_iter()
        .filter(|s| sheet_asked(&s.poly))
        .collect()
}

/// Whether `MERCS_PROBE_SHEETS` names the sheet `poly` (or is not set).
fn sheet_asked(poly: &str) -> bool {
    let Ok(names) = std::env::var("MERCS_PROBE_SHEETS") else {
        return true;
    };
    names
        .split(',')
        .map(str::trim)
        .any(|n| !n.is_empty() && n.eq_ignore_ascii_case(poly))
}

/// The plan area of a sheet's drawn facets a Mech's feet meet as ground.
fn ground_area(sheet: &DrawnSheet) -> f64 {
    sheet
        .drawn
        .triangles
        .iter()
        .filter(|t| facing(t).y > GROUND_FACET_Y)
        .map(|[a, b, c]| {
            f64::from(((b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z)).abs()) * 0.5
        })
        .sum()
}

/// **Jumping onto a remade sheet's top** (fixes-36: "a Mech jumping onto a
/// tableland" and onto rog1's spire benches, never checked; fixes-37: flown
/// onto it). For each sheet (or those `MERCS_PROBE_SHEETS` names) the top is
/// the highest flat open ground of its drawn surface ([`jump_top`], or the
/// point `MERCS_PROBE_TOP` names), and the take-off the nearest open relief to
/// it on 32 bearings, 10 m past the sheet. The player stands there facing the
/// top and flies onto it **on the input alone**, as a pilot would
/// ([`JumpFlight`]): plain jets until its climb would carry it over all
/// between, the directional jets toward the top at a speed it can brake from,
/// then down under the jets at a capped fall. It must come down on the top,
/// stand there, and stay: [`JUMP_STAY_TICKS`] more, standing every tick, its
/// feet on the support, the support the drawn surface, not sliding off. The
/// player is kept whole and at its take-off heat all the while (a shot or a
/// shutdown is not the ground's). Every drawn sheet, named or not, counts
/// for the height it cruises at, a top's open sky and the surface it comes
/// down on (rog1's ledges are caps on the spire's benches). Flies the Mech
/// `--mech` names: one with jump jets.
fn sheet_jump(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    // The named sheets first, then the rest.
    let (mut sheets, rest): (Vec<DrawnSheet>, Vec<DrawnSheet>) = probe
        .remade_sheets()
        .into_iter()
        .partition(|s| sheet_asked(&s.poly));
    let asked = sheets.len();
    sheets.extend(rest);
    if asked == 0 {
        probe.check("a remade sheet to jump onto", false);
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let jets = probe.client.runtime.pilots[0].mech.jump_jets;
    probe.check(format!("the Mech has jump jets ({jets})"), jets > 0);
    if jets <= 0 {
        return;
    }
    let whole = probe.client.runtime.pilots[0].mech.clone();
    for sheet in &sheets[..asked] {
        let (top, chosen) = match jump_top(probe, sheet, &sheets) {
            Ok(top) => top,
            Err(found) => {
                probe.check(
                    format!("{}: flat open ground to land on ({found})", sheet.poly),
                    false,
                );
                continue;
            }
        };
        let Some((from, distance)) = jump_takeoff(probe, sheet, top, 60_000.0) else {
            probe.check(
                format!("{}: open relief to take off from", sheet.poly),
                false,
            );
            continue;
        };
        let cruise = jump_cruise(probe, &sheets, from, top);
        let (landed, hard, walls) = (
            probe.count("the player lands"),
            probe.count("hard landing"),
            probe.player_walls(),
        );
        keep_whole(probe, &whole);
        probe.client.runtime.pilots[0].mech.jump_fuel = whole.jump_fuel;
        probe.place_player(from.at(from.h), top);
        probe.client.runtime.pilots[0].mech.supported = true;
        let mut flight = JumpFlight::new(top, cruise);
        let (mut highest, mut nearest, mut standing, mut ticks) = (f32::MIN, f32::MAX, 0, 0);
        let mut fuel_out: Option<i32> = None;
        for tick in 0..JUMP_FLIGHT_TICKS {
            let actions = flight.actions(&probe.client.runtime.pilots[0].mech);
            probe.step(&actions);
            keep_whole(probe, &whole);
            jump_trace(probe, &sheets, &sheet.poly, flight.phase.name(), tick);
            ticks = tick + 1;
            let mech = &probe.client.runtime.pilots[0].mech;
            let at = mech.position;
            highest = highest.max(at.y);
            if !mech.supported {
                nearest = nearest.min((at.x - top.x).hypot(at.z - top.z));
            }
            if fuel_out.is_none() && mech.jump_fuel <= 0 {
                fuel_out = Some(tick);
            }
            standing = if flight.phase == JumpPhase::Down && mech.supported {
                standing + 1
            } else {
                0
            };
            if standing >= 181 {
                break;
            }
        }
        let mech = &probe.client.runtime.pilots[0].mech;
        let at = mech.position;
        let support = probe
            .client
            .runtime
            .support
            .height_at(at.x, at.z, at.y + 100.0);
        let on_sheet = sheets
            .iter()
            .filter_map(|s| s.drawn.height(at.x, at.z, at.y + 100.0))
            .max_by(f32::total_cmp);
        let relief = probe
            .client
            .runtime
            .support
            .relief()
            .and_then(|r| r.height_at(at.x, at.z))
            .unwrap_or(0.0);
        let surface = on_sheet.map_or(relief, |s| s.max(relief));
        let off = (at.x - top.x).hypot(at.z - top.z);
        let reached = on_sheet.is_some() && (top.y - at.y).abs() <= 300.0 && off <= 1_500.0;
        let stood = standing >= 181;
        probe.check(
            format!(
                "{}: the top {} at ({:.1}, {:.1}) m, {:.1} m over the take-off {:.0} m off; cruising {:.1} m over it",
                sheet.poly,
                chosen,
                top.x / 100.0,
                top.z / 100.0,
                (top.y - from.h) / 100.0,
                distance / 100.0,
                (cruise - from.h) / 100.0
            ),
            true,
        );
        probe.check(
            format!(
                "{}: flown on the input in {:.1} s ({}): at most {:.1} m up, the nearest {:.1} m off the top in the air, \
                 {}; down {} at {:.1} m, {:.1} m off the top ({} landing{}, {} hard, {} contacts with the world)",
                sheet.poly,
                ticks as f32 / 181.0,
                flight.phase.name(),
                (highest - from.h) / 100.0,
                nearest / 100.0,
                fuel_out.map_or("fuel to spare".to_owned(), |t| format!(
                    "the jets spent at {:.1} s",
                    t as f32 / 181.0
                )),
                if reached {
                    "on the top"
                } else if on_sheet.is_some() {
                    "on the sheet, not its top"
                } else {
                    "on the relief"
                },
                at.y / 100.0,
                off / 100.0,
                probe.count("the player lands") - landed,
                if probe.count("the player lands") - landed == 1 {
                    ""
                } else {
                    "s"
                },
                probe.count("hard landing") - hard,
                probe.player_walls() - walls
            ),
            reached,
        );
        probe.check(
            format!(
                "{}: it stands where it comes down, on the drawn surface ({:.2} on {:.2}, the surface {:.2})",
                sheet.poly,
                at.y / 100.0,
                support / 100.0,
                surface / 100.0
            ),
            stood && (at.y - support).abs() <= 100.0 && (support - surface).abs() <= 100.0,
        );
        // And stays: idle, its feet on the drawn surface every tick.
        let land = at;
        let idle = ActionState::default();
        let (mut stood_ticks, mut worst_feet, mut worst_surface, mut drift, mut over) =
            (0, 0.0f32, 0.0f32, 0.0f32, 0);
        let (mut aloft, mut next) = (0, land);
        for tick in 0..JUMP_STAY_TICKS {
            probe.step(&idle);
            keep_whole(probe, &whole);
            jump_trace(probe, &sheets, &sheet.poly, "stay", tick);
            let mech = &probe.client.runtime.pilots[0].mech;
            let p = mech.position;
            let last = std::mem::replace(&mut next, p);
            drift = drift.max((p.x - land.x).hypot(p.z - land.z).max((p.y - land.y).abs()));
            let support = probe
                .client
                .runtime
                .support
                .height_at(p.x, p.z, p.y + 100.0);
            if !mech.supported {
                aloft += 1;
                if aloft <= 12 && std::env::var("MERCS_PROBE_TRACE").is_ok() {
                    let nearest = probe
                        .client
                        .runtime
                        .ai
                        .iter()
                        .filter(|a| !a.mech.destroyed)
                        .map(|a| (a.mech.position.x - p.x).hypot(a.mech.position.z - p.z))
                        .fold(f32::MAX, f32::min);
                    println!(
                        "jump trace: {} stay {tick}: not standing at ({:.2}, {:.2}, {:.2}) m, its feet {:.3} m over \
                         the support, vy {:.4}, moved {:.2} m this tick, {} contacts with the world so far, the \
                         nearest AI {:.0} m off",
                        sheet.poly,
                        p.x / 100.0,
                        p.y / 100.0,
                        p.z / 100.0,
                        (p.y - support) / 100.0,
                        mech.motion_y.velocity,
                        (p.x - last.x).hypot(p.z - last.z) / 100.0,
                        probe.player_walls() - walls,
                        nearest / 100.0
                    );
                }
                continue;
            }
            stood_ticks += 1;
            worst_feet = worst_feet.max((p.y - support).abs());
            if let Some(d) = sheets
                .iter()
                .filter_map(|s| s.drawn.height(p.x, p.z, p.y + 100.0))
                .max_by(f32::total_cmp)
            {
                over += 1;
                worst_surface = worst_surface.max((support - d).abs());
            }
        }
        probe.check(
            format!(
                "{}: it stays {:.0} s: while it stands ({stood_ticks} ticks, {over} over the sheet) its feet on the \
                 support worst {:.2} m, the support the drawn surface worst {:.2} m; moved {:.2} m",
                sheet.poly,
                JUMP_STAY_TICKS as f32 / 181.0,
                worst_feet / 100.0,
                worst_surface / 100.0,
                drift / 100.0
            ),
            stood_ticks > 0 && worst_feet <= 100.0 && worst_surface <= 100.0 && drift <= 100.0,
        );
        probe.check(
            format!(
                "{}: it stands every tick of them ({aloft} of {JUMP_STAY_TICKS} not standing)",
                sheet.poly
            ),
            aloft == 0,
        );
    }
}

/// The most a flight onto a top takes, ticks: 40 s (the jets' 10 s of
/// fuel, the coast and a fall from their ceiling).
const JUMP_FLIGHT_TICKS: i32 = 7_240;

/// How long a Mech that came down on a top is watched standing there: 5 s.
const JUMP_STAY_TICKS: i32 = 905;

/// How far over everything between take-off and top it cruises, cm.
const JUMP_CLEARANCE: f32 = 1_200.0;

/// The fastest it crosses toward a top, cm a tick (about 25 m/s).
const JUMP_CRUISE_SPEED: f32 = 14.0;

/// The fastest it lets itself fall onto a top, cm a tick (about 5 m/s).
const JUMP_DESCENT_SPEED: f32 = 3.0;

/// Where a jump aims on `sheet`: the point `MERCS_PROBE_TOP` names for it
/// (`POLY=x,z;...`, metres), or a spot on the **level top** of its drawn
/// surface. On a 4 m grid, the flat open ground: ground stood on from above
/// whose eight neighbours 6 m off are within 1.5 m of it, with no other
/// sheet's surface over it; where none is (a small sheet: rog1's ledge caps,
/// 5 to 7 m across), the same on a 1 m grid 2 m off within 0.5 m, then on a
/// half-metre grid 1.5 m off within 0.4 m. Of that flat open ground within
/// half a metre of its highest, the spots as far from the top's edge as any
/// ([`level_reach`]: a wall over it or a drop under it; 6 m is far enough),
/// and of those the one nearest open relief to take off from. Where there is
/// none, what each grid found.
fn jump_top(
    probe: &Probe,
    sheet: &DrawnSheet,
    sheets: &[DrawnSheet],
) -> Result<(Vector3, String), String> {
    let s = &sheet.drawn;
    if let Ok(asked) = std::env::var("MERCS_PROBE_TOP") {
        for entry in asked.split(';') {
            let Some((poly, at)) = entry.split_once('=') else {
                continue;
            };
            if !poly.trim().eq_ignore_ascii_case(&sheet.poly) {
                continue;
            }
            let mut xz = at.split(',').filter_map(|v| v.trim().parse::<f32>().ok());
            let (Some(x), Some(z)) = (xz.next(), xz.next()) else {
                continue;
            };
            let (x, z) = (x * 100.0, z * 100.0);
            return s
                .height(x, z, f32::MAX)
                .map(|y| (Vector3 { x, y, z }, "MERCS_PROBE_TOP names".to_owned()))
                .ok_or_else(|| "MERCS_PROBE_TOP names a point off it".to_owned());
        }
    }
    let mut said = Vec::new();
    for (step, reach, within) in [
        (400.0f32, 600.0f32, 150.0f32),
        (100.0, 200.0, 50.0),
        (50.0, 150.0, 40.0),
    ] {
        let (mut ground, mut level) = (0, 0);
        let mut flat: Vec<Vector3> = Vec::new();
        let mut z = s.low[1];
        while z <= s.high[1] {
            let mut x = s.low[0];
            while x <= s.high[0] {
                if let Some(h) = s.height_stood(x, z, f32::MAX, true)
                    && s.height(x, z, f32::MAX).is_some_and(|g| g <= h + 1.0)
                {
                    ground += 1;
                    if (0..8).all(|k| {
                        let angle = k as f32 * std::f32::consts::FRAC_PI_4;
                        let (nx, nz) = (x + reach * angle.sin(), z + reach * angle.cos());
                        s.height_stood(nx, nz, f32::MAX, true)
                            .is_some_and(|g| (g - h).abs() <= within)
                    }) {
                        level += 1;
                        if sheets.iter().filter(|o| !std::ptr::eq(*o, sheet)).all(|o| {
                            o.drawn
                                .height(x, z, f32::MAX)
                                .is_none_or(|g| g <= h + 100.0)
                        }) {
                            flat.push(Vector3 { x, y: h, z });
                        }
                    }
                }
                x += step;
            }
            z += step;
        }
        let Some(high) = flat.iter().map(|p| p.y).max_by(f32::total_cmp) else {
            said.push(format!(
                "on a {} m grid {ground} on ground, {level} of them level, none open",
                step / 100.0
            ));
            continue;
        };
        let level: Vec<(Vector3, f32)> = flat
            .iter()
            .filter(|p| p.y >= high - 50.0)
            .map(|p| (*p, level_reach(probe, sheets, *p)))
            .collect();
        let deepest = level.iter().map(|l| l.1).fold(0.0f32, f32::max);
        // As far in as any (6 m will do); of those, the one with the
        // shortest flight from open relief (at most 256 of them tried).
        let inside: Vec<(Vector3, f32)> = level
            .into_iter()
            .filter(|l| l.1 >= deepest.min(600.0))
            .collect();
        let every = inside.len().div_ceil(256).max(1);
        let Some((top, clear, _)) = inside
            .iter()
            .step_by(every)
            .map(|&(p, clear)| {
                let flight = jump_takeoff(probe, sheet, p, 60_000.0).map_or(f32::MAX, |t| t.1);
                (p, clear, flight)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
        else {
            continue;
        };
        return Ok((
            top,
            format!(
                "(on a {} m grid, of its level top's spots {:.0} m in from its edge, the nearest open relief)",
                step / 100.0,
                clear / 100.0
            ),
        ));
    }
    Err(said.join("; "))
}

/// How far the level ground round `at` reaches, cm, up to 8 m: the first
/// ring (every metre, 16 bearings) where the surface (the highest of the
/// sheets' drawn surfaces and the relief) is more than 2 m over or under
/// it, less a metre.
fn level_reach(probe: &Probe, sheets: &[DrawnSheet], at: Vector3) -> f32 {
    let relief = probe.client.runtime.support.relief();
    for ring in 1..=8 {
        let r = ring as f32 * 100.0;
        for k in 0..16 {
            let angle = k as f32 * std::f32::consts::PI / 8.0;
            let (x, z) = (at.x + r * angle.sin(), at.z + r * angle.cos());
            let surface = sheets
                .iter()
                .filter_map(|s| s.drawn.height(x, z, f32::MAX))
                .chain(relief.and_then(|g| g.height_at(x, z)))
                .max_by(f32::total_cmp);
            if surface.is_none_or(|g| (g - at.y).abs() > 200.0) {
                return r - 100.0;
            }
        }
    }
    800.0
}

/// The take-off for a flight onto `top`: off the sheet, open relief, the
/// nearest on 32 bearings (searched to `limit`), 10 m further out; and how
/// far it is from the top.
fn jump_takeoff(
    probe: &Probe,
    sheet: &DrawnSheet,
    top: Vector3,
    limit: f32,
) -> Option<(Spot, f32)> {
    let mut takeoff: Option<(Spot, f32)> = None;
    for k in 0..32 {
        let angle = k as f32 * std::f32::consts::PI / 16.0;
        let (dx, dz) = (angle.sin(), angle.cos());
        let mut d = 0.0f32;
        while d < limit.min(takeoff.map_or(f32::MAX, |t| t.1)) {
            let (x, z) = (top.x + dx * d, top.z + dz * d);
            if sheet.drawn.height(x, z, f32::MAX).is_none() && probe.open_relief(x, z).is_some() {
                let far = d + 1_000.0;
                let (fx, fz) = (top.x + dx * far, top.z + dz * far);
                if let Some(h) = probe.open_relief(fx, fz)
                    && takeoff.is_none_or(|(_, best)| far < best)
                {
                    takeoff = Some((Spot { x: fx, z: fz, h }, far));
                }
                break;
            }
            d += 200.0;
        }
    }
    takeoff
}

/// The height a flight from `from` to `top` cruises at: [`JUMP_CLEARANCE`]
/// over the highest of the sheets' drawn surfaces and the relief on the line
/// between, every 2 m.
fn jump_cruise(probe: &Probe, sheets: &[DrawnSheet], from: Spot, top: Vector3) -> f32 {
    let length = (top.x - from.x).hypot(top.z - from.z);
    let n = ((length / 200.0).ceil() as i32).max(1);
    let mut high = top.y.max(from.h);
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let (x, z) = (from.x + (top.x - from.x) * t, from.z + (top.z - from.z) * t);
        for s in sheets {
            if let Some(h) = s.drawn.height(x, z, f32::MAX) {
                high = high.max(h);
            }
        }
        if let Some(h) = probe
            .client
            .runtime
            .support
            .relief()
            .and_then(|r| r.height_at(x, z))
        {
            high = high.max(h);
        }
    }
    high + JUMP_CLEARANCE
}

/// The player kept as it took off: whole, not destroyed, at that heat.
fn keep_whole(probe: &mut Probe, whole: &mercs_sim::mech::MechState) {
    let pilot = &mut probe.client.runtime.pilots[0];
    pilot.mech.sections = whole.sections;
    pilot.mech.heat = whole.heat;
    pilot.mech.destroyed = false;
}

/// Where a [`JumpFlight`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JumpPhase {
    /// Plain jets until the climb's ballistic top clears the cruise height.
    Climb,
    /// The directional jets toward the top, plain jets if it sinks below
    /// the cruise height.
    Cross,
    /// Over the top and still: down under the jets at a capped fall.
    Descend,
    /// It has come down (on the top or wherever it met the ground): idle.
    Down,
}

impl JumpPhase {
    fn name(self) -> &'static str {
        match self {
            Self::Climb => "climb",
            Self::Cross => "cross",
            Self::Descend => "descend",
            Self::Down => "down",
        }
    }
}

/// **A pilot flying onto a top on the jump jets**, on the input alone:
/// what [`ActionState`] it holds each tick from where the Mech is and how
/// it moves. The simulation's jets (`mercs_sim::movement::
/// classic_jump_jet_acceleration`): plain, they climb; with one of the four
/// directions held they push along it, the Mech ballistic while it rises
/// and holding its fall while it falls. So it climbs plain until its climb
/// would coast it over the cruise height, then steers toward the top with
/// the direction that best closes on a speed it can still brake from at
/// half its thrust (climbing plain again if it sinks 4 m under the cruise),
/// and over the top and nearly still lets itself down, plain jets whenever
/// it falls faster than [`JUMP_DESCENT_SPEED`]. The turn is never touched:
/// the Mech faces the top as it took off.
struct JumpFlight {
    top: Vector3,
    cruise: f32,
    phase: JumpPhase,
    airborne: bool,
    grounded: i32,
}

impl JumpFlight {
    fn new(top: Vector3, cruise: f32) -> Self {
        Self {
            top,
            cruise,
            phase: JumpPhase::Climb,
            airborne: false,
            grounded: 0,
        }
    }

    fn actions(&mut self, mech: &mercs_sim::mech::MechState) -> ActionState {
        let p = mech.position;
        let (vx, vy, vz) = (
            mech.motion_x.velocity,
            mech.motion_y.velocity,
            mech.motion_z.velocity,
        );
        if !mech.supported {
            self.airborne = true;
        }
        // Down once it stands after the descent, or half a second anywhere
        // after it has flown (a wall's rim, the relief short of the top).
        self.grounded = if self.airborne && mech.supported {
            self.grounded + 1
        } else {
            0
        };
        if (self.phase == JumpPhase::Descend && mech.supported) || self.grounded >= 90 {
            self.phase = JumpPhase::Down;
        }
        if self.phase == JumpPhase::Down {
            return ActionState::default();
        }
        let g = mech.gravity.magnitude();
        let a = mech.jump_acceleration;
        let apex = p.y + vy.max(0.0).powi(2) / (2.0 * g);
        let (dx, dz) = (self.top.x - p.x, self.top.z - p.z);
        let d = dx.hypot(dz);
        // The speed it can stop from in what is left, braking at half its
        // thrust (v² = 2·(a/2)·d), half a metre short.
        let speed = (a * (d - 50.0).max(0.0)).sqrt().min(JUMP_CRUISE_SPEED);
        let (wx, wz) = if d > 1.0 {
            (dx / d * speed, dz / d * speed)
        } else {
            (0.0, 0.0)
        };
        let (ex, ez) = (wx - vx, wz - vz);
        // Where each direction pushes: forward, backward, left, right
        // (`mercs_sim::movement::JumpDirection`'s arms).
        let f = mech.forward();
        let arms = [(f.x, f.z), (-f.x, -f.z), (f.z, -f.x), (-f.z, f.x)];
        let (best, push) = arms
            .iter()
            .map(|(x, z)| ex * x + ez * z)
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.0));
        let plain = ActionState {
            jump: true,
            ..ActionState::default()
        };
        let steer = ActionState {
            jump: true,
            jump_forward: best == 0,
            jump_backward: best == 1,
            jump_left: best == 2,
            jump_right: best == 3,
            ..ActionState::default()
        };
        if self.phase == JumpPhase::Climb {
            if apex < self.cruise {
                return plain;
            }
            self.phase = JumpPhase::Cross;
        }
        if self.phase == JumpPhase::Cross && d <= 200.0 && vx.hypot(vz) <= 1.0 {
            self.phase = JumpPhase::Descend;
        }
        match self.phase {
            JumpPhase::Cross if apex < self.cruise - 400.0 && vy <= 0.0 => plain,
            JumpPhase::Descend if vy < -JUMP_DESCENT_SPEED => plain,
            _ if push > a => steer,
            _ => ActionState::default(),
        }
    }
}

/// `MERCS_PROBE_TRACE=1`: where the jumping Mech is every quarter second:
/// its feet, its vertical speed, whether it stands, the support at or
/// below it, the drawn sheets' surface over that point, and its jets' fuel.
fn jump_trace(probe: &Probe, sheets: &[DrawnSheet], poly: &str, phase: &str, tick: i32) {
    if tick % 45 != 0 || std::env::var("MERCS_PROBE_TRACE").is_err() {
        return;
    }
    let mech = &probe.client.runtime.pilots[0].mech;
    let at = mech.position;
    let support = probe
        .client
        .runtime
        .support
        .height_at(at.x, at.z, at.y + 100.0);
    let drawn: Vec<String> = sheets
        .iter()
        .filter_map(|s| {
            s.drawn
                .height(at.x, at.z, f32::MAX)
                .map(|h| format!("{} {:.2}", s.poly, h / 100.0))
        })
        .collect();
    println!(
        "jump trace: {poly} {phase} {tick}: at ({:.2}, {:.2}, {:.2}) m, v ({:.2}, {:.2}, {:.2}), {}, support {:.2}, \
         fuel {}, drawn over it [{}]",
        at.x / 100.0,
        at.y / 100.0,
        at.z / 100.0,
        mech.motion_x.velocity,
        mech.motion_y.velocity,
        mech.motion_z.velocity,
        if mech.supported {
            "standing"
        } else {
            "in the air"
        },
        support / 100.0,
        mech.jump_fuel,
        drawn.join(", ")
    );
}

/// **An AI Mech onto a remade sheet** (fixes-36: "an AI Mech on mcc2scn1's
/// rise", and the dunes and butte under a fight, never checked): the sheet
/// with the most ground (or the first `MERCS_PROBE_SHEETS` names), the line
/// through its middle on 16 bearings that crosses the most of its ground.
/// The player stands on the sheet's highest ground, in sight, and is kept
/// whole; a running enemy (one that engages at will, not a lancemate) is
/// set on open relief 20 m past the sheet's border on that line, facing
/// him, and comes on as it will for a minute. It comes onto the sheet or
/// within 100 m of him; every tick it stands, its feet are on the support
/// under it, and where it is over the sheet the support is the drawn
/// surface and it is never under it.
fn sheet_ai(probe: &mut Probe) {
    if !probe.relief_on() {
        return;
    }
    let mut sheets = sheets_asked(probe.remade_sheets());
    if sheets.is_empty() {
        probe.check("a remade sheet for the AI to cross", false);
        return;
    }
    if !probe.until_gate() {
        probe.check("the gate opens", false);
        return;
    }
    let running = |probe: &Probe| {
        probe.client.runtime.ai.iter().position(|actor| {
            !actor.mech.destroyed && actor.mech.power.running() && actor.engage_at_will
        })
    };
    for _ in 0..START_UP_LIMIT {
        if running(probe).is_some() {
            break;
        }
        probe.step(&ActionState::default());
    }
    let Some(index) = running(probe) else {
        probe.check("a running AI Mech that engages at will", false);
        return;
    };
    if std::env::var("MERCS_PROBE_SHEETS").is_err() {
        sheets.sort_by(|a, b| ground_area(b).total_cmp(&ground_area(a)));
    }
    let sheet = &sheets[0];
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in sheet.drawn.triangles.iter().flatten() {
        lo = [lo[0].min(p.x), lo[1].min(p.z)];
        hi = [hi[0].max(p.x), hi[1].max(p.z)];
    }
    let (cx, cz) = ((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5);
    let reach = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    // Along a bearing from the middle, the first open relief past the sheet.
    let out = |probe: &Probe, dx: f32, dz: f32| {
        let mut d = 0.0f32;
        while d <= reach + 6_000.0 {
            let (x, z) = (cx + dx * d, cz + dz * d);
            if sheet.drawn.height(x, z, f32::MAX).is_none() && probe.open_relief(x, z).is_some() {
                let far = d + 2_000.0;
                return probe.open_relief(cx + dx * far, cz + dz * far).map(|h| {
                    (
                        Spot {
                            x: cx + dx * far,
                            z: cz + dz * far,
                            h,
                        },
                        d,
                    )
                });
            }
            d += 200.0;
        }
        None
    };
    // (the AI's end, the player's end, the sheet's far border from the AI,
    // the ground crossed in samples)
    let mut best: Option<(Spot, Spot, f32, usize)> = None;
    for k in 0..16 {
        let angle = k as f32 * std::f32::consts::PI / 16.0;
        let (dx, dz) = (angle.sin(), angle.cos());
        let (Some((a, da)), Some((b, db))) = (out(probe, dx, dz), out(probe, -dx, -dz)) else {
            continue;
        };
        let mut ground = 0usize;
        let mut last: Option<f32> = None;
        let mut d = -db;
        while d <= da {
            let (x, z) = (cx + dx * d, cz + dz * d);
            let h = sheet.drawn.height(x, z, f32::MAX);
            if let (Some(h), Some(l)) = (h, last)
                && (h - l).abs() < 400.0
            {
                ground += 1;
            }
            last = h;
            d += 400.0;
        }
        if best.is_none_or(|(_, _, _, g)| ground > g) {
            best = Some((a, b, da + db, ground));
        }
    }
    let Some((ai_end, _, _, ground)) = best else {
        probe.check(
            format!("{}: open relief on both sides of it", sheet.poly),
            false,
        );
        return;
    };
    // The player on the sheet's highest ground.
    let Some(top) = sheet
        .drawn
        .triangles
        .iter()
        .filter(|t| facing(t).y > GROUND_FACET_Y)
        .map(|[a, b, c]| Vector3 {
            x: (a.x + b.x + c.x) / 3.0,
            y: (a.y + b.y + c.y) / 3.0,
            z: (a.z + b.z + c.z) / 3.0,
        })
        .max_by(|p, q| p.y.total_cmp(&q.y))
    else {
        probe.check(
            format!("{}: a facet of ground to stand on", sheet.poly),
            false,
        );
        return;
    };
    let player_end = Spot {
        x: top.x,
        z: top.z,
        h: sheet
            .drawn
            .height(top.x, top.z, top.y + 100.0)
            .unwrap_or(top.y),
    };
    probe.place_player(player_end.at(player_end.h), ai_end.at(ai_end.h));
    probe.client.runtime.pilots[0].mech.supported = true;
    let whole = probe.client.runtime.pilots[0].mech.sections;
    {
        let ai = &mut probe.client.runtime.ai[index];
        let at = ai_end.at(ai_end.h);
        ai.mech.position = at;
        ai.mech.integrated_position = at;
        ai.previous_position = at;
        ai.mech.heading_degrees = (player_end.x - at.x)
            .atan2(player_end.z - at.z)
            .to_degrees();
        ai.mech.motion_x.velocity = 0.0;
        ai.mech.motion_y.velocity = 0.0;
        ai.mech.motion_z.velocity = 0.0;
        ai.mech.supported = true;
    }
    let length = (player_end.x - ai_end.x).hypot(player_end.z - ai_end.z);
    let idle = ActionState::default();
    let (mut on_sheet, mut highest, mut closest) = (0usize, 0.0f32, f32::MAX);
    let (mut worst_feet, mut worst_surface, mut sunk, mut stood) = (0.0f32, 0.0f32, 0usize, 0usize);
    let mut ticks = 0;
    for _ in 0..10_860 {
        probe.step(&idle);
        ticks += 1;
        {
            let pilot = &mut probe.client.runtime.pilots[0];
            pilot.mech.sections = whole;
            pilot.mech.destroyed = false;
        }
        let runtime = &probe.client.runtime;
        let Some(ai) = runtime.ai.get(index) else {
            break;
        };
        if ai.mech.destroyed {
            break;
        }
        let p = ai.mech.position;
        let drawn = sheet.drawn.height(p.x, p.z, p.y + 300.0);
        if ai.mech.supported {
            stood += 1;
            let support = runtime.support.height_at(p.x, p.z, p.y + 100.0);
            worst_feet = worst_feet.max((p.y - support).abs());
            if let Some(d) = drawn {
                on_sheet += 1;
                highest = highest.max(d - ai_end.h);
                worst_surface = worst_surface.max((support - d).abs());
            }
        }
        if drawn.is_some_and(|d| p.y < d - 100.0) {
            sunk += 1;
        }
        let me = runtime.pilots[0].mech.position;
        closest = closest.min((p.x - me.x).hypot(p.z - me.z));
        if closest <= 6_000.0 {
            break;
        }
    }
    probe.check(
        format!(
            "{}: an enemy AI Mech (actor {index}) set {:.0} m from the player, who stands on its top {:.1} m up, \
             on its most ground ({ground} samples of 4 m): in {:.1} s it came within {:.0} m, {} ({} ticks on it, \
             at most {:.1} m up it)",
            sheet.poly,
            length / 100.0,
            (player_end.h - ai_end.h) / 100.0,
            ticks as f32 / 181.0,
            closest / 100.0,
            if on_sheet > 0 { "onto the sheet" } else { "never onto the sheet" },
            on_sheet,
            highest / 100.0
        ),
        on_sheet > 0 || closest <= 10_000.0,
    );
    probe.check(
        format!(
            "{}: while it stands ({stood} ticks), its feet on the support under it: worst {:.2} m",
            sheet.poly,
            worst_feet / 100.0
        ),
        stood > 0 && worst_feet <= 100.0,
    );
    probe.check(
        format!(
            "{}: over the sheet, the support under it is the drawn surface: worst {:.2} m; never under it ({sunk} ticks more than 1 m under)",
            sheet.poly,
            worst_surface / 100.0
        ),
        worst_surface <= 100.0 && sunk == 0,
    );
}
