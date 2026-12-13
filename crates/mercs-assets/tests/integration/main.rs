//! Every integration test of `mercs-assets`, in one binary.
//!
//! One binary rather than one per file, because on the owner's Mac every
//! newly linked executable waits about 20 seconds for a security scan before
//! it may start, and the scans run one at a time: a change under `mercs-sim`
//! relinked some 95 test binaries and queued half an hour of them. Run one
//! module with
//! `cargo test -p mercs-assets --test integration <module>:: -- --ignored`.

mod anim_diagnose;
mod corpus_actor_spawn;
mod corpus_ai;
mod corpus_chassis;
mod corpus_class3_models;
mod corpus_cockpit;
mod corpus_damage_appearance;
mod corpus_effect_library;
mod corpus_eye_node;
mod corpus_foot_contact;
mod corpus_formation_menu;
mod corpus_geometry;
mod corpus_group_placement;
mod corpus_hangar_parts;
mod corpus_hud_art;
mod corpus_include_transform;
mod corpus_leg_rig;
mod corpus_mesh_chain;
mod corpus_mission;
mod corpus_mission_groups;
mod corpus_mission_music;
mod corpus_part_nodes;
mod corpus_path_tasks;
mod corpus_pilot_voices;
mod corpus_planet_gates;
mod corpus_planted_walk;
mod corpus_section_tags;
mod corpus_static_object_spawns;
mod corpus_statics;
mod corpus_vehicle_models;
mod corpus_winding;
mod walk_cycle_reverse;
