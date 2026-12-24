//! The architecture boundary, enforced rather than documented.
//!
//! [ADR 0006](../../../docs/decisions/0006-in-repository-rendering.md)
//! authorises rendering and input inside this repository on one condition: the
//! deterministic kernels stay free of engine concerns. That condition used to be
//! guaranteed by a repository boundary. It is now guaranteed by the crate graph,
//! and this test is what makes that a guarantee instead of a policy — a
//! violation fails the build.
//!
//! The test asserts the **exact** dependency set of every workspace crate, not
//! merely the absence of forbidden ones. Widening the architecture therefore
//! requires editing this file, which puts the change in a diff where a reviewer
//! will see it. That is the point.
//!
//! It lives in `mercs-app` because that crate sits at the top of the graph and
//! may see every other. Nothing in the kernels needs to know it exists.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The authorised graph. Edges are internal workspace dependencies; externals
/// are third-party crates. Both are exact.
fn authorised() -> BTreeMap<&'static str, (BTreeSet<&'static str>, BTreeSet<&'static str>)> {
    let entry = |internal: &[&'static str], external: &[&'static str]| {
        (
            internal.iter().copied().collect::<BTreeSet<_>>(),
            external.iter().copied().collect::<BTreeSet<_>>(),
        )
    };
    BTreeMap::from([
        (
            "mercs-update",
            entry(&[], &["ring", "semver", "serde", "serde_json", "sha2"]),
        ),
        (
            "mercs-addons",
            entry(
                &["mercs-formats"],
                &[
                    "serde",
                    "serde_json",
                    "sha2",
                    "semver",
                    "crc32fast",
                    "flate2",
                ],
            ),
        ),
        // The same sine on every platform (ADR 0317), under the kernels: pure
        // functions of numbers, with `libm`'s 64-bit ones.
        ("mercs-maths", entry(&[], &["libm"])),
        // The kernels. `mercs-sim` depends on that alone, which is still the
        // strongest form of the ADR 0006 condition and the one worth keeping.
        ("mercs-sim", entry(&["mercs-maths"], &[])),
        ("mercs-formats", entry(&["mercs-maths"], &["serde"])),
        // Research tooling. The Enhanced world's censuses and previews (T1,
        // T2, T3, G1, G2) walk missions as the client assembles them, so the
        // tool reads the app and the engine side, and the texture and
        // terrain crates whose tables it checks against the archive. D2's
        // scatter preview reads the dressing's scatter over a mission's masks.
        (
            "mercs-tool",
            entry(
                &[
                    "mercs-app",
                    "mercs-assets",
                    "mercs-campaign",
                    "mercs-dressing",
                    "mercs-formats",
                    "mercs-render",
                    "mercs-sim",
                    "mercs-terrain",
                    "mercs-texgen",
                ],
                &["serde", "serde_json", "sha2"],
            ),
        ),
        // The engine side, authorised by ADR 0006. `sha2` for the world
        // geometry key (W4, ADR 0049): the remake tool files a remade world
        // package under it and the client pairs the package with the
        // archive's `POLY` by it, so it lives below both; already in the
        // lock through `mercs-texgen` and the tools.
        (
            "mercs-assets",
            entry(&["mercs-addons", "mercs-formats", "mercs-sim"], &["sha2"]),
        ),
        ("mercs-render", entry(&["mercs-assets"], &[])),
        // Audio device state, separated from `mercs-sim::audio`'s policy for
        // the same reason rendering is separated from the kernels. It reads
        // `mercs-formats` so the `SFLX` decoder can be the stream's block
        // decoder (ADR 0011), and still nothing external.
        ("mercs-audio", entry(&["mercs-formats", "mercs-sim"], &[])),
        // The campaign engine, authorised by ADR 0020: rules and a save over
        // the formats and the simulation's result types, and nothing else.
        (
            "mercs-campaign",
            entry(&["mercs-formats", "mercs-sim"], &[]),
        ),
        // `mercs-terrain`: the ground detail's masks are built from an
        // assembled mission (G2, ADR 0048); the relief itself is a pure
        // function below the app and independent of the simulation.
        (
            "mercs-app",
            entry(
                &[
                    "mercs-assets",
                    "mercs-formats",
                    "mercs-maths",
                    "mercs-render",
                    "mercs-sim",
                    "mercs-terrain",
                ],
                &[],
            ),
        ),
        // The Enhanced world's pure crates (the plan's streams G, T and D).
        // The ground detail depends on nothing, so the simulation can read
        // it without reaching the engine side (ADR 0048). The texture
        // generator keys and parses recipes (ADR 0047). The dressing library
        // writes its maps as PNG; it reads the archive only in an ignored
        // test, hence the two dev-dependencies (ADR 0050). Its scatter (D2)
        // reads the ground detail's seed, masks and class names, so props
        // keep off what the relief keeps flat; both stay free of the
        // simulation.
        ("mercs-terrain", entry(&[], &[])),
        ("mercs-texgen", entry(&[], &["serde", "serde_json", "sha2"])),
        (
            "mercs-dressing",
            entry(
                &["mercs-assets", "mercs-formats", "mercs-terrain"],
                &["png", "serde_json"],
            ),
        ),
        // VR (the plan's stream V, ADR 0046, agreed by the owner
        // 2026-10-03): the OpenXR session
        // adopts the Vulkan instance and device into `wgpu`, so this crate
        // holds a GPU dependency too. **The client is the only crate that
        // depends on it**, so `wgpu`, `ash` and `openxr` still reach nothing
        // below the client; that is the condition the client's entry keeps.
        ("mercs-xr", entry(&[], &["ash", "openxr", "wgpu"])),
        // The shell, the campaign plan's section 3.2: the state machine of
        // a session outside a mission and every screen's view-model, over
        // the campaign engine, the formats and the simulation's result
        // types, headless and with nothing external.
        (
            "mercs-shell",
            entry(
                &[
                    "mercs-addons",
                    "mercs-campaign",
                    "mercs-formats",
                    "mercs-sim",
                ],
                &[],
            ),
        ),
        // The simulation's session (ADR 0111): a mission assembled and
        // stepped, its flight recorded or replayed, with no window, no sound
        // device, no GPU and no network, so a dedicated server and the
        // headless replay check run the client's simulation alone. `serde`
        // and `serde_json` for the flight record.
        (
            "mercs-session",
            entry(
                &[
                    "mercs-addons",
                    "mercs-app",
                    "mercs-assets",
                    "mercs-campaign",
                    "mercs-formats",
                    "mercs-maths",
                    "mercs-render",
                    "mercs-sim",
                    "mercs-terrain",
                ],
                &["serde", "serde_json"],
            ),
        ),
        // A second desktop entry point, sharing the software UI host. A
        // launcher must still draw when the game cannot create a GPU device,
        // and still send a report (`mercs-master`, ADR 0195) when the game
        // cannot open its window.
        (
            "mercs-launcher",
            entry(
                &["mercs-master", "mercs-net", "mercs-render", "mercs-shell"],
                &[
                    "egui",
                    // The one common packing of a ZIP (ADR 0343).
                    "flate2",
                    "image",
                    // Disc hashing and signed catalogue compatibility checks.
                    "ring",
                    "semver",
                    "serde",
                    "serde_json",
                    "softbuffer",
                    "winit",
                ],
            ),
        ),
        // The windowing layer, authorised by ADR 0010; the sound device,
        // authorised by ADR 0011; and the hardware renderer, authorised by
        // ADR 0015. **This is the only crate permitted an audio
        // device or GPU dependency**, which is the entire reason it is a
        // crate: `mercs-app` stays headless, so determinism is provable without
        // a window, a sound card or a graphics driver, and `winit`,
        // `softbuffer`, `cpal` and `wgpu` cannot reach anything below here.
        (
            "mercs-client",
            entry(
                &[
                    "mercs-addons",
                    "mercs-app",
                    "mercs-assets",
                    "mercs-audio",
                    "mercs-campaign",
                    "mercs-formats",
                    "mercs-render",
                    // ADR 0111: the simulation's session, which the client
                    // wraps and draws.
                    "mercs-session",
                    // ADR 0114: a net game in the window, the network
                    // layer and the prediction of the pilot's own Mech.
                    "mercs-net",
                    "mercs-netclient",
                    // ADR 0158: the title's MULTIPLAYER page reads the
                    // master server's list (on a thread of its own).
                    "mercs-master",
                    // ADR 0159: the dedicated server in a window, hosting
                    // its match in this process through the server's
                    // library (its `launch`, `status` and `console`).
                    "mercs-server",
                    // ADR 0222: the co-operative campaign, the commander's
                    // lobby hosted in this process and a player's side of it.
                    "mercs-coop",
                    "mercs-shell",
                    "mercs-sim",
                    // F4: the GPU world finds an image's material by its
                    // texture key, and the material test lever makes T3's
                    // maps (ADR 0047). A pure crate; it reaches nothing.
                    "mercs-texgen",
                    // D3: the world's dressing drawn, from the prop
                    // library's cache and D2's scatter (ADR 0050). Drawn
                    // only: no crate of the simulation or the app reads it,
                    // so nothing that steps a mission sees a prop.
                    "mercs-dressing",
                    // The city uplift's street props (stage 3, f7bf1234):
                    // placed along the street faces and clear of the
                    // building footprints the terrain crate reads from the
                    // scene (`mercs_terrain::streets`, `::mask`). Read to
                    // place drawn props only; the client already steps the
                    // simulation that owns the relief.
                    "mercs-terrain",
                    // V6: the VR controllers fill the pad's state.
                    "mercs-xr",
                ],
                // ADR 0027: bounded company-crest decoding stays in the client.
                // ADR 0026: cc builds the replaceable native media helper, and
                // ADR 0030: the linked libopus the shell music decodes with.
                // Both native trees are vendored under `third_party/` and
                // reached only from here, which is what keeps every crate
                // below this one buildable without a C compiler.
                // Shell scene manifests remain client-owned (ADR 0029).
                // ADR 0034: game controllers.
                // ab_glyph: the instrument canvas's glyph cache and the
                // cockpit's legends (the Enhanced HUD, E1 and E2), already
                // in the lock through egui.
                // block_compression: the world's material maps as BC7, its
                // CPU encoder alone (ADR 0047 decision 10, the owner's
                // answer to question 7).
                // miniz_oxide: the shipped BC7 blocks packed losslessly and
                // unpacked at load (P7, the owner's Q20), already in the
                // lock through png.
                // symphonia: the player's own copy of the original
                // soundtrack under Classic (Ogg Vorbis, FLAC, MP3, WAV),
                // pure Rust, its features limited to those; the owner
                // approved it 2026-10-13 (wave 5, M5). Reached only from
                // here, behind `music::originals`.
                // sdl3-sys: the flight devices (ADR 0110, accepted
                // 2026-11-07), SDL3's joystick and HIDAPI subsystems alone,
                // built from source and linked statically behind the
                // client's default `sdl3` feature; only `devices::sdl`
                // reads it.
                // jni: a pad's name and vendor from Android's InputDevice
                // (`pad_android.rs`, the android lane, 2026-11-27), on
                // Android alone; already in the lock through cpal's Oboe.
                &[
                    "ab_glyph",
                    "block_compression",
                    "cc",
                    "cpal",
                    "egui",
                    "gilrs",
                    "image",
                    "jni",
                    "miniz_oxide",
                    "sdl3-sys",
                    "serde",
                    "serde_json",
                    "softbuffer",
                    "symphonia",
                    "wgpu",
                    "winit",
                ],
            ),
        ),
        // The archive end of the asset remake (ADR 0043): a tool that reads
        // the player's archive and writes the pipeline's inputs into a
        // directory they name. Headless, and nothing depends on it. The world's
        // census and export (W1-W3) read the formats and the random contracts'
        // areas, and write compressed PNG. The terrain sheets' border check
        // (W3s) builds the floor's relief from the assembled mission, as the
        // client will: the simulation's runtime for its markers and spawns,
        // and the terrain crate's function itself.
        (
            "mercs-remake",
            entry(
                &[
                    "mercs-app",
                    "mercs-assets",
                    "mercs-campaign",
                    "mercs-formats",
                    "mercs-render",
                    "mercs-sim",
                    "mercs-terrain",
                ],
                &["image", "serde_json", "sha2"],
            ),
        ),
        // The network layer (ADR 0112, the multiplayer plan's phase 3): the
        // bit packer, quantisation, the snapshot delta encoder, the messages
        // and their recipients, the link conditioner and the QUIC transport.
        // **It depends on no crate of the simulation or the client**, so the
        // simulation stays free of networking and async (a later layer maps
        // the simulation's types onto the wire's). `quinn` is QUIC with
        // rustls on `ring` (`quinn-proto` named for a congestion controller's
        // signature); `tokio` its runtime, on the transport's own
        // thread only; `ring` the player's Ed25519 identity and SHA-256;
        // `rcgen` the server's self-signed certificate; `socket2` LAN
        // discovery's shared, IPv6-only sockets.
        (
            "mercs-net",
            entry(
                &[],
                &["quinn", "quinn-proto", "rcgen", "ring", "socket2", "tokio"],
            ),
        ),
        // The co-operative campaign's host (ADR 0222): the commander's lobby
        // over the career's shell, each mission's match host, the mission's
        // return made from the finished session, and a headless player. A
        // new crate with path dependencies only (the owner's word,
        // 2026-11-29); nothing external in what it ships.
        //
        // ADR 0222's amendment of 2026-12-08 (the lobby in the master's
        // list): the lobby says what the master's list holds of it in
        // `mercs-master`'s own words (`MODE_COOP`, `ServerState`, the map's
        // length), so it names that crate, which it reached already through
        // `mercs-server`; and its listing test builds the stand-in master's
        // answer with the workspace's `serde_json`, a dev-dependency in the
        // lock already. Both edges came in with that work (`fa04d48cf`) and
        // failed this test in the session's closing checks: widened here by
        // the closing session, not on the owner's word, and put to him on
        // flight checklist 7 (*For your word*).
        (
            "mercs-coop",
            entry(
                &[
                    "mercs-assets",
                    "mercs-campaign",
                    "mercs-master",
                    "mercs-net",
                    "mercs-server",
                    "mercs-session",
                    "mercs-shell",
                    "mercs-sim",
                ],
                &["serde_json"],
            ),
        ),
        // A net game's client side that is not presentation (ADR 0112,
        // *Prediction and reconciliation*): the pilot's own Mech predicted
        // with the session's own step and reconciled with the server's
        // movement state off the wire. Nothing external.
        (
            "mercs-netclient",
            entry(
                &["mercs-app", "mercs-net", "mercs-session", "mercs-sim"],
                &[],
            ),
        ),
        // The game's side of the master server (ADR 0157): a blocking
        // HTTP/1.1 client with TLS (`rustls`, the ring provider), the
        // protocol's types and signature (`ring`), JSON (`serde`,
        // `serde_json`), and the Windows trust roots through crypt32
        // (`windows-sys`); the build and protocol from `mercs-net`. Every
        // one already in the lock but `webpki-roots`, the trust roots built
        // in and joined to the system's (the owner's word, 2026-11-06; its
        // one dependency is rustls's `rustls-pki-types`); no async runtime.
        // `rcgen` makes the TLS tests' authority.
        (
            "mercs-master",
            entry(
                &["mercs-net"],
                &[
                    "rcgen",
                    "ring",
                    "rustls",
                    "serde",
                    "serde_json",
                    "webpki-roots",
                    "windows-sys",
                ],
            ),
        ),
        // The match host and its bots (the multiplayer plan's phases 3 and
        // 4, ADR 0112 *The server and its bots*): the session (ADR 0111)
        // stepped at the original's tick with every pilot's input from the
        // network layer, and each client's snapshot built from the runtime.
        // It joins the two; the simulation's crates still reach neither it
        // nor the network. One external, the owner's word (ADR 0154):
        // `crossterm` for the dedicated server's full-screen console. ADR
        // 0157: `mercs-master` lists it on the master server, and Ctrl+C
        // under the plain console is taken (`windows-sys`'s console, `libc`'s
        // signals; both in the lock already) so it removes itself.
        //
        // Tester feedback, Batch 5 (the join carries a Mechlab design,
        // `fee64e9`): a server started with `--custom-designs` judges a
        // joiner's design itself, under the lab's rules, from its own
        // archive. The design's reader and judge (`design.rs`, moved here
        // from `mercs-coop`, which re-exports it) read configurations through
        // the shell's `Archive`, with the active ADDONS' variants as the
        // client's lab holds them, so the server names `mercs-shell`: a
        // headless crate with nothing external, over crates the server
        // reached already. The edge came in with that work and failed this
        // test in the batch's closing checks: widened here by the closing
        // session and put to the owner in the Batch 5 report, who accepted
        // it on 2026-12-18 ("The new crate dependency is fine with me").
        (
            "mercs-server",
            entry(
                &[
                    "mercs-addons",
                    "mercs-app",
                    "mercs-assets",
                    "mercs-campaign",
                    "mercs-master",
                    "mercs-maths",
                    "mercs-net",
                    "mercs-netclient",
                    "mercs-session",
                    "mercs-shell",
                    "mercs-sim",
                ],
                &["crossterm", "libc", "windows-sys"],
            ),
        ),
    ])
}

fn workspace_root() -> PathBuf {
    // .../crates/mercs-app -> .../
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("manifest directory should sit two levels below the workspace root")
        .to_path_buf()
}

/// Collect dependency names from every dependency table in a manifest.
///
/// The manifests in this workspace are hand-written and simple, so a section
/// scanner is enough. It deliberately refuses anything it was not built to
/// understand rather than skipping it, because a parser that silently ignores a
/// construct would let exactly the dependency this test exists to catch slip
/// through. That failure mode — a check that passes because it looked at
/// nothing — has bitten this project more than once.
fn dependencies_of(manifest: &str, crate_name: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut in_dependency_table = false;
    for raw in manifest.lines() {
        let line = raw.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            // `[target.'cfg(...)'.dependencies]` (mac-perf's macOS `wgpu`
            // feature) is a dependency table like any other: its edges are
            // checked the same. Any other form under `[target.` is refused.
            let kind = match line.strip_prefix("[target.") {
                Some(rest) => {
                    let table = rest.strip_suffix(']').and_then(|r| r.rsplit_once('.'));
                    assert!(
                        table.is_some_and(|(cfg, kind)| {
                            !cfg.is_empty()
                                && matches!(
                                    kind,
                                    "dependencies" | "dev-dependencies" | "build-dependencies"
                                )
                        }),
                        "{crate_name}: {line} is a target-specific table this test does \
                         not understand; extend it rather than bypassing it"
                    );
                    format!("[{}]", table.map_or("", |(_, kind)| kind))
                }
                None => line.to_string(),
            };
            in_dependency_table = matches!(
                kind.as_str(),
                "[dependencies]" | "[dev-dependencies]" | "[build-dependencies]"
            );
            continue;
        }
        if !in_dependency_table {
            continue;
        }
        // `serde.workspace = true` is a dotted key whose first segment is the
        // dependency; a crate name can never contain a dot, so this is safe.
        let key = line.split('=').next().unwrap_or_default().trim();
        let name = key
            .trim_matches('"')
            .split('.')
            .next()
            .unwrap_or_default()
            .trim();
        assert!(
            !name.is_empty(),
            "{crate_name}: could not read a dependency name from {raw:?}"
        );
        found.insert(name.to_string());
    }
    found
}

/// A target's dependency table is read as one; any other target form is
/// refused, as an unknown table always was.
#[test]
fn a_target_dependency_table_is_read_and_other_target_forms_refused() {
    let manifest = "[dependencies]\nwgpu = \"26\"\n\n\
                    [target.'cfg(target_os = \"macos\")'.dependencies]\n\
                    metal = { version = \"1\" }\n\n[features]\nx = []\n";
    let found = dependencies_of(manifest, "sample");
    assert_eq!(
        found,
        BTreeSet::from(["metal".to_string(), "wgpu".to_string()])
    );
    let refused = std::panic::catch_unwind(|| {
        dependencies_of("[target.'cfg(unix)'.dependencies.metal]\n", "sample")
    });
    assert!(refused.is_err(), "a dotted target table is refused");
}

fn members(workspace_manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut in_members = false;
    for raw in workspace_manifest.lines() {
        let line = raw.trim();
        if line.starts_with("members") {
            in_members = true;
            continue;
        }
        if in_members {
            if line.starts_with(']') {
                break;
            }
            let path = line.trim_matches(|c| c == '"' || c == ',' || c == ' ');
            if !path.is_empty() {
                names.push(path.to_string());
            }
        }
    }
    names
}

#[test]
fn the_dependency_graph_matches_the_authorised_architecture() {
    let root = workspace_root();
    let workspace_manifest =
        std::fs::read_to_string(root.join("Cargo.toml")).expect("workspace manifest should exist");
    let member_paths = members(&workspace_manifest);

    // Guard against the check that silently passes: if the member list failed
    // to parse, everything below would trivially agree with nothing.
    assert_eq!(
        member_paths.len(),
        authorised().len(),
        "workspace members {member_paths:?} do not match the authorised set; \
         a new crate must be added to this test deliberately"
    );

    let expected = authorised();
    let mut total_edges = 0usize;

    for path in &member_paths {
        let manifest_path = root.join(path).join("Cargo.toml");
        let manifest = std::fs::read_to_string(&manifest_path)
            .unwrap_or_else(|_| panic!("{} should be readable", manifest_path.display()));
        let name = path.rsplit('/').next().expect("member path has a name");
        let (allowed_internal, allowed_external) = expected
            .get(name)
            .unwrap_or_else(|| panic!("{name} is a workspace member with no authorised entry"));

        let actual = dependencies_of(&manifest, name);
        total_edges += actual.len();

        let (internal, external): (BTreeSet<_>, BTreeSet<_>) = actual
            .iter()
            .map(String::as_str)
            .partition(|d| d.starts_with("mercs-"));

        assert_eq!(
            internal,
            allowed_internal.clone(),
            "{name}: internal dependencies differ from the authorised architecture"
        );
        assert_eq!(
            external,
            allowed_external.clone(),
            "{name}: external dependencies differ from the authorised architecture"
        );
    }

    assert!(
        total_edges >= 8,
        "parsed only {total_edges} dependency edges across the workspace, which \
         suggests the manifest scanner failed rather than that the workspace is \
         small"
    );
}

/// The condition ADR 0006 actually protects, stated on its own so that a
/// failure names the right thing.
#[test]
fn the_deterministic_kernels_carry_no_engine_dependency() {
    let root = workspace_root();
    for kernel in ["mercs-sim", "mercs-formats"] {
        let manifest = std::fs::read_to_string(root.join("crates").join(kernel).join("Cargo.toml"))
            .expect("kernel manifest should exist");
        let deps = dependencies_of(&manifest, kernel);
        for dep in &deps {
            assert!(
                !dep.starts_with("mercs-assets")
                    && !dep.starts_with("mercs-render")
                    && !dep.starts_with("mercs-app"),
                "{kernel} depends on {dep}, which inverts the dependency direction \
                 ADR 0006 requires"
            );
        }
    }
}

/// **ADR 0022's line, enforced rather than documented: a mission may not draw
/// an authored polygon.**
///
/// That decision let the campaign shell carry geometry this project authored —
/// `mercs_client::bay`, the Mech bay behind the campaign screens — and refused
/// it to everything else. The whole content of the decision is the refusal, and
/// the check it asks for is the simplest one there is: **the crates a mission
/// is built out of must not know the authored scene format exists.**
///
/// A source scan rather than a dependency scan, because the bay is a module of
/// the client binary and no crate could depend on it even if it wanted to. What
/// could happen — and what this catches — is the format, or the vocabulary that
/// comes with it, migrating down into `mercs-app` or `mercs-assets` because it
/// was convenient. A mission's polygons come out of `MW2.PRJ` and a corpus test
/// can measure them against the archive; the moment one of them does not, that
/// property is gone and no test can tell anybody.
///
/// `mercs-render` is **not** on this list and that is deliberate. It carries
/// `SmoothFace` and `Stage::faces_smooth`, which are a rendering path and not a
/// scene format: the bay is their only caller, no mission pass reaches them,
/// and the decision that put them there is the same ADR. What must not spread
/// is authored *content*, not the ability to shade one.
#[test]
fn no_mission_crate_knows_the_authored_scene_format() {
    let root = workspace_root();
    // Words that exist only because something authored geometry. `bay` alone
    // is far too common a substring to look for — it is in "Mech bay" in a
    // dozen comments — so these are the names, not the noun.
    let authored = [
        "mercs_client::bay",
        "crate::bay",
        "DEFAULT_SCENE",
        "MERCS_BAY_SCENE",
        "mech-bay.scene",
        // ADR 0043: a remade Mech's package is the client's; no mission crate
        // reads it, so the simulation keeps the archive's rig whatever is
        // installed.
        "crate::remake",
        "mercs_client::remake",
        "mercs-remake-package",
        "MERCS_REMAKE",
    ];
    for crate_name in ["mercs-app", "mercs-assets", "mercs-sim", "mercs-formats"] {
        let source = root.join("crates").join(crate_name).join("src");
        let mut checked = 0usize;
        let mut stack = vec![source.clone()];
        while let Some(directory) = stack.pop() {
            let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| {
                panic!("{} should be readable: {error}", directory.display())
            });
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|extension| extension != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{} should read: {error}", path.display()));
                checked += 1;
                for word in authored {
                    assert!(
                        !text.contains(word),
                        "{} names `{word}`, which belongs to the shell's authored Mech \
                         bay. ADR 0022 lets the shell carry geometry this project \
                         authored and refuses it to a mission; a mission crate that \
                         learns the authored format is how that refusal stops being \
                         true.",
                        path.display()
                    );
                }
            }
        }
        // **The scan has to have looked at something.** A check that passes
        // because it walked an empty directory is the failure mode this file's
        // own parser note warns about.
        assert!(
            checked > 0,
            "no source was scanned under {}; this check passed by looking at nothing",
            source.display()
        );
    }
}

#[test]
fn mercs_sim_depends_on_the_maths_alone() {
    let root = workspace_root();
    let manifest = std::fs::read_to_string(root.join("crates/mercs-sim/Cargo.toml"))
        .expect("mercs-sim manifest should exist");
    assert!(
        dependencies_of(&manifest, "mercs-sim")
            .iter()
            .all(|d| d == "mercs-maths"),
        "mercs-sim has acquired a dependency. That may be correct, but it is a \
         deliberate change to the architecture and belongs in this test and in \
         an ADR, not in a manifest alone."
    );
}
