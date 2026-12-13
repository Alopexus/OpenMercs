//! **The input census through SDL3** (PLAN_FLIGHT_DEVICES, *Phase 0's second
//! trial*): the client's census ([`devices::census`], reused from
//! `crates/mercs-client/src/devices/` as it stands) with a second source
//! beside `record_gilrs`, SDL3's joystick subsystem ([`sdl3_source`]).
//!
//! ```text
//! sdl3-census --probe input-census     the census, as the client's probe
//! sdl3-census --list                   each device's identity, then exit
//! ```
//!
//! It answers to the client's census settings (`MERCS_CENSUS_SECONDS`,
//! `MERCS_CENSUS_OUT`, `MERCS_INPUT_SCRIPT`) and prints the lines the trial
//! runner waits for, so `tools/input-devices/run_trial.sh <this exe> <out>`
//! runs the trial on it unchanged. `MERCS_CENSUS_SOURCE=gilrs` reads
//! through `gilrs` instead, for a side-by-side run. SDL's own hints are read
//! from the environment as SDL reads them (`SDL_JOYSTICK_RAWINPUT=1`, ...).
//!
//! A scratch tool, outside the game's workspace: delete the folder to drop
//! the trial.

// The client's module, compiled here as it is there; the parts this tool
// does not call are the client's.
#[allow(dead_code)]
#[path = "../../../../crates/mercs-client/src/devices/mod.rs"]
mod devices;
mod sdl3_source;

use devices::census;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut say = |line: &str| println!("{line}");
    let code = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--list"] => match sdl3_source::list(&mut say) {
            Ok(()) => 0,
            Err(e) => {
                println!("FAIL: {e}");
                1
            }
        },
        ["--probe", "input-census"] => run(&mut say),
        _ => {
            eprintln!("usage: sdl3-census --probe input-census | --list");
            2
        }
    };
    std::process::exit(code);
}

/// The census as the client's `run` does it, with the source chosen.
fn run(say: &mut dyn FnMut(&str)) -> i32 {
    let source = std::env::var("MERCS_CENSUS_SOURCE").unwrap_or_else(|_| "sdl3".to_owned());
    let recorded = match devices::script::ScriptedDevices::from_env() {
        Some(scripted) => scripted.map(|s| census::Census::of_script(&s.script)),
        None => {
            let seconds = std::env::var(census::SECONDS)
                .ok()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|s| s.is_finite() && *s > 0.0)
                .unwrap_or(15.0);
            match source.as_str() {
                "gilrs" => census::record_gilrs(seconds, say),
                "sdl3" => sdl3_source::record_sdl3(seconds, say),
                other => Err(format!("MERCS_CENSUS_SOURCE={other}: sdl3 or gilrs")),
            }
        }
    };
    let census = match recorded {
        Ok(c) => c,
        Err(e) => {
            println!("FAIL: the census runs ({e})");
            return 1;
        }
    };
    let out = std::env::var_os(census::OUT)
        .filter(|v| !v.is_empty())
        .map_or_else(|| std::path::PathBuf::from("input-census.txt"), Into::into);
    if let Err(e) = std::fs::write(&out, census.report()) {
        println!("FAIL: {} not written: {e}", out.display());
        return 1;
    }
    println!("PASS: the report is written to {}", out.display());
    let found = !census.devices.is_empty();
    println!(
        "{}: {} devices are found",
        if found { "PASS" } else { "FAIL" },
        census.devices.len()
    );
    i32::from(!found)
}
