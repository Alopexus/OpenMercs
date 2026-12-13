//! **`MERCS_INPUT_LOG=1`: every key, touch and focus change a handler
//! receives, on the console** (the android lane, 2026-11-27). An
//! instrument: on the phone an arrow key did not move the title's
//! selection, and the first question was whether the key reached the client
//! at all. Unset, nothing is printed and nothing else changes.

use std::sync::OnceLock;
use winit::event::WindowEvent;

/// The lever's name.
pub const ENV: &str = "MERCS_INPUT_LOG";

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var(ENV).is_ok_and(|v| v == "1" || v == "on");
        if on {
            println!("input: {ENV} prints every key, touch and focus change");
        }
        on
    })
}

/// Print `event` if it is input and the lever is on; `who` names the
/// handler (`shell`, `flight`).
pub fn note(who: &str, event: &WindowEvent) {
    if !enabled() {
        return;
    }
    match event {
        WindowEvent::KeyboardInput {
            device_id, event, ..
        } => println!(
            "input: {who} key {:?} logical {:?} {:?}{} from {device_id:?}",
            event.physical_key,
            event.logical_key,
            event.state,
            if event.repeat { " repeat" } else { "" }
        ),
        WindowEvent::Touch(touch) => println!(
            "input: {who} touch {:?} id {} at ({:.0}, {:.0}) from {:?}",
            touch.phase, touch.id, touch.location.x, touch.location.y, touch.device_id
        ),
        WindowEvent::Focused(focused) => println!("input: {who} focused {focused}"),
        WindowEvent::Resized(size) => {
            println!("input: {who} resized to {}x{}", size.width, size.height);
        }
        WindowEvent::Occluded(occluded) => println!("input: {who} occluded {occluded}"),
        WindowEvent::MouseInput { state, button, .. } => {
            println!("input: {who} mouse {button:?} {state:?}");
        }
        _ => {}
    }
}
