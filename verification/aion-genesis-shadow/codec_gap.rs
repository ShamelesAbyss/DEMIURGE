use eidolith::genesis_alife::{GenesisAdaptationMode,GenesisConfig,GenesisRuntime,HabitatState,TrophicRole};
fn main(){
 let mut config=GenesisConfig::standard(4507);
 config.adaptation=GenesisAdaptationMode::FrozenModelFallback;
 config.sexual_reproduction=false;
 (config.juvenile_ticks,config.elder_ticks,config.max_age_ticks)=(2,4,6);
 config.repro_energy_threshold=1_000_000;
 let mut live=GenesisRuntime::new(config).unwrap();
 live.add_habitat(HabitatState{habitat_id:0,temp_c:20.,moisture:0.5,hazard:0.,
  food_stock:500,food_cap:500,food_regen_per_tick:20,carrying_capacity:20,
  migrated_in:0,migrated_out:0,births:0,deaths:0});
 live.spawn_founder(0,TrophicRole::Herbivore,100,1.,20.).unwrap();
 for _ in 0..2 {live.step_tick();}
 let memory_only=live.encode_gns2().unwrap();
 let mut restored=GenesisRuntime::decode_gns2(&memory_only).unwrap();
 let r=restored.config();
 assert_eq!(live.state_hash(),restored.state_hash());
 assert_eq!((r.juvenile_ticks,r.elder_ticks,r.max_age_ticks,r.repro_energy_threshold,r.sexual_reproduction),(8,55,80,140,true));
 for _ in 0..4 { live.step_tick(); restored.step_tick(); }
 assert_eq!(live.live_count(),0); assert!(restored.live_count()>0);
 println!("same checkpoint hash at tick 2, but custom age thresholds 2/4/6 reopen as 8/55/80; tick 6 population direct={} restored={}; {} bytes, memory only",live.live_count(),restored.live_count(),memory_only.len());
}
