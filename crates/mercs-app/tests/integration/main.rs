//! Every integration test of `mercs-app`, in one binary.
//!
//! One binary rather than one per file, because on the owner's Mac every
//! newly linked executable waits about 20 seconds for a security scan before
//! it may start, and the scans run one at a time: a change under `mercs-sim`
//! relinked some 95 test binaries and queued half an hour of them. Run one
//! module with
//! `cargo test -p mercs-app --test integration <module>:: -- --ignored`.

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

mod ai_drive_diagnostic;
mod ai_lead_diagnostic;
mod aim_diagnostic;
mod airborne_targets;
mod aircraft;
mod alpha_strike_diagnostic;
mod ammunition_corpus;
mod architecture;
mod avoidance_diagnostic;
mod balance_census;
mod basin_landing;
mod box_rules;
mod buz1_mesa;
mod celestial_census;
mod class2_census;
mod common;
mod conformance;
mod corpus_actor_classes;
mod corpus_destroyed_forms;
mod corpus_nuke_palette;
mod damage_appearance_reaches_the_draw;
mod debris_gravity_census;
mod debris_roof_census;
mod difficulty;
mod disable_on_leg;
mod distant_silhouettes;
mod dropship_places;
mod durability_scale;
mod elemental_diagnostic;
mod emplacements;
mod empty_sections;
mod entry_flags;
mod face_task_census;
mod fire_origin_skeleton;
mod flamer_heat;
mod fly_on_census;
mod flyer_wrecks;
mod flying_craft;
mod fog_reach_census;
mod formation_frame;
mod go_direct;
mod ground_quad;
mod heat_override_diagnostic;
mod held_dropships;
mod held_wake;
mod helicopters;
mod hitbox_diagnostic;
mod hud_parity;
mod identify_marks;
mod incoming_alert;
mod invisible_contact;
mod kill_credit;
mod leg_diagnostic;
mod lethality_diagnostic;
mod limb_articulation;
mod lofted_shot;
mod manoeuvre_diagnostic;
mod mcc1_ending;
mod mercnet_maps;
mod missile_aim_comparison;
mod mission_collision;
mod mission_fight;
mod mission_holds;
mod mission_instruction;
mod mission_world;
mod objective_endings;
mod obstacle_side;
mod palette_census;
mod parked_actors;
mod path_clearance;
mod path_task_holds;
mod player_attack;
mod relief_ai;
mod relief_cliffs;
mod render_chassis;
mod render_cockpit;
mod render_effects;
mod render_groups;
mod render_mission_world;
mod render_model;
mod render_projectiles;
mod render_scene;
mod render_textured_chassis;
mod render_textured_world;
mod resident_world_census;
mod restored_images;
mod roof_tiers;
mod scenery_search;
mod scripted_nuke;
mod sheet_floats;
mod sig1_bearings;
mod sky_binding;
mod soak;
mod sound_task_census;
mod spa2_drop;
mod spa2_fighters;
mod spa2_paths;
mod spawn_beside;
mod spawn_ground;
mod spin_task_census;
mod splash_centre;
mod splash_sphere;
mod start_inside;
mod structure_footing;
mod support_kinds;
mod tanks;
mod vehicle_alignment;
mod vehicle_hits;
mod weapon_loadouts;
mod world_collision;
mod world_repairs;
mod wreck_debris;
mod wreck_parts_and_roads;
