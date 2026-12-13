//! **`mercs-headless`**: a mission flown with no window, no sound device and
//! no GPU (ADR 0111, the multiplayer plan's phase 1).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" mercs-headless --replay-check <flight.json>
//! ```
//!
//! `--replay-check` builds a recorded flight's mission as its recording
//! says, steps it to the recording's end with the recording's inputs, and
//! compares a checkpoint every second, as the client's `--replay-check`
//! does (`mercs_session::replay`): it prints the same last line, `every one
//! of its N checkpoints matched` or where it drifted, and exits 0 only when
//! every checkpoint matched.

use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some(file) = arguments
        .iter()
        .position(|a| a == "--replay-check")
        .and_then(|at| arguments.get(at + 1))
    else {
        eprintln!("usage: MERCS_PRJ=<MW2.PRJ> mercs-headless --replay-check <flight.json>");
        return ExitCode::from(2);
    };
    let Ok(path) = std::env::var("MERCS_PRJ") else {
        eprintln!("MERCS_PRJ is not set; point it at an original MW2.PRJ");
        return ExitCode::from(2);
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("MERCS_PRJ is {path:?} but could not be read: {error}");
            return ExitCode::from(2);
        }
    };
    let flight = match mercs_session::flight_record::Flight::load(std::path::Path::new(file)) {
        Ok(flight) => flight,
        Err(reason) => {
            eprintln!("flight: {reason}");
            return ExitCode::from(2);
        }
    };
    let started = std::time::Instant::now();
    let mut built = match mercs_session::replay::assemble(&bytes, flight) {
        Ok(built) => built,
        Err(reason) => {
            eprintln!("flight: {reason}");
            return ExitCode::from(2);
        }
    };
    let built_in = started.elapsed();
    let matched = mercs_session::replay::fly(&mut built);
    println!(
        "headless: {} built in {:.1} s, flown to tick {} in {:.1} s",
        built.scene,
        built_in.as_secs_f64(),
        built.session.runtime.tick,
        (started.elapsed() - built_in).as_secs_f64()
    );
    if matched {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
