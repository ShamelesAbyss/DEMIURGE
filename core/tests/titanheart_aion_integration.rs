use demiurge_core::engine_bridge::{
    AegisGovernorBridge, AegisProfile, ENGINE_RELEASE_REV, ChronosEntity, ChunkCoord, EntityId,
    GovernorMode, OracleTelemetryBridge, recommended_worker_count, SubsystemTimingsUs,
    ThermalState, TitanheartRuntime,
};

#[test]
fn nexus_validates_all_aion_capabilities() {
    let rt = TitanheartRuntime::new(4507, 512, 512, GovernorMode::Balanced).expect("init");
    assert!(rt.nexus.has_all_aion());
    assert_eq!(rt.nexus.version_tuple(), (0, 6, 0));
    assert_eq!(ENGINE_RELEASE_REV, "e35589df9d6f43b42ec987c7b088bde65bf0afd4");
}

#[test]
fn tiny_worlds_select_single_worker_to_avoid_barrier_overhead() {
    assert_eq!(recommended_worker_count(4, 100, 8), 1);
    assert_eq!(recommended_worker_count(64, 4096, 8), 8);
    assert_eq!(recommended_worker_count(32, 1024, 4), 4);
}

#[test]
fn aegis_auto_adaptive_scales_with_real_telemetry() {
    let mut gov = AegisGovernorBridge::new(GovernorMode::AutoAdaptive, 512 * 1024 * 1024);
    let fast = gov.update_telemetry(
        100_000,
        Some(300),
        Some(3_000),
        Some(1_500),
        Some(ThermalState::Nominal),
        Some(120),
        0,
        1024 * 1024,
    );
    assert_eq!(fast.profile, AegisProfile::Overdrive);
    assert_eq!(gov.max_foreground_quads(), 4096);

    let hot = gov.update_telemetry(
        200_000,
        Some(900),
        Some(32_000),
        Some(20_000),
        Some(ThermalState::Severe),
        Some(60),
        8,
        64 * 1024 * 1024,
    );
    assert_eq!(hot.profile, AegisProfile::Efficiency);
    assert_eq!(gov.max_foreground_quads(), 1024);
}

#[test]
fn oracle_marks_missing_hardware_fields_unavailable() {
    let mut gov = AegisGovernorBridge::new(GovernorMode::Balanced, 256 * 1024 * 1024);
    let dec = gov.update_telemetry(50_000, Some(300), Some(200), None, None, Some(60), 0, 0);
    let mut oracle = OracleTelemetryBridge::new(true, 64, 1).expect("oracle");
    oracle.record_tick(
        1,
        0x1234_5678,
        SubsystemTimingsUs {
            total_tick_us: 200,
            chronos_us: 50,
            atlas_us: 30,
            entropy_us: 70,
            ..SubsystemTimingsUs::default()
        },
        65_536,
        100,
        (1, 0, 0, 0),
        &dec,
        None,
        None,
    );
    assert_eq!(oracle.total_ticks_observed(), 1);
    let json = oracle
        .export_json("titanheart-test", 4507, 1, 1, "windows_host")
        .expect("json");
    assert!(json.contains("unavailable"));
    let csv = oracle.export_csv().expect("csv");
    assert!(csv.lines().count() >= 2);
}

#[test]
fn chronos_entropy_biosphere_step_deterministically() {
    let run = || {
        let mut rt = TitanheartRuntime::new(777, 256, 256, GovernorMode::Balanced).unwrap();
        rt.chronos.set_camera_observer(16, 16);
        rt.chronos
            .world
            .spawn_entity(
                ChunkCoord { x: 1, y: 1 },
                ChronosEntity {
                    id: EntityId(1),
                    is_named: true,
                    species_id: 1,
                    lineage_id: 10,
                    energy: 100,
                    irreversible_flags: 0,
                    payload_tag: 42,
                    local_x: 4,
                    local_y: 4,
                },
            )
            .unwrap();
        rt.atlas.request_visible(0, 0).unwrap();
        let _ = rt.atlas.poll_budget(4);
        for _ in 0..8 {
            rt.chronos.step_deterministic(None).unwrap();
            rt.entropy.step(None).unwrap();
            rt.biosphere.step();
        }
        rt.state_hash()
    };
    assert_eq!(run(), run());
}
