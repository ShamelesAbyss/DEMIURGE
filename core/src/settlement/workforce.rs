//! Opt-in resident work trial. Default native gameplay still calls Settlement::step.
//! One authoritative settlement owns stocks; residents authorize real quotas,
//! not independently editable copies or simulated walk paths.

use super::{capacity, passable, Settlement, SettlementCheckpointError, SettlementError,
    SettlementTick, SurfaceRegion, CENTER, FOUNDER_POP, MAX_HOUSES,
    POP_PER_HOUSE, SETTLEMENT_CHECKPOINT_BYTES, WOOD_PER_HOUSE};

pub mod world_codec;
mod codec;
pub use codec::{MAX_WORKFORCE_BYTES, WorkforceBytesError};

const CAP: usize = (FOUNDER_POP + MAX_HOUSES * POP_PER_HOUSE) as usize;
const FOOD_PER_WORKER: u16 = 6;
const WOOD_PER_WORKER: u16 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role { Rest, Forage, Timber }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resident {
    pub id: u64,
    pub last_role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub id: u64,
    pub role: Role,
    pub authorized: u16,
    pub gathered: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkforceStep {
    pub settlement: SettlementTick,
    pub work: Vec<Work>,
    pub deaths: Vec<u64>,
    pub birth: Option<u64>,
}

/// Typed checkpoint only. It intentionally has no on-disk or JNI format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkforceCheckpoint {
    pub settlement: [u8; SETTLEMENT_CHECKPOINT_BYTES],
    pub residents: Vec<Resident>,
    pub next_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkforceError {
    Settlement(SettlementError),
    Checkpoint(SettlementCheckpointError),
    InvalidRoster,
    IdExhausted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workforce {
    camp: Settlement,
    residents: Vec<Resident>,
    next_id: u64,
}

impl Workforce {
    /// Explicit opt-in; default gameplay never calls this.
    pub fn attach(camp: Settlement, region: &SurfaceRegion) -> Result<Self, WorkforceError> {
        let count = camp.population();
        let residents = (1..=u64::from(count)).map(|id| Resident { id, last_role: Role::Rest }).collect();
        Self::restore(WorkforceCheckpoint {
            settlement: camp.checkpoint_bytes(), residents, next_id: u64::from(count)+1,
        }, region)
    }

    /// Existing Second Hearth food/site transaction, with fresh resident IDs.
    pub fn reoccupy(&mut self, region: &SurfaceRegion) -> Result<(), WorkforceError> {
        let mut camp = self.camp.clone();
        camp.reoccupy(region).map_err(WorkforceError::Settlement)?;
        let end = self.next_id.checked_add(u64::from(camp.population()))
            .ok_or(WorkforceError::IdExhausted)?;
        let residents = (self.next_id..end).map(|id| Resident { id, last_role: Role::Rest }).collect();
        *self = Self { camp, residents, next_id: end };
        Ok(())
    }

    pub fn settlement(&self) -> &Settlement { &self.camp }
    pub fn residents(&self) -> &[Resident] { &self.residents }

    pub fn checkpoint(&self) -> WorkforceCheckpoint {
        WorkforceCheckpoint { settlement: self.camp.checkpoint_bytes(), residents: self.residents.clone(), next_id: self.next_id }
    }

    pub fn restore(saved: WorkforceCheckpoint, region: &SurfaceRegion) -> Result<Self, WorkforceError> {
        if saved.residents.len() > CAP || saved.next_id == 0 {
            return Err(WorkforceError::InvalidRoster);
        }
        let camp = Settlement::from_checkpoint_bytes(region,&saved.settlement).map_err(WorkforceError::Checkpoint)?;
        if saved.residents.len() != usize::from(camp.population())
            || saved.residents.first().is_some_and(|r| r.id == 0)
            || saved.residents.last().is_some_and(|r| r.id >= saved.next_id)
            || saved.residents.windows(2).any(|w| w[0].id >= w[1].id)
        {
            return Err(WorkforceError::InvalidRoster);
        }
        Ok(Self { camp, residents:saved.residents, next_id:saved.next_id })
    }

    /// After the terrain tick, assign one action per resident in stable ID
    /// order against current pantry, routes, and shelter costs. Report actual
    /// ledger intake, apportioned in that same order within each role.
    pub fn step(&mut self, region: &SurfaceRegion) -> Result<WorkforceStep, WorkforceError> {
        if !self.camp.lab_matches(region) { return Err(WorkforceError::Settlement(SettlementError::WrongLab)); }
        if self.camp.tick_count().checked_add(1) != Some(region.tick_count()) {
            return Err(WorkforceError::Settlement(SettlementError::NonconsecutiveTick));
        }
        let camp = &self.camp;
        let site = region.tile(camp.site.0,camp.site.1).expect("matched camp");
        let dry = passable(site);
        let sheltered = camp.shelter_food_access(site);
        let mut reachable = camp.cells.map(|cell| cell.and_then(|cell| region.tile(cell.x,cell.y)).is_some_and(passable));
        reachable[CENTER] |= sheltered;
        let routes = Settlement::gathering_routes(reachable);
        let mut food = 0u16;
        let mut wood = 0u16;
        for (i, cell) in camp.cells.iter().enumerate() {
            if !routes[i] || (sheltered && i == CENTER) { continue; }
            if let Some(cell) = cell {
                let (f,w) = capacity(cell.biome,region.tile(cell.x,cell.y).expect("matched cell"));
                food += cell.food.available_at(f);
                if dry { wood += cell.wood.available_at(w); }
            }
        }
        let stored = camp.ledger();
        let people = u16::from(camp.population());
        let food_target = if sheltered {
            people
        } else {
            // If a bed is empty, build the actual reserve required for the
            // next resident. Otherwise keep a second meal in reserve.
            people + camp.next_resident_food_requirement().unwrap_or(people)
        };
        let mut food_left = food.min(food_target.saturating_sub(stored.food.stored)).min(people*3);
        let construction = u16::from(MAX_HOUSES-camp.houses()) * WOOD_PER_HOUSE;
        let mut wood_left = if dry && stored.food.stored+food_left >= people {
            wood.min(construction.saturating_sub(stored.wood.stored)).min(people*2)
        } else { 0 };
        let mut work = Vec::with_capacity(self.residents.len());
        let mut quota = (0,0);
        for resident in &self.residents {
            let (role,authorized) = if food_left != 0 {
                let amount=food_left.min(FOOD_PER_WORKER); food_left-=amount; quota.0+=amount;
                (Role::Forage,amount)
            } else if wood_left != 0 {
                let amount=wood_left.min(WOOD_PER_WORKER); wood_left-=amount; quota.1+=amount;
                (Role::Timber,amount)
            } else { (Role::Rest,0) };
            work.push(Work {id:resident.id,role,authorized,gathered:0});
        }
        // A future ID-exhaustion failure cannot publish a partial camp tick.
        let mut staged=self.camp.clone();
        let settlement=staged.step_with_work(region, Some(quota)).map_err(WorkforceError::Settlement)?;
        let birth=if settlement.births==0 { None } else { Some(self.next_id) };
        let next_id=if birth.is_some() {
            self.next_id.checked_add(1).ok_or(WorkforceError::IdExhausted)?
        } else { self.next_id };
        let mut food_harvest=settlement.gathered_food;
        let mut wood_harvest=settlement.gathered_wood;
        for (resident, action) in self.residents.iter_mut().zip(&mut work) {
            resident.last_role=action.role;
            let stock=match action.role { Role::Forage=>&mut food_harvest, Role::Timber=>&mut wood_harvest, Role::Rest=>continue };
            action.gathered=(*stock).min(action.authorized);
            *stock-=action.gathered;
        }
        debug_assert_eq!((food_harvest,wood_harvest),(0,0));
        let deaths=self.residents.drain(usize::from(settlement.fed)..).map(|r|r.id).collect();
        if let Some(id)=birth { self.residents.push(Resident {id,last_role:Role::Rest}); }
        self.camp=staged;
        self.next_id=next_id;
        debug_assert_eq!(usize::from(self.camp.population()),self.residents.len());
        Ok(WorkforceStep {settlement,work,deaths,birth})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{biome_field::Biome, settlement_snapshot, surface_dynamics::Weather,
        surface_region::{SurfaceInput, REGION_SIDE, REGION_TILES}, terrain_edits::TerrainEdits,
        wildlife_grid::WildlifeGrid};
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU32,Ordering}};

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NONCE: AtomicU32 = AtomicU32::new(0);
            loop {
                let path=std::env::temp_dir().join(format!("dem-workforce-{}-{}",std::process::id(),
                    NONCE.fetch_add(1,Ordering::Relaxed)));
                match fs::create_dir(&path) {
                    Ok(())=>return Self(path),
                    Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},
                    Err(e)=>panic!("workforce fixture scratch: {e}"),
                }
            }
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn residents_authorize_real_work_change_roles_after_drain_and_replay_births_and_deaths() {
        const SEED: u64 = 1;
        const X: u16 = 80;
        const Y: u16 = 79;
        let mut terrain=TerrainEdits::new(SEED);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))),Biome::Forest).unwrap();
        let mut lab=SurfaceRegion::new(&terrain,X,Y).unwrap();
        let camp=Settlement::found(&lab,X,Y).unwrap();
        let mut legacy=camp.clone();
        let mut people=Workforce::attach(camp,&lab).unwrap();
        lab.step(Weather::default()).unwrap();
        let old=legacy.step(&lab).unwrap();
        let first=people.step(&lab).unwrap();
        assert_eq!((old.gathered_food,first.settlement.gathered_food),(6,4)); // quotas actually change stocks
        assert_eq!(first.work,vec![
            Work{id:1,role:Role::Forage,authorized:4,gathered:4},
            Work{id:2,role:Role::Timber,authorized:4,gathered:4},
        ]);
        assert_eq!(first.settlement.fed,2);

        // A player floods the anchor BEFORE the normal tick. Only pantry
        // meals are available until a later Drain actually opens the route.
        assert_eq!(lab.rain(X,Y,32).unwrap().accepted,160);
        lab.step(Weather::default()).unwrap();
        let hold=people.step(&lab).unwrap();
        assert!(!hold.settlement.site_safe);
        assert!(hold.work.iter().all(|w|w.role==Role::Rest && w.gathered==0));
        assert_eq!(hold.settlement.fed,2);
        for (x,y) in [(X,Y),(X-1,Y),(X+1,Y),(X,Y-1),(X,Y+1)] {
            while lab.tile(x,y).unwrap().water!=0 { assert!(lab.drain(x,y).unwrap().removed>0); }
        }
        lab.step(Weather::default()).unwrap();
        let back=people.step(&lab).unwrap();
        assert!(back.settlement.site_safe);
        assert_eq!((back.work[0].id,back.work[0].role,back.work[0].gathered),(1,Role::Forage,4));
        assert_eq!((back.work[1].id,back.work[1].role,back.work[1].gathered),(2,Role::Timber,4));

        let saved=people.checkpoint();
        let mut broken=saved.clone();
        broken.residents[1].id=1;
        assert_eq!(Workforce::restore(broken,&lab),Err(WorkforceError::InvalidRoster));
        let mut broken=saved.clone();
        broken.next_id=2;
        assert_eq!(Workforce::restore(broken,&lab),Err(WorkforceError::InvalidRoster));
        let other_lab=SurfaceRegion::from_checkpoint(SEED,&lab.checkpoint()).unwrap();
        let mut wildlife=WildlifeGrid::new(SEED,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        for _ in 0..lab.tick_count() { wildlife.step(|_,_|true).unwrap(); }
        let old=settlement_snapshot::snapshot(&terrain,&lab,&wildlife,people.settlement()).unwrap();
        assert!(old.starts_with(b"DME3"));
        let bytes=people.snapshot_bytes();
        assert_eq!(settlement_snapshot::snapshot(&terrain,&lab,&wildlife,people.settlement()).unwrap(), old);
        assert_eq!(Workforce::restore_bytes(&lab,&old),Err(WorkforceBytesError::Envelope));
        let disk=Scratch::new();
        let path=disk.0.join("camp.dwf1");
        fs::write(&path,&bytes).unwrap();
        let loaded=fs::read(&path).unwrap();
        let other=Workforce::restore_bytes(&other_lab,&loaded).unwrap();
        assert_eq!(people.checkpoint(),other.checkpoint());
        assert_eq!(other.snapshot_bytes(), bytes);
        assert_eq!(settlement_snapshot::restore(&old).unwrap().camp.unwrap().checkpoint_bytes(),saved.settlement);

        use super::world_codec::{snapshot_resident_world,restore_resident_world,ResidentWorldBytesError};
        let all=snapshot_resident_world(&terrain,&lab,&wildlife,&people).unwrap();
        assert_eq!(&all[12..12+old.len()],old.as_slice());
        assert_eq!(&all[12+old.len()..all.len()-4],bytes.as_slice());
        assert!(settlement_snapshot::restore(&all).is_err());
        assert!(restore_resident_world(&old).is_err());
        let path=disk.0.join("world.drw1");
        fs::write(&path,&all).unwrap();
        let reopened=restore_resident_world(&fs::read(&path).unwrap()).unwrap();
        let mut other_lab=reopened.region;
        let mut other=reopened.workforce;
        let mut other_wild=reopened.wildlife;
        assert_eq!(all,snapshot_resident_world(&reopened.terrain,&other_lab,&other_wild,&other).unwrap());
        for n in 0..all.len() { assert!(restore_resident_world(&all[..n]).is_err()); }
        let mut extra=all.clone(); extra.push(0);
        assert!(matches!(restore_resident_world(&extra),Err(ResidentWorldBytesError::Envelope)));
        let mut tampered=all.clone(); tampered[20]^=1;
        assert!(matches!(restore_resident_world(&tampered),Err(ResidentWorldBytesError::Integrity)));
        // An independently valid camp at the same seed, location and tick
        // has a different ledger (found after the three simulated days).
        let alternate=Settlement::found(&lab,X,Y).unwrap();
        let alternate=settlement_snapshot::snapshot(&terrain,&lab,&wildlife,&alternate).unwrap();
        assert_eq!(alternate.len(),old.len());
        let mut mismatched=all.clone();
        mismatched[12..12+old.len()].copy_from_slice(&alternate);
        let end=mismatched.len()-4;
        let sum=crate::terrain_edits::terrain_edit_snapshot::crc32(&mismatched[..end]);
        mismatched[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(matches!(restore_resident_world(&mismatched),Err(ResidentWorldBytesError::SettlementMismatch)));

        let mut born=Vec::new();
        for _ in 0..12 {
            let mut spent_ids=people.checkpoint();
            spent_ids.next_id=u64::MAX;
            let mut overflow=Workforce::restore(spent_ids.clone(),&lab).unwrap();
            lab.step(Weather::default()).unwrap();
            other_lab.step(Weather::default()).unwrap();
            let actual=people.step(&lab).unwrap();
            assert_eq!(actual,other.step(&other_lab).unwrap());
            assert_eq!(people.checkpoint(),other.checkpoint());
            assert_eq!(people.snapshot_bytes(),other.snapshot_bytes());
            wildlife.step(|_,_|true).unwrap();
            other_wild.step(|_,_|true).unwrap();
            assert_eq!(snapshot_resident_world(&terrain,&lab,&wildlife,&people).unwrap(),
                snapshot_resident_world(&reopened.terrain,&other_lab,&other_wild,&other).unwrap());
            if let Some(id)=actual.birth {
                assert_eq!(overflow.step(&lab),Err(WorkforceError::IdExhausted));
                assert_eq!(overflow.checkpoint(),spent_ids);
                born.push(id);
            }
        }
        assert_eq!(born.first(),Some(&3));

        let mut losses=Vec::new();
        for _ in 0..24 {
            for l in [&mut lab,&mut other_lab] {
                l.inject(X,Y,SurfaceInput::Water,40).unwrap();
                l.step(Weather::default()).unwrap();
            }
            let actual=people.step(&lab).unwrap();
            assert_eq!(actual,other.step(&other_lab).unwrap());
            assert_eq!(people.checkpoint(),other.checkpoint());
            assert_eq!(people.snapshot_bytes(),other.snapshot_bytes());
            wildlife.step(|_,_|true).unwrap();
            other_wild.step(|_,_|true).unwrap();
            assert_eq!(snapshot_resident_world(&terrain,&lab,&wildlife,&people).unwrap(),
                snapshot_resident_world(&reopened.terrain,&other_lab,&other_wild,&other).unwrap());
            losses.extend(actual.deaths);
            let ledger=people.settlement().ledger();
            assert!(ledger.food.balanced() && ledger.wood.balanced());
        }
        assert!(losses.contains(&3));
        assert_eq!(people.settlement().population(),0);
        assert!(people.residents().is_empty());
        assert!(people.checkpoint().next_id>3);
        println!("resident roles dry {:?}; rain {:?}; drain {:?}; born {:?}; losses {:?}",
            first.work,hold.work,back.work,born,losses);
    }
}
