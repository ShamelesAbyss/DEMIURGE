use eidolith::genesis_alife::{
    GenesisAdaptationMode, GenesisConfig, GenesisRuntime, HabitatState, TrophicRole,
};

fn main() {
    let mut config = GenesisConfig::standard(4507);
    config.adaptation = GenesisAdaptationMode::FrozenModelFallback;
    config.sexual_reproduction = false;
    config.juvenile_ticks = 2;
    config.elder_ticks = 4;
    config.max_age_ticks = 6;
    config.repro_energy_threshold = 1_000_000;

    let mut live = GenesisRuntime::new(config).expect("valid config");
    live.add_habitat(HabitatState {
        habitat_id: 0,
        temp_c: 20.0,
        moisture: 0.5,
        hazard: 0.0,
        food_stock: 500,
        food_cap: 500,
        food_regen_per_tick: 20,
        carrying_capacity: 20,
        migrated_in: 0,
        migrated_out: 0,
        births: 0,
        deaths: 0,
    });
    live.spawn_founder(0, TrophicRole::Herbivore, 100, 1.0, 20.0)
        .expect("spawn founder");

    for _ in 0..2 {
        live.step_tick();
    }
    let gns2_bytes = live.encode_gns2().expect("encode gns2");
    let mut restored = GenesisRuntime::decode_gns2(&gns2_bytes).expect("decode gns2");

    let live_hash = live.state_hash();
    let restored_hash = restored.state_hash();
    assert_eq!(live_hash, restored_hash, "GNS2 hash matched immediately on restore");

    let rc = restored.config();
    println!("GNS2_BYTES={}", gns2_bytes.len());
    println!("TICK2_HASH_LIVE={live_hash:016x} TICK2_HASH_RESTORED={restored_hash:016x}");
    println!(
        "CONFIG_BEFORE=juvenile:2,elder:4,max_age:6,repro_e:1000000,sexual:false"
    );
    println!(
        "CONFIG_AFTER=juvenile:{},elder:{},max_age:{},repro_e:{},sexual:{}",
        rc.juvenile_ticks,
        rc.elder_ticks,
        rc.max_age_ticks,
        rc.repro_energy_threshold,
        rc.sexual_reproduction
    );

    for _ in 0..4 {
        live.step_tick();
        restored.step_tick();
    }
    println!(
        "TICK6_LIVE_COUNT={} TICK6_RESTORED_COUNT={}",
        live.live_count(),
        restored.live_count()
    );
    println!(
        "PR113_GNS2_CONTINUATION_GAP_REPRODUCED={}",
        live.live_count() != restored.live_count()
    );
    assert_eq!(live.live_count(), 0);
    assert!(restored.live_count() > 0);
}
