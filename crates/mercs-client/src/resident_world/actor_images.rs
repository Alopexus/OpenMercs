//! **The images the archive actors bind** (task T4a, ADR 0047 section 11):
//! what the remade textures dress on the stage, by the image's place in
//! [`MissionWorld::images`](mercs_app::world::MissionWorld::images).
//!
//! An actor's faces are bound to the mission's own image list at load
//! (`Client::chassis_faces`, each team's camouflage in `team_faces`, the
//! company's crest in `company_faces`, and each chassis's wreck under its
//! `@wreck` key), so an actor's image is an index into the same list the
//! world's faces use. **Every chassis the mission loads is counted**: the
//! Mechs, the vehicles (tanks, hovercraft, submarines), the aircraft
//! (helicopters, fighters, DropShips), the emplacements, and each one's
//! wreck and the parts it throws, which draw its faces. **A chassis drawn
//! remade (ADR 0043) is not**: it keeps its own maps, live and wrecked.
use crate::Client;
use mercs_render::raster::Face;
use std::collections::{BTreeMap, BTreeSet};

/// The images the archive actors bind: faces per image, and the chassis by
/// kind, for the log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActorImages {
    /// Faces binding each image, by its index; empty for none.
    pub faces: Vec<usize>,
    /// The chassis counted, by kind from the raw actor class
    /// (`mercs_sim::mech`): `Mechs` (class 1, which `PEGASUS` and
    /// `VEHICLEI` author too), `emplacements` (3), `aircraft` (a vehicle
    /// that flies), `vehicles` (the rest).
    pub kinds: BTreeMap<&'static str, BTreeSet<String>>,
    /// The chassis left out because they are drawn remade.
    pub remade: BTreeSet<String>,
}

impl ActorImages {
    /// None: what the probe's comparisons and a review take.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// Whether any image is bound.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.faces.iter().all(|&n| n == 0)
    }

    /// The images bound, by index.
    pub fn images(&self) -> impl Iterator<Item = usize> + '_ {
        self.faces
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(i, _)| i)
    }

    /// **The archive actors' images in `client`'s mission**: every chassis's
    /// faces as authored, as each team wears them and with the company's
    /// crest, its wreck's too, less the chassis drawn remade.
    #[must_use]
    pub fn of(client: &Client) -> Self {
        let mut out = Self {
            faces: vec![0; client.world.images.len()],
            ..Self::default()
        };
        let remade = |name: &str| {
            let chassis = name.strip_suffix("@wreck").unwrap_or(name);
            client.remade.as_ref().is_some_and(|m| m.draws(chassis))
        };
        for (name, faces) in &client.chassis_faces {
            if remade(name) {
                out.remade.insert(name.clone());
                continue;
            }
            count(&mut out.faces, faces, None);
            let teams = client
                .team_faces
                .get(name)
                .into_iter()
                .flat_map(|t| t.values());
            for set in teams.chain(client.company_faces.get(name)) {
                count(&mut out.faces, set, Some(faces));
            }
        }
        let mut kinds: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
        let player = client.player_chassis.as_str();
        if !remade(player) && client.chassis_faces.contains_key(player) {
            kinds
                .entry("Mechs")
                .or_default()
                .insert(player.to_ascii_lowercase());
        }
        for actor in &client.runtime.ai {
            let Some(name) = client.actor_chassis.get(actor.actor_index) else {
                continue;
            };
            if remade(name) || !client.chassis_faces.contains_key(name) {
                continue;
            }
            let kind = if actor.mech.is_mech() {
                "Mechs"
            } else if actor.mech.is_emplacement() {
                "emplacements"
            } else if actor.mech.flies() {
                "aircraft"
            } else {
                "vehicles"
            };
            kinds
                .entry(kind)
                .or_default()
                .insert(name.to_ascii_lowercase());
        }
        out.kinds = kinds;
        out
    }

    /// The chassis by kind, for the log: `Mechs: a, b; vehicles: c`.
    #[must_use]
    pub fn described(&self) -> String {
        let mut parts: Vec<String> = self
            .kinds
            .iter()
            .map(|(kind, names)| {
                format!(
                    "{kind} {}",
                    names.iter().cloned().collect::<Vec<_>>().join(", ")
                )
            })
            .collect();
        if !self.remade.is_empty() {
            parts.push(format!(
                "drawn remade and left out: {}",
                self.remade.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        parts.join("; ")
    }
}

/// Add `faces`' images to `counts`; a team's or the company's set counts
/// only the faces it binds differently from the chassis's own (`base`).
fn count(counts: &mut [usize], faces: &[Face], base: Option<&[Face]>) {
    for (n, face) in faces.iter().enumerate() {
        if base.is_some_and(|base| base.get(n).map(|b| b.image) == Some(face.image)) {
            continue;
        }
        if let Some(slot) = face.image.and_then(|i| counts.get_mut(i)) {
            *slot += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A team's set adds only the faces its camouflage rebinds.
    #[test]
    fn a_teams_faces_count_where_they_differ() {
        let face = |image: Option<usize>| Face {
            image,
            ..Face::triangle([mercs_render::math::Vec3::new(0.0, 0.0, 0.0); 3], [0; 3])
        };
        let base = vec![face(Some(0)), face(Some(1)), face(None)];
        let team = vec![face(Some(0)), face(Some(2)), face(None)];
        let mut counts = vec![0; 3];
        count(&mut counts, &base, None);
        count(&mut counts, &team, Some(&base));
        assert_eq!(counts, vec![1, 1, 1]);
    }

    #[test]
    fn none_binds_nothing() {
        let none = ActorImages::none();
        assert!(none.is_empty());
        assert_eq!(none.images().count(), 0);
        let some = ActorImages {
            faces: vec![0, 3, 0, 1],
            ..ActorImages::default()
        };
        assert!(!some.is_empty());
        assert_eq!(some.images().collect::<Vec<_>>(), vec![1, 3]);
    }
}
