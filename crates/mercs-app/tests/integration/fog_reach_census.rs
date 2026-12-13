#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08, C141): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`. Its one
// assertion (108 mission scenes) is also made by the corpus censuses that stay.
//! **Whether the Enhanced fog's range fits inside the frame's far distance**
//! (N11, fog to 1.25 km): a census over every mission scene of the `VIEW`
//! record's far, the `SKYGND.PAR` record's `density` and fog, and the
//! world placements that stand beyond a fog range.
//!
//! The client's far is the greater of the `VIEW` far and the record's fog
//! distance (`mercs_client::reach`, the labelled departure of 2026-09-11).
//! Enhanced fogs to a tuned range instead of the record's, so where the far
//! is shorter than that range the world would end before the fog completes
//! and its cut edges would stand against the sky. This prints, for each
//! scene, the far, the record's fog, whether the scene authors a clear
//! (all-zero) `density`, and how many placements lie wholly or partly
//! beyond 750 m and 1.25 km of the map's centre and of each other's tops.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --features instruments --test integration \
//!   fog_reach_census -- --ignored --nocapture
//! ```
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::bwd;

/// Units to a metre in this archive.
const METRE: f32 = 100.0;
/// The two Enhanced ranges compared: wave 3's 750 m and N11's 1.25 km.
const RANGES: [f32; 2] = [75_000.0, 125_000.0];

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn fog_reach_census() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("read archive");
    let parameters = mercs_app::environment::read_beside(std::path::Path::new(&path));
    let resources = assembly::bwd_resources(&bytes);
    let mut scenes = 0usize;
    let mut clear = 0usize;
    let mut no_record = 0usize;
    let mut short = [0usize; 2];
    let mut fars = Vec::new();
    for scene in assembly::mission_scenes(&resources) {
        scenes += 1;
        let closure = assembly::closure_of(&resources, &scene);
        let view = closure
            .iter()
            .find_map(|(_, resource)| bwd::parse_view(resource));
        let record = parameters.for_scene(&scene);
        let density = record.and_then(|r| r.density());
        let record_fog = record.and_then(|r| r.fog_distance());
        let view_far = view.unwrap_or(bwd::ViewRecord::STATIC).far as f32;
        let far = view_far.max(record_fog.unwrap_or(0.0));
        let is_clear = density == Some([0.0; 3]);
        if is_clear {
            clear += 1;
        }
        if record.is_none() || record_fog.is_none() {
            no_record += 1;
        }
        let fogged = !is_clear && record_fog.is_some();
        for (i, range) in RANGES.iter().enumerate() {
            if fogged && far < *range {
                short[i] += 1;
            }
        }
        // How much of the world lies past each range from the map's centre.
        let built = world::assemble(&bytes, &closure);
        let mut beyond = [0usize; 2];
        let mut farthest = 0.0f32;
        for range in built.placement_faces.values() {
            let mut nearest = f32::MAX;
            for face in &built.faces[range.clone()] {
                for p in &face.positions[..face.corners] {
                    let r = (p.x * p.x + p.z * p.z).sqrt();
                    nearest = nearest.min(r);
                    farthest = farthest.max(r);
                }
            }
            for (i, limit) in RANGES.iter().enumerate() {
                if nearest < f32::MAX && nearest > *limit {
                    beyond[i] += 1;
                }
            }
        }
        fars.push(far);
        println!(
            "{scene}: VIEW far {:.0} m{}; record fog {}; density {}; client far {:.0} m; \
             fogged {fogged}; placements wholly beyond 750 m {} and 1.25 km {}; farthest corner {:.0} m",
            view_far / METRE,
            if view.is_some() { "" } else { " (static)" },
            record_fog.map_or("none".to_owned(), |d| format!("{:.0} m", d / METRE)),
            density.map_or("none".to_owned(), |d| format!("{d:?}")),
            far / METRE,
            beyond[0],
            beyond[1],
            farthest / METRE,
        );
    }
    fars.sort_by(f32::total_cmp);
    println!(
        "scenes={scenes}; clear (all-zero density)={clear}; no fog record={no_record}; \
         fogged with the client far short of 750 m={} and of 1.25 km={}; \
         client far min {:.0} m, median {:.0} m, max {:.0} m",
        short[0],
        short[1],
        fars.first().copied().unwrap_or(0.0) / METRE,
        fars.get(fars.len() / 2).copied().unwrap_or(0.0) / METRE,
        fars.last().copied().unwrap_or(0.0) / METRE,
    );
    assert_eq!(scenes, 108, "every mission scene");
}
