//! Explicit test-only Phase B consumer for one existing grazer. The regular
//! game cannot use this module. WildlifeGrid remains the sole source of truth
//! for occupancy, movement, forage, energy, starvation and predation.
use super::{Animal, AnimalId, Species, WildlifeCheckpoint, WildlifeGrid, WildlifeTick, MAX_ENERGY,
    MAX_FORAGE, VACANT, neural_fixture::{Controller, Decision, Intent, OutputAllele, PolicyError, REWARD_CAP, SNAPSHOT_BYTES}};
use crate::{WADE_MAX, surface_region::SurfaceRegion};
mod sidecar;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Trial {
    grid: WildlifeGrid,
    controller: Controller,
    origin: (u16, u16),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrialValues {
    habitat: WildlifeCheckpoint,
    controller: [u8; SNAPSHOT_BYTES],
    origin: (u16,u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrialError {
    MissingOrWrongOwner,
    WrongRegion,
    InvalidCheckpoint,
    TrialSealed,
    StepExhausted,
    Neural(PolicyError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Plan {
    original: (u16,u16),
    default_destination: (u16,u16),
    accepted: (u16,u16),
    sensors: [i16;4],
    available: [bool;3],
    decision: Decision,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrialResult {
    ledger: WildlifeTick,
    plan: Option<Plan>,
    energy_before: u16,
    energy_after: Option<u16>,
    forage_eaten: u16,
    intake_energy: u16,
    reward: Option<i16>,
}

fn safe(region: &SurfaceRegion, (ox,oy): (u16,u16), x: u16, y: u16) -> bool {
    let Some((x,y)) = ox.checked_add(x).zip(oy.checked_add(y)) else { return false; };
    region.tile(x,y).is_some_and(|tile| tile.water <= u16::from(WADE_MAX) && tile.lava == 0 && !tile.burning)
}

impl Trial {
    fn new(grid: WildlifeGrid, region: &SurfaceRegion, who: AnimalId, learning: bool) -> Result<Self,TrialError> {
        let controller = Controller::new(who.0,learning).map_err(TrialError::Neural)?;
        let trial=Self {grid,controller,origin:region.origin()};
        trial.grazer()?;
        Ok(trial)
    }

    fn grazer(&self) -> Result<Animal,TrialError> {
        self.grid.animals().iter().find(|a| a.id.0==self.controller.agent_id() && a.species==Species::Grazer)
            .copied().ok_or(TrialError::MissingOrWrongOwner)
    }

    fn checkpoint(&self) -> TrialValues {
        TrialValues {habitat:self.grid.checkpoint(),controller:self.controller.snapshot(),origin:self.origin}
    }

    /// Paired values only. Uses the existing logical wildlife checkpoint and
    /// PR #14's isolated DNC1 policy bytes. A new live game save would also
    /// need authenticated binding/versioning with its Surface Lab terrain;
    /// this fixture restores only under a caller-provided matching region.
    fn restore(values: TrialValues, region: &SurfaceRegion) -> Result<Self,TrialError> {
        if values.origin!=region.origin() {return Err(TrialError::WrongRegion);}
        let grid=WildlifeGrid::from_checkpoint(values.habitat).map_err(|_| TrialError::InvalidCheckpoint)?;
        let controller=Controller::from_snapshot(&values.controller)
            .map_err(|_| TrialError::InvalidCheckpoint)?;
        // Completed neural decisions cannot outnumber world ticks.
        // Probe a clone to reject an unsettled checkpoint without changing the brain.
        // This fixture always snapshots after the authoritative outcome settles.
        if controller.decisions()>grid.tick_count() || controller.clone().discard().is_ok() {
            return Err(TrialError::InvalidCheckpoint);
        }
        let trial=Self {grid,controller,origin:values.origin};
        trial.grazer()?;
        Ok(trial)
    }

    fn step(&mut self, region: &SurfaceRegion) -> Result<TrialResult,TrialError> {
        self.step_with_allele(region, OutputAllele::NEUTRAL)
    }

    fn step_with_allele(&mut self, region: &SurfaceRegion, allele: OutputAllele) -> Result<TrialResult,TrialError> {
        if region.origin()!=self.origin {return Err(TrialError::WrongRegion);}
        let pre=self.grazer().map_err(|_| TrialError::TrialSealed)?.energy;
        // The tiny host fixture stages its one step on a clone so a rejected
        // neural transition cannot leave half a tick in source state. This is
        // deliberately not the normal no-allocation game/Android update.
        let mut next_grid=self.grid.clone();
        let mut next_brain=self.controller.clone();
        let id=AnimalId(next_brain.agent_id());
        let mut hook=StepHook { id, brain:&mut next_brain, allele, plan:None, error:None, eaten:0, gain:0 };
        let ledger=next_grid.step_internal(|x,y| safe(region,self.origin,x,y),Some(&mut hook))
            .ok_or(TrialError::StepExhausted)?;
        if let Some(e)=hook.error {return Err(TrialError::Neural(e));}
        let plan=hook.plan;
        let balance=(hook.eaten,hook.gain);
        let after=next_grid.animals().iter().find(|a|a.id==id).map(|a|a.energy);
        let reward=if let Some(p)=plan {
            // Reconcile reward with actual end-of-tick survival, metabolism
            // and intake. Food cannot be claimed by inference; only the
            // existing WildlifeGrid grazing phase awards energy.
            let change=i16::try_from(after.unwrap_or(0)).expect("bounded energy")
                - i16::try_from(pre).expect("bounded energy");
            let reward=(change*4).clamp(-REWARD_CAP,REWARD_CAP);
            next_brain.settle(p.decision.intent,reward).map_err(TrialError::Neural)?;
            Some(reward)
        } else {None};
        self.grid=next_grid;
        self.controller=next_brain;
        Ok(TrialResult { ledger,plan,energy_before:pre,energy_after:after,
            forage_eaten:balance.0,intake_energy:balance.1,reward })
    }
}

pub(super) struct StepHook<'a> {
    id: AnimalId,
    brain: &'a mut Controller,
    allele: OutputAllele,
    plan: Option<Plan>,
    error: Option<PolicyError>,
    eaten: u16,
    gain: u16,
}

impl StepHook<'_> {
    pub(super) fn select(&mut self,grid: &WildlifeGrid, animal: Animal, here:usize, fallback:usize) -> usize {
        if animal.id != self.id || animal.species != Species::Grazer {return fallback;}
        // The default candidate is already scored/restricted by the actual
        // cardinal, occupancy and passability rules in WildlifeGrid. Holding
        // is a separate intent only when this cell is safe and the default
        // selects a distinct tile. A trapped animal earns no decision/reward.
        let available=[grid.passable[fallback], false, grid.passable[here] && here!=fallback];
        if !available.iter().any(|&v|v) {return fallback;}
        let open=grid.neighbors(animal.x,animal.y).into_iter().flatten()
            .filter(|&i|grid.passable[i] && grid.occupancy[i]==VACANT).count() as i16;
        // Bounded observations from the current phase only. Hunger is
        // measured after metabolism. Food is available on the deterministic
        // candidate; neighboring passability/occupancy is sampled once in
        // the same Movement phase. No world scan, hidden script, or memory reset.
        let sensors=[
            ((MAX_ENERGY-animal.energy)*256/MAX_ENERGY) as i16,
            (u32::from(grid.forage[fallback])*256/u32::from(MAX_FORAGE)) as i16,
            if grid.passable[here] {0} else {256},
            open*64,
        ];
        let decision=match self.brain.select_with_allele(sensors,available,self.allele) {
            Ok(d)=>d,
            Err(e)=>{self.error=Some(e);return fallback;}
        };
        let accepted=if decision.intent==Intent::Rest {here} else {fallback};
        assert!(grid.passable[accepted]);
        assert!(accepted==here || grid.occupancy[accepted]==VACANT);
        let pos=grid.coords(accepted);
        assert!(animal.x.abs_diff(pos.0)+animal.y.abs_diff(pos.1)<=1);
        self.plan=Some(Plan{original:(animal.x,animal.y),default_destination:grid.coords(fallback),
            accepted:pos,sensors,available,decision});
        accepted
    }

    pub(super) fn observe_grazing(&mut self, id: AnimalId, eaten: u16, gain: u16) {
        if id == self.id {
            self.eaten=eaten;
            self.gain=gain;
        }
    }
}

#[cfg(test)]
mod fixture {
    use super::*;
    use crate::{biome_field::Biome, terrain_edits::TerrainEdits, surface_region::SurfaceInput};

    fn land() -> SurfaceRegion {
        let mut edits=TerrainEdits::new(887);
        edits.paint((258..263).flat_map(|y|(258..263).map(move|x|(x,y))),Biome::Grass).unwrap();
        SurfaceRegion::new(&edits,260,260).unwrap()
    }

    fn seeded(region:&SurfaceRegion,food: u16,learning: bool) -> Trial {
        let origin=region.origin();
        let mut forage=vec![0;64];
        assert_eq!(origin,(256,256));
        forage[4*8+5]=food;
        let mut grid=WildlifeGrid::new(887,8,8,forage).unwrap();
        let id=grid.spawn(Species::Grazer,4,4,32,|x,y|safe(region,origin,x,y)).unwrap();
        Trial::new(grid,region,id,learning).unwrap()
    }

    fn assert_balance(res:&TrialResult) {
        let l=res.ledger;
        assert_eq!(l.forage_before-l.forage_eaten,l.forage_after);
        assert_eq!(l.energy_before-l.metabolism+l.grazing_energy+l.predator_energy-l.prey_energy_removed,l.energy_after);
        assert!(u64::from(res.forage_eaten)<=l.forage_eaten);
        assert!(u64::from(res.intake_energy)<=l.grazing_energy);
    }

    #[test]
    fn legal_grazer_action_changes_real_forage_ledger_and_local_policy() {
        let region=land();
        let mut learning=seeded(&region,18,true);
        let mut fixed=seeded(&region,18,false);
        let mut vanilla=learning.grid.clone();
        let initial=learning.checkpoint();
        let r=learning.step(&region).unwrap();
        let no= fixed.step(&region).unwrap();
        assert_balance(&r);
        let p=r.plan.unwrap();
        assert_eq!(p.original,(4,4));
        assert_eq!(p.accepted,(5,4));
        assert_eq!(p.decision.intent,Intent::Forage);
        assert_eq!(r.forage_eaten,4);
        assert_eq!(r.intake_energy,12);
        assert_eq!((r.energy_before,r.energy_after,r.reward),(32,Some(43),Some(32)));
        assert_eq!(r,no);
        let baseline=vanilla.step(|x,y|safe(&region,region.origin(),x,y)).unwrap();
        assert_eq!(r.ledger,baseline);
        assert_eq!(learning.grid.checkpoint(),vanilla.checkpoint());
        assert_eq!(learning.grid.animals()[0].id,AnimalId(1));
        assert_eq!(learning.grid.forage()[37],14);
        assert_ne!(learning.controller.learned_delta(),fixed.controller.learned_delta());
        assert_eq!(fixed.controller.learned_delta(),[[0;5];3]);
        assert_ne!(learning.checkpoint(),initial);
        println!("actual harvest: {:?}, forage {}, intake {}, E {}->{:?}, reward {:?}, learned {:?}",
            p.accepted,r.forage_eaten,r.intake_energy,r.energy_before,r.energy_after,r.reward,learning.controller.learned_delta());
    }

    #[test]
    fn opposite_actual_outcomes_and_same_probe_isolate_learned_delta() {
        let region=land();
        let mut with_food=seeded(&region,18,true);
        let mut dry=seeded(&region,0,true);
        let mut no_learning=seeded(&region,0,false);
        for _ in 0..4 {
            let good=with_food.step(&region).unwrap();
            let bad=dry.step(&region).unwrap();
            let control=no_learning.step(&region).unwrap();
            for r in [&good,&bad,&control] {assert_balance(r);}
            assert_eq!(good.reward,Some(32));
            assert_eq!(bad.reward,Some(-4));
            assert_eq!(bad.ledger,control.ledger);
            assert_eq!(bad.plan.unwrap().accepted,control.plan.unwrap().accepted);
        }
        for _ in 0..12 {
            for trial in [&mut dry,&mut no_learning] {
                let r=trial.step(&region).unwrap();
                assert_balance(&r);
                assert_eq!(r.reward,Some(-4));
            }
        }
        let mut good=with_food.controller.clone();
        let mut wrong=dry.controller.clone();
        let mut neutral=no_learning.controller.clone();
        // The probe is deliberately not a game decision. Identical neutral
        // input and discard-only washout align recurrent state without touching
        // trained deltas, isolating differences caused by real observed outcomes.
        let s=[0,0,0,64];
        for _ in 0..16 {
            for c in [&mut good,&mut wrong,&mut neutral] {
                c.select([0;4],[true,false,false]).unwrap();c.discard().unwrap();
            }
        }
        assert_eq!(good.hidden(),wrong.hidden());
        assert_eq!(wrong.hidden(),neutral.hidden());
        let a=good.select(s,[true,false,true]).unwrap();
        let b=wrong.select(s,[true,false,true]).unwrap();
        let z=neutral.select(s,[true,false,true]).unwrap();
        assert_eq!(a.intent,Intent::Forage);
        assert_eq!(b.intent,Intent::Rest);
        assert_eq!(z.intent,Intent::Forage);
        assert_ne!(a.scores,b.scores);
        assert_ne!(b.scores,z.scores);
        println!("identical post-washout probe: favorable {:?}, poor {:?}, ablation {:?}",a,b,z);
    }

    #[test]
    fn real_flood_blocks_destination_and_paired_checkpoint_replays_exactly() {
        let mut region=land();
        let mut trial=seeded(&region,18,true);
        trial.step(&region).unwrap();
        let snapshot=trial.checkpoint();
        let mut restored=Trial::restore(snapshot.clone(),&region).unwrap();
        assert_eq!(restored.checkpoint(),snapshot);
        // Flood the current food cell and its east neighbor inside the actual Surface Lab.
        let (x,y)=region.origin();
        region.inject(x+5,y+4,SurfaceInput::Water,40).unwrap();
        region.inject(x+6,y+4,SurfaceInput::Water,40).unwrap();
        for tick in 0..12 {
            let a=trial.step(&region).unwrap();
            let b=restored.step(&region).unwrap();
            assert_balance(&a);
            if tick==0 {
                let p=a.plan.unwrap();
                assert!(!p.available[2]); // Cannot hold on the flooded tile.
                assert_ne!(p.original,p.accepted);
                assert!(safe(&region,(x,y),p.accepted.0,p.accepted.1));
                assert_eq!(a.forage_eaten,0);
                assert_eq!(a.reward,Some(-4));
            }
            assert_eq!(a,b);
            assert_eq!(trial.checkpoint(),restored.checkpoint());
        }
    }

    #[test]
    fn trapped_grazer_and_wrong_owner_do_not_get_fake_training() {
        let mut region=land();
        let mut trial=seeded(&region,18,true);
        let (x,y)=region.origin();
        for (dx,dy) in [(4,4),(4,3),(3,4),(4,5),(5,4)] {
            region.inject(x+dx,y+dy,SurfaceInput::Water,40).unwrap();
        }
        let before=trial.controller.snapshot();
        let blocked=trial.step(&region).unwrap();
        assert_balance(&blocked);
        assert_eq!(blocked.plan,None);
        assert_eq!(blocked.reward,None);
        assert_eq!(blocked.energy_after,Some(31));
        assert_eq!(trial.controller.snapshot(),before);
        let mut broken=trial.checkpoint();
        broken.controller[4..12].copy_from_slice(&2u64.to_le_bytes());
        assert_eq!(Trial::restore(broken,&region),Err(TrialError::MissingOrWrongOwner));
        let mut broken=trial.checkpoint();
        broken.controller[12..20].copy_from_slice(&127u64.to_le_bytes());
        assert_eq!(Trial::restore(broken,&region),Err(TrialError::InvalidCheckpoint));
    }
}
