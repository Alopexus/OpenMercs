//! **`MERCS_CONTACT_TRACE=1`: who the player ran into, and whether it is drawn.**
//!
//! The run log's `contact: a Mech ...` line says the player's own sweep met an
//! actor and nothing more; the `nearest AI actor` beside it is a guess by
//! distance, and a total cannot attribute. This lever names the actor the
//! sweep resolved against, `runtime.pilots[0].collision.partner` (`+0x7C`), on every
//! step it is set: its table index, its slot, group and class, the chassis
//! and the HUD label it was spawned with, where it stands, the radius the
//! sweep measured it by, and what the client draws for it.
//!
//! It reads the runtime after the step and changes nothing in it, so a
//! replay with it on matches its checkpoints exactly as one without. Lines go
//! to stdout and to the run log (`MERCS_LOG`).
//!
//! Made 2026-10-14 for the owner's sig2scn1 flight, whose Mech stood pressed
//! against something nobody could see.

use crate::Client;

/// The lever's name.
pub const ENV: &str = "MERCS_CONTACT_TRACE";

/// Whether the lever is on: any value but `0`, `off` or empty. Read once.
#[must_use]
pub fn wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| {
        std::env::var(ENV).is_ok_and(|value| !matches!(value.trim(), "" | "0" | "off"))
    })
}

/// The trace line for this step, if the player's sweep met an actor.
#[must_use]
pub fn line(client: &Client) -> Option<String> {
    let runtime = &client.runtime;
    let other = runtime.pilots[0].collision.partner?;
    let player = runtime.pilots[0].mech.position;
    let mut text = format!(
        "contact trace: the player at ({:.0}, {:.0}, {:.0}) radius {:.0} met actor {other}",
        player.x, player.y, player.z, runtime.pilots[0].mech.spec.collision_radius
    );
    let chassis = client.actor_chassis.get(other).map(String::as_str);
    let label = client.actor_labels.get(other).map(String::as_str);
    text.push_str(&format!(
        "; chassis {:?}, label {:?}",
        chassis.unwrap_or("?"),
        label.unwrap_or("?")
    ));
    match runtime
        .ai
        .iter()
        .enumerate()
        .find(|(_, actor)| actor.actor_index == other)
    {
        Some((slot, actor)) => {
            let mech = &actor.mech;
            let (dx, dy, dz) = (
                mech.position.x - player.x,
                mech.position.y - player.y,
                mech.position.z - player.z,
            );
            text.push_str(&format!(
                "; AI slot {slot} group {} class {}{}{}{}, power state {}{}{}; at ({:.0}, {:.0}, {:.0}), \
                 {:.0} off ({:.0} across); sphere radius {:.0} (sum {:.0}), vertical extent {:.0}, rests {:.0} up",
                actor.group,
                mech.spec.actor_class,
                if mech.is_emplacement() { " (emplacement)" } else { "" },
                if mech.flies() { " (flies)" } else { "" },
                if mech.is_shared_family_vehicle() { " (vehicle)" } else { "" },
                mech.power.state,
                if mech.destroyed { ", destroyed" } else { "" },
                if mech.scattered { ", scattered" } else { "" },
                mech.position.x,
                mech.position.y,
                mech.position.z,
                (dx * dx + dy * dy + dz * dz).sqrt(),
                (dx * dx + dz * dz).sqrt(),
                mech.spec.collision_radius,
                mech.spec.collision_radius + runtime.pilots[0].mech.spec.collision_radius,
                mech.spec.vertical_extent,
                mech.spec.rest_height,
            ));
        }
        None => text.push_str("; not in the AI list"),
    }
    if runtime.nuke_markers.get(other).copied().unwrap_or(false) {
        text.push_str(if runtime.nuke_markers_pass_through {
            "; a nuke marker, passed through (so this contact should not happen)"
        } else {
            "; a nuke marker, solid (MERCS_NUKE_MARKERS or a recording before RULE 20)"
        });
    }
    text.push_str("; drawn: ");
    text.push_str(&drawn(client, other, chassis));
    Some(text)
}

/// What the client draws for the actor at `index`, and if nothing, why.
fn drawn(client: &Client, index: usize, chassis: Option<&str>) -> String {
    let Some(name) = client.drawn_chassis(index) else {
        return "nothing: no chassis was recorded for it".to_owned();
    };
    let mut parts = Vec::new();
    if Some(name) != chassis {
        parts.push(format!("as {name:?}"));
    }
    match client.models.get(name) {
        None => parts.push("no archive model loaded (the client draws a stand-in box)".to_owned()),
        Some(model) if model.is_empty() => {
            parts.push("an archive model with no triangles (a stand-in box)".to_owned());
        }
        Some(model) => {
            let (mut across, mut low, mut high) = (0.0_f32, f32::MAX, f32::MIN);
            for vertex in model.triangles.iter().flatten() {
                across = across.max((vertex.x * vertex.x + vertex.z * vertex.z).sqrt());
                low = low.min(vertex.y);
                high = high.max(vertex.y);
            }
            parts.push(format!(
                "archive model of {} triangles in {} parts, {across:.0} across from its centre, \
                 height {low:.0} to {high:.0}",
                model.triangles.len(),
                model.parts
            ));
        }
    }
    if client
        .faces_for(name, client.team_of_actor(index))
        .is_none()
    {
        parts.push("no bound faces (a stand-in box)".to_owned());
    }
    if let Some(mission) = client.remade.as_ref() {
        parts.push(if mission.draws(name) {
            if client.on_model_frame(index) {
                "remade package holds it but a vehicle draws the archive's".to_owned()
            } else {
                "drawn from its remade package".to_owned()
            }
        } else {
            "no remade package, the archive's".to_owned()
        });
    }
    parts.join(", ")
}
