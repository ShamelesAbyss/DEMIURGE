//! Standalone evaluation of EIDOLITH v0.6.0 AION & NOOSPHERE subsystems
//! against DEMIURGE Operation Pantheon's requirements.
//!
//! Runs out-of-tree against a pinned local EIDOLITH checkout so DEMIURGE's
//! `Cargo.toml` / `Cargo.lock` remain strictly zero-dependency and offline.

use std::time::Instant;

use eidolith::aegis_governor::AegisProfile;
use eidolith::chronos::{ChronosConfig, ChronosEntity, ChronosWorld, InterestPoint};
use eidolith::cortex::{
    ActivationKind, CORTEX_FORMAT_VERSION, ControllerMode, CortexRuntime, DirectedEdge,
    LearningConfig, NetworkDescriptor, TopologyKind,
};
use eidolith::hereditas::{ProbabilityQ16, ReproductionKey, TraitRule, recombine_v1};
use eidolith::hyperion::{ChunkCoord, EntityId, HyperionExecutor};
use eidolith::mnemosyne::{
    EpisodeRecord, MemoryBudgetConfig, MemoryStore, Provenance, SpatialRecord,
};
use eidolith::oracle::{
    MetricValue, ORACLE_SCHEMA_VERSION, OracleProfiler, OracleReplaySettings, OracleTickRecord,
    SubsystemTimingsUs,
};

fn main() {
    println!("=== AION / NOOSPHERE SUBSYSTEM EVALUATION ===");

    // 1. CORTEX compact dense recurrent neural inference benchmark
    let mut cortex = CortexRuntime::new(4507, 256);
    let mut ih_edges = Vec::new();
    for dst in 0..6u16 {
        for src in 0..8u16 {
            ih_edges.push(DirectedEdge {
                src,
                dst,
                weight: ((i32::from(src) * 7 + i32::from(dst) * 11) % 15 - 7) as f32 * 0.08,
            });
        }
    }
    let mut hh_edges = Vec::new();
    for dst in 0..6u16 {
        for src in 0..6u16 {
            hh_edges.push(DirectedEdge {
                src,
                dst,
                weight: if src == dst { 0.25 } else { 0.0 },
            });
        }
    }
    let mut ho_edges = Vec::new();
    for dst in 0..8u16 {
        for src in 0..6u16 {
            ho_edges.push(DirectedEdge {
                src,
                dst,
                weight: ((i32::from(src) * 5 + i32::from(dst) * 13) % 15 - 7) as f32 * 0.09,
            });
        }
    }
    let desc = NetworkDescriptor {
        version: CORTEX_FORMAT_VERSION,
        template_tag: 0x5041_4e54,
        input_count: 8,
        hidden_count: 6,
        output_count: 8,
        topology: TopologyKind::Dense,
        hidden_activation: ActivationKind::Tanh,
        output_activation: ActivationKind::HardTanh,
        recurrent: true,
        ih_edges,
        hh_edges,
        ho_edges,
        hidden_bias: vec![0.0; 6],
        output_bias: vec![0.0; 8],
        default_learning: LearningConfig::default(),
    };
    let tpl = cortex.register_template(&desc).expect("register template");
    let mut agents = Vec::with_capacity(64);
    for i in 0..64u64 {
        let h = cortex
            .create_agent(tpl, i + 1, ControllerMode::FrozenInference, false, 4507, 0.0)
            .expect("create cortex agent");
        agents.push(h);
    }
    let sensors = [0.4f32, -0.2, 0.7, 0.1, 0.0, 0.3, -0.5, 0.2];
    let mask = [true; 8];
    let t0 = Instant::now();
    let rounds = 100u64;
    let mut score_sum = 0.0f32;
    for r in 0..rounds {
        for &h in &agents {
            cortex.observe_snapshot(h, &sensors).expect("observe");
            let prop = cortex.infer_single(h, r, &mask).expect("infer single");
            score_sum += prop.scores[prop.selected_action];
        }
    }
    let cortex_us = t0.elapsed().as_micros();
    let per_infer_ns = cortex_us * 1000 / u128::from(rounds * agents.len() as u64);
    let snap = cortex.snapshot_agent(agents[0]).expect("snapshot agent");
    println!(
        "CORTEX_OK: agents=64 rounds={rounds} total_us={cortex_us} per_infer_ns={per_infer_ns} runtime_bytes={} snap_hidden={} snap_ih_deltas={} score_sum={score_sum:.3}",
        cortex.tracked_memory_bytes(),
        snap.hidden_state.len(),
        snap.weight_deltas.len(),
    );

    // 2. MNEMOSYNE 6-bank bounded memory store & privacy boundary
    let mut mem = MemoryStore::new(MemoryBudgetConfig::compact());
    mem.ensure_agent(1).expect("agent 1");
    mem.ensure_agent(2).expect("agent 2");
    mem.record_spatial(
        1,
        SpatialRecord {
            cell_x: 78,
            cell_y: 80,
            tag_id: 1,
            confidence: 0.9,
            observed_tick: 10,
            expiry_tick: 100,
            provenance: Provenance::ObservedFact,
            priority: 4,
        },
    )
    .expect("record spatial");
    mem.record_episode(
        1,
        EpisodeRecord {
            tick: 10,
            kind_id: 12,
            cell_x: 78,
            cell_y: 80,
            other_actor: 0,
            valence: -0.7,
            significance: 5,
        },
    )
    .expect("record episode");
    let cross_ok = mem
        .transfer_spatial_if_in_range(1, 2, (78, 80), (79, 80), 2, 1, 11)
        .expect("transfer near");
    let cross_blocked = mem
        .transfer_spatial_if_in_range(1, 2, (78, 80), (95, 95), 2, 1, 12)
        .expect("transfer far");
    println!(
        "MNEMOSYNE_OK: compact_caps=4/bank transfer_in_range={cross_ok} transfer_out_of_range={cross_blocked}"
    );

    // 3. HEREDITAS deterministic recombination parity
    let rules = [
        TraitRule {
            min: 0,
            max: 127,
            inherit_a: ProbabilityQ16::HALF,
            mutation: ProbabilityQ16::from_raw(8192).unwrap(),
            max_delta: 8,
        };
        6
    ];
    let pa = [80u16, 70, 50, 60, 75, 90];
    let pb = [40u16, 90, 80, 45, 55, 50];
    let c1 = recombine_v1(&pa, &pb, &rules, ReproductionKey { world_seed: 4507, birth_ordinal: 1 })
        .expect("recombine 1");
    let c2 = recombine_v1(&pa, &pb, &rules, ReproductionKey { world_seed: 4507, birth_ordinal: 1 })
        .expect("recombine 2");
    assert_eq!(c1, c2);
    println!(
        "HEREDITAS_OK: deterministic_eq=true child={:?} inherited_mask={:#x} eff_mut={:#x}",
        c1.values, c1.inherited_from_a, c1.effective_mutations
    );

    // 4. HYPERION persistent worker pool determinism (1 vs 4 workers)
    let items: Vec<u64> = (0..1024).collect();
    let mut ex1 = HyperionExecutor::new(1, 64).expect("1 worker");
    let mut ex4 = HyperionExecutor::new(4, 64).expect("4 workers");
    let r1 = ex1
        .map_indexed_deterministic(&items, 16, |_i, &v| {
            v.wrapping_mul(6364136223846793005).wrapping_add(1)
        })
        .expect("map 1");
    let r4 = ex4
        .map_indexed_deterministic(&items, 16, |_i, &v| {
            v.wrapping_mul(6364136223846793005).wrapping_add(1)
        })
        .expect("map 4");
    assert_eq!(r1, r4);
    println!("HYPERION_OK: items=1024 workers_1_eq_4=true");

    // 5. CHRONOS multi-observer world & CHR1 round-trip
    let mut chronos = ChronosWorld::new(ChronosConfig::standard(4507)).expect("chronos");
    chronos
        .spawn_entity(
            ChunkCoord { x: 0, y: 0 },
            ChronosEntity {
                id: EntityId(1),
                is_named: true,
                species_id: 1,
                lineage_id: 1,
                energy: 100,
                irreversible_flags: 0,
                payload_tag: 0,
                local_x: 4,
                local_y: 4,
            },
        )
        .expect("spawn named");
    chronos.set_observers(vec![InterestPoint {
        observer_id: 1,
        x: 0,
        y: 0,
        full_radius_chunks: 1,
        reduced_radius_chunks: 3,
        aggregate_radius_chunks: 5,
    }]);
    let chr1 = chronos.encode_chr1().expect("encode chr1");
    let chronos_re = ChronosWorld::decode_chr1(&chr1).expect("decode chr1");
    assert_eq!(chronos.state_hash(), chronos_re.state_hash());
    println!(
        "CHRONOS_OK: chr1_bytes={} tracked_bytes={} named={} hash_eq=true",
        chr1.len(),
        chronos.tracked_bytes(),
        chronos.named_identity_count()
    );

    // 6. AEGIS Governor profile ceilings
    for p in [
        AegisProfile::Efficiency,
        AegisProfile::Balanced,
        AegisProfile::Performance,
        AegisProfile::Overdrive,
    ] {
        let c = p.ceilings();
        println!(
            "AEGIS_PROFILE: {:?} workers={} cache_mb={} particles={} lumen_tier={} budget_pct={}",
            p,
            c.max_workers,
            c.max_cache_bytes / (1024 * 1024),
            c.max_particles,
            c.lumen_tier,
            c.target_budget_ratio_pct
        );
    }

    // 7. ORACLE read-only profiler & unavailable-FPS honesty
    let mut oracle = OracleProfiler::new(true, 64, 1).expect("oracle");
    oracle.record_tick(OracleTickRecord {
        tick: 1,
        state_hash: chronos.state_hash(),
        timings: SubsystemTimingsUs {
            chronos_us: 120,
            total_tick_us: 120,
            ..SubsystemTimingsUs::default()
        },
        present_fps: MetricValue::Unavailable("no_physical_android_device"),
        ..OracleTickRecord::default()
    });
    let replay = OracleReplaySettings {
        schema_version: ORACLE_SCHEMA_VERSION,
        scenario_id: "pantheon-aion-eval",
        seed: 4507,
        workers: 4,
        aegis_profile: 1,
        capability_mask: 0,
        git_sha: "2fd856309ec4ab59da8cbd4d62896404790d1c62",
        hardware_class: "windows_x86_64_host",
    };
    let json = oracle.export_oracle_json(&replay, 64 * 1024).expect("oracle json");
    assert!(json.contains("unavailable"));
    println!("ORACLE_OK: json_bytes={} present_fps_marked_unavailable=true", json.len());
}
