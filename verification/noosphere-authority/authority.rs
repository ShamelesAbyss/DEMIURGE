//! Standalone consumer fixture, not linked into the Android or DEMIURGE build.
use demiurge_core::{WADE_MAX, biome_field::Biome, lab_snapshot,
    surface_dynamics::Weather, surface_region::{REGION_SIDE, SurfaceInput, SurfaceRegion},
    terrain_edits::TerrainEdits, wildlife_grid::{AnimalId, Species, WildlifeGrid, WildlifeTick}};
use eidolith::cortex::{ActivationKind, AgentBrainSnapshot, AgentHandle, ControllerMode,
    CortexRuntime, FallbackPolicy, NetworkDescriptor};

const SEED: u64=887;
const SIDE: usize=REGION_SIDE as usize;
const EAST: usize=0;
const NATIVE_FALLBACK: usize=1;

fn descriptor() -> NetworkDescriptor {
    let mut d=NetworkDescriptor::dense_seeded(198,1,2,2,true,
        ActivationKind::ClampedLinear,ActivationKind::ClampedLinear,SEED,0.0).unwrap();
    d.output_bias=vec![0.75,0.0]; // declared test preference, not a learned claim
    d
}

fn runtime(saved:Option<&AgentBrainSnapshot>) -> (CortexRuntime,AgentHandle) {
    let mut rt=CortexRuntime::new(SEED,2);
    let tmpl=rt.register_template(&descriptor()).unwrap();
    let a=match saved {
        Some(s)=>rt.restore_agent(tmpl,s).unwrap(),
        None=>rt.create_agent(tmpl,1,ControllerMode::ActiveLearning,true,SEED,0.0).unwrap(),
    };
    rt.set_fallback_policy(a,FallbackPolicy::FixedAction(NATIVE_FALLBACK)).unwrap();
    (rt,a)
}

fn passable(r:&SurfaceRegion,x:u16,y:u16) -> bool {
    let (ox,oy)=r.origin();
    r.tile(ox+x,oy+y).is_some_and(|c| c.water<=u16::from(WADE_MAX) && c.lava==0 && !c.burning)
}

#[derive(Debug,PartialEq)]
struct Outcome {
    selected:usize,
    destination:(u16,u16),
    before:u16,
    after:u16,
    forage:u64,
    reward:f32,
    ledger:WildlifeTick,
}

fn tick(region:&mut SurfaceRegion,grid:&mut WildlifeGrid,cortex:&mut CortexRuntime,agent:AgentHandle) -> Outcome {
    // Stage the real native world transition; no reward flows from a proposal.
    let mut next_region=region.clone();
    next_region.step(Weather::default()).unwrap();
    let before=grid.animals()[0];
    let mut next_grid=grid.clone();
    let ledger=next_grid.step(|x,y|passable(&next_region,x,y)).unwrap();
    let after=next_grid.animals()[0];
    assert_eq!(before.id,AnimalId(1));
    assert_eq!(before.id,after.id);
    assert_eq!(next_region.tick_count(),ledger.tick);
    let east=(before.x+1,before.y);
    let reached=(after.x,after.y);
    // V0 adapter delegates actual movement to existing authority. EAST is
    // admissible only if the staged game rule actually commits that move.
    let mask=[passable(&next_region,east.0,east.1)&&reached==east,true];
    let old_brain=cortex.snapshot_agent(agent).unwrap();
    cortex.observe_snapshot(agent,&[f32::from(before.energy)/100.0]).unwrap();
    let choice=cortex.infer_single(agent,ledger.tick,&mask).unwrap();
    assert!(mask[choice.selected_action]);
    assert!(!choice.used_fallback, "this is the host's legal fallback action, not CORTEX Paused mode");
    let proposed_brain=cortex.snapshot_agent(agent).unwrap();
    assert_eq!(proposed_brain.last_reward,old_brain.last_reward);
    assert_eq!(proposed_brain.last_executed_action,old_brain.last_executed_action);
    *region=next_region;
    *grid=next_grid;
    let reward=((f32::from(after.energy)-f32::from(before.energy))/16.0).clamp(-1.0,1.0);
    cortex.record_outcome(agent,choice.selected_action,reward,ledger.tick).unwrap();
    let stats=cortex.apply_learning_budgeted(agent,ledger.tick).unwrap();
    assert_eq!(stats.reward,reward);
    assert_eq!(cortex.snapshot_agent(agent).unwrap().last_executed_action,Some(choice.selected_action));
    assert_eq!(ledger.forage_before-ledger.forage_eaten,ledger.forage_after);
    assert_eq!(ledger.energy_before-ledger.metabolism+ledger.grazing_energy,ledger.energy_after);
    Outcome{selected:choice.selected_action,destination:reached,before:before.energy,
        after:after.energy,forage:ledger.forage_eaten,reward,ledger}
}

#[test]
fn withhold_flooded_preference_and_reward_only_native_commit_with_exact_replay() {
    let mut terrain=TerrainEdits::new(SEED);
    terrain.paint((258..=263).flat_map(|y|(258..=263).map(move|x|(x,y))),Biome::Grass).unwrap();
    let mut region=SurfaceRegion::new(&terrain,260,260).unwrap();
    assert_eq!(region.origin(),(256,256));
    let mut forage=vec![0;SIDE*SIDE]; forage[4*SIDE+5]=40; forage[4*SIDE+3]=24;
    let mut grid=WildlifeGrid::new(SEED,REGION_SIDE,REGION_SIDE,forage).unwrap();
    assert_eq!(grid.spawn(Species::Grazer,4,4,32,|x,y|passable(&region,x,y)).unwrap(),AnimalId(1));
    let (mut cortex,agent)=runtime(None);
    let (mut probe,p)=runtime(None);
    probe.observe_snapshot(p,&[0.32]).unwrap();
    assert_eq!(probe.infer_single(p,1,&[true,true]).unwrap().selected_action,EAST);
    let probe_before=probe.snapshot_agent(p).unwrap();
    assert!(matches!(probe.infer_single(p,1,&[false,false]),Err(eidolith::cortex::CortexError::NoAvailableAction)));
    assert_eq!(probe.snapshot_agent(p).unwrap(),probe_before);
    assert!(passable(&region,5,4));
    assert!(region.inject(261,260,SurfaceInput::Water,64).unwrap().accepted>0);
    let got=tick(&mut region,&mut grid,&mut cortex,agent);
    assert!(!passable(&region,5,4));
    assert_eq!(got.selected,NATIVE_FALLBACK);
    assert_eq!((got.destination,got.before,got.after,got.forage,got.reward),((3,4),32,43,4,11.0/16.0));
    assert_eq!(grid.forage()[4*SIDE+5],40,"withheld east stock is untouched");
    assert_eq!(grid.forage()[4*SIDE+3],20);
    let world=lab_snapshot::snapshot(&terrain,&region,&grid).unwrap();
    let brain=cortex.snapshot_agent(agent).unwrap();
    let restored=lab_snapshot::restore(&world).unwrap();
    let (mut other_region,mut other_grid)=restored.experiment.unwrap();
    let (mut other,other_agent)=runtime(Some(&brain));
    assert_eq!(world,lab_snapshot::snapshot(&restored.terrain,&other_region,&other_grid).unwrap());
    for _ in 0..6 {
        assert_eq!(tick(&mut region,&mut grid,&mut cortex,agent),
            tick(&mut other_region,&mut other_grid,&mut other,other_agent));
        assert_eq!(cortex.snapshot_agent(agent).unwrap(),other.snapshot_agent(other_agent).unwrap());
        assert_eq!(lab_snapshot::snapshot(&terrain,&region,&grid).unwrap(),
            lab_snapshot::snapshot(&restored.terrain,&other_region,&other_grid).unwrap());
    }
    println!("released CORTEX preference {EAST} withheld; native fallback {got:?}; six exact replay ticks");
}
