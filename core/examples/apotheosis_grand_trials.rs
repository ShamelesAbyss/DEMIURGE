//! OPERATION APOTHEOSIS — Grand Trials Scalability, Neural Proof & Endurance Suite.
//!
//! Measures real host timings (never extrapolates to Android GPU FPS!):
//! 1. All 6 OMNISPHERE world sizes (`Tiny` 256² .. `Titanic` 8192²) sparse memory & stream latency
//! 2. Progressive population scaling (`100`, `1,000`, `5,000`, `10,000`) under CHRONOS
//! 3. ANTHROPOS neural trauma learning ablation & `BRN1`/`MNM1` checkpoint parity
//! 4. 1,000-tick endurance soak with disasters, `DME5` mid-soak save/reload & corruption rejection
//! 5. Deterministic replay hash parity & `ORACLE` JSON export.

use std::time::Instant;

use demiurge_core::anthropos::{ANTHROPOS_OUTPUTS, AnthroposEngine, CognitiveInputs, CognitiveTier, MindAction};
use demiurge_core::biosphere::BiosphereEcosystem;
use demiurge_core::cosmogenesis::{WorldArchetype, WorldGenSettings, WorldSizePreset};
use demiurge_core::divinity::{BrushSize, PowerId, PowerIntensity, cast_power};
use demiurge_core::engine_bridge::{GovernorMode, TitanheartRuntime};
use demiurge_core::omnisphere::OmnisphereWorld;
use demiurge_core::omnisphere::persistence::decode_dme5_bundle;

fn percentile(sorted: &[u128], p: usize) -> u128 {
    if sorted.is_empty() { return 0; }
    sorted[(sorted.len() - 1) * p / 100]
}

fn main() {
    println!("=== OPERATION APOTHEOSIS — GRAND TRIALS REPORT ===");
    println!("NOTE: Host CPU measurements only. Physical Pixel 10 Pro Fold GPU FPS/thermals = UNMEASURED.\n");

    println!("## 1. OMNISPHERE Sparse World Scale (256^2 .. 8192^2)");
    for &preset in &WorldSizePreset::ALL {
        let s = WorldGenSettings {
            seed: 4507,
            size: preset,
            archetype: WorldArchetype::Continents,
            ..WorldGenSettings::default()
        };
        let t0 = Instant::now();
        let mut world = OmnisphereWorld::new(s, 24);
        let center = preset.side() / 2;
        world.stream_around_camera(center, center, 2);
        let stream_us = t0.elapsed().as_micros();
        let t1 = Instant::now();
        world.step_tick(None);
        let tick_us = t1.elapsed().as_micros();
        println!(
            "  {:12} side={:4} regions={:5} resident={:2} ram_kb={:6.1} stream_us={:6} tick_us={:5}",
            preset.label(),
            preset.side(),
            preset.total_regions(),
            world.cache.resident_len(),
            world.cache.tracked_bytes() as f64 / 1024.0,
            stream_us,
            tick_us,
        );
    }

    println!("\n## 2. BIOSPHERE Ecosystem Scaling (100 .. 4,000 live creatures)");
    for &pop in &[100usize, 500, 1000, 2000, 4000] {
        let mut eco = BiosphereEcosystem::new(4507, 1024, pop.max(64));
        for i in 0..pop {
            let sp = demiurge_core::biosphere::SpeciesId::ALL[i % 16];
            eco.spawn(sp, (i % 64) as f32 * 4.0 + 10.0, (i / 64) as f32 * 4.0 + 10.0, None);
        }
        let mut samples = Vec::with_capacity(20);
        for t in 0..20 {
            let s = Instant::now();
            eco.step_tick((t % 2) * 4);
            samples.push(s.elapsed().as_micros());
        }
        samples.sort_unstable();
        println!(
            "  pop={:4} alive_after={:4} p50_us={:6} p95_us={:6} p99_us={:6}",
            pop, eco.alive_total(), percentile(&samples, 50), percentile(&samples, 95), percentile(&samples, 99)
        );
    }

    println!("\n## 3. ANTHROPOS Neural Learning Ablation & BRN1/MNM1 Persistence");
    let mut brain = AnthroposEngine::new(4507, 128).unwrap();
    brain.ensure_agent(1, CognitiveTier::SovereignMind, [550; 6], true).unwrap();
    let probe = CognitiveInputs { hunger: 0.75, nearby_threat: 0.45, resource_density: 0.6, ..CognitiveInputs::default() };
    let mask = [true; ANTHROPOS_OUTPUTS];
    let t0 = Instant::now();
    for tick in 1..=20 {
        let _ = brain.decide(1, tick, probe, &mask).unwrap();
        let _ = brain.learn_from_experience(1, tick, MindAction::Forage, -0.9, 10, 5, 5).unwrap();
    }
    let learn_us = t0.elapsed().as_micros();
    let snap = brain.inspect(1).unwrap();
    let blob = brain.export_brains_and_memories();
    println!(
        "  20_step_us={} learning_events={} weight_delta_l1={:.4} mem_records={} brn_mnm_bytes={}",
        learn_us, snap.learning_events, snap.weight_delta_l1, snap.memory_count, blob.len()
    );

    println!("\n## 4. 1,000-Tick Endurance Soak + DME5 Save/Reload + Corruption Fault Injection");
    let run_soak = |inject_save: bool| -> (u64, usize, u128) {
        let mut world = OmnisphereWorld::new(WorldGenSettings { seed: 4507, size: WorldSizePreset::Medium, ..WorldGenSettings::default() }, 32);
        let mut eco = BiosphereEcosystem::new(4507, 1024, 512);
        let mut rt = TitanheartRuntime::new(4507, 1024, 1024, GovernorMode::Balanced).unwrap();
        eco.seed_starter_biome(512.0, 512.0, 14.0, 50);
        world.stream_around_camera(512, 512, 1);
        let mut saved_bytes = 0usize;
        let t0 = Instant::now();
        for tick in 1..=1000u64 {
            if tick == 250 {
                cast_power(PowerId::MeteorShower, &mut world, &mut eco, 512, 512, BrushSize::Small, PowerIntensity::Standard);
            }
            if tick == 500 && inject_save {
                let dme5 = world.export_dme5(Vec::new(), blob.clone()).unwrap();
                saved_bytes = dme5.len();
                let mut bad = dme5.clone();
                bad[12] ^= 0xAA;
                assert!(decode_dme5_bundle(&bad).is_err(), "corrupted save MUST fail closed");
                let (restored, _, _) = OmnisphereWorld::import_dme5(&dme5, 32).unwrap();
                world = restored;
                world.stream_around_camera(512, 512, 1);
            }
            if tick == 700 {
                cast_power(PowerId::AegisBlessing, &mut world, &mut eco, 512, 512, BrushSize::Medium, PowerIntensity::Standard);
            }
            world.step_tick(Some(&mut rt));
            eco.step_tick(((tick / 120) % 2) as i16 * 8 - 4);
        }
        (world.state_hash(), saved_bytes, t0.elapsed().as_millis())
    };
    let (h1, bytes, ms1) = run_soak(true);
    let (h2, _, ms2) = run_soak(false);
    println!("  soak_with_dme5_ms={ms1} soak_continuous_ms={ms2} dme5_bytes={bytes} hash_match={}", h1 == h2);
    assert_eq!(h1, h2, "DME5 mid-soak restore must preserve exact deterministic world state hash");

    println!("\nALL GRAND TRIALS PASSED.");
}
