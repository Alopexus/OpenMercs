// Included inside mission_runtime's tests to exercise the actual callers.
#[test]
fn scenery_search_runtime_callers_match_exhaustive_after_updates() {
    let mut mission = engagement(&[(0.0, 4000.0)]);
    mission.scenery = (0..256)
        .map(|i| {
            Target::cube(
                SCENERY_TARGET_BASE + i,
                Vector3 {
                    x: (i % 16) as f32 * 1500.0 - 12000.0,
                    y: 500.0,
                    z: (i / 16) as f32 * 1500.0,
                },
                300.0,
            )
        })
        .collect();
    let ray = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };
    let swept = |value: Option<SweptWorld>| match value {
        None => String::from("none"),
        Some(SweptWorld::Collision(hit)) => format!("collision {hit:?}"),
        Some(SweptWorld::Ground { position, support }) => {
            format!("ground {position:?} {support:?}")
        }
    };
    for phase in 0..4 {
        mission.scenery[8].min.z += phase as f32 * 250.0;
        mission.scenery[8].max.z += phase as f32 * 250.0;
        mission.scenery[8].sphere_centre.z += phase as f32 * 250.0;
        if phase == 1 {
            mission.scenery_removed.insert(8);
        }
        mission.scenery_index.rebuild(&mission.scenery);
        mission.scenery.push(Target::cube(
            SCENERY_TARGET_BASE + mission.scenery.len() as u32,
            Vector3 {
                x: 0.0,
                y: 500.0,
                z: 1000.0,
            },
            250.0,
        ));
        let from = Vector3 {
            x: 0.0,
            y: 500.0,
            z: -2000.0,
        };
        let to = Vector3 { z: 3000.0, ..from };
        let request = ProbeRequest {
            probe: 0,
            direction: 0,
            lateral: 0.0,
            forward: 6000.0,
            lateral_origin_offset: 0.0,
        };
        let indexed = (
            mission.aim_ray(from, ray, u32::MAX),
            mission.aim_reach(from, ray, u32::MAX).to_bits(),
            swept(mission.sweep_world(from, to, &mission.pilots[0].mech)),
            mission.obstacle_world(0).probe(request),
            mission.line_of_fire_blocked_in_world(0, mission.actor_handles[0].unwrap()),
        );
        mission.scenery_index.clear();
        let exhaustive = (
            mission.aim_ray(from, ray, u32::MAX),
            mission.aim_reach(from, ray, u32::MAX).to_bits(),
            swept(mission.sweep_world(from, to, &mission.pilots[0].mech)),
            mission.obstacle_world(0).probe(request),
            mission.line_of_fire_blocked_in_world(0, mission.actor_handles[0].unwrap()),
        );
        assert_eq!(indexed, exhaustive, "phase {phase}");
        mission.step(&MechInput::default());
        assert_eq!(
            mission
                .scenery_index
                .candidates(from, to, mission.scenery.len())
                .count(),
            mission.scenery.len()
        );
    }
}
