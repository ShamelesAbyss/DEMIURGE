//! Headless, experimental sidecar. Existing DME2 data is still the sole
//! habitat source. This file is reachable only from a test-only module.
use super::{Trial, TrialValues, SNAPSHOT_BYTES};
use crate::{
    lab_snapshot::{self, MAX_LAB_SNAPSHOT_BYTES},
    surface_region::SurfaceRegion,
    terrain_edits::{terrain_edit_snapshot::crc32, TerrainEdits},
};

const MAGIC: &[u8; 4] = b"DNG1";
const VERSION: u16 = 1;
const HEADER: usize = 52;
const SIZE: usize = HEADER + SNAPSHOT_BYTES + 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Error {
    Envelope,
    Version,
    Integrity,
    Habitat,
    Binding,
    Controller,
}

struct Loaded {
    terrain: TerrainEdits,
    region: SurfaceRegion,
    trial: Trial,
}

fn save(terrain: &TerrainEdits, region: &SurfaceRegion, trial: &Trial) -> Result<(Vec<u8>,[u8;SIZE]),Error> {
    if trial.origin != region.origin() || trial.grazer().is_err() { return Err(Error::Controller); }
    let dme = lab_snapshot::snapshot(terrain,region,&trial.grid).map_err(|_| Error::Habitat)?;
    let mut side = [0;SIZE];
    side[..4].copy_from_slice(MAGIC);
    side[4..6].copy_from_slice(&VERSION.to_le_bytes());
    // [6..8] flags reserved, zero in v1. A version bump is required to change behavior.
    side[8..12].copy_from_slice(&(dme.len() as u32).to_le_bytes());
    let habitat_crc = get32(&dme,dme.len()-4);
    side[12..16].copy_from_slice(&habitat_crc.to_le_bytes());
    side[16..24].copy_from_slice(&fingerprint(&dme[..dme.len()-4]).to_le_bytes());
    side[24..32].copy_from_slice(&terrain.seed().to_le_bytes());
    side[32..40].copy_from_slice(&trial.grid.tick_count().to_le_bytes());
    let (x,y)=region.origin();
    side[40..42].copy_from_slice(&x.to_le_bytes());
    side[42..44].copy_from_slice(&y.to_le_bytes());
    side[44..52].copy_from_slice(&trial.controller.agent_id().to_le_bytes());
    side[HEADER..HEADER+SNAPSHOT_BYTES].copy_from_slice(&trial.controller.snapshot());
    let checksum=crc32(&side[..SIZE-4]);
    side[SIZE-4..].copy_from_slice(&checksum.to_le_bytes());
    Ok((dme,side))
}

fn load(dme: &[u8], side: &[u8]) -> Result<Loaded,Error> {
    if side.len()!=SIZE || &side[..4]!=MAGIC {return Err(Error::Envelope);}
    if get16(side,4)!=VERSION || get16(side,6)!=0 {return Err(Error::Version);}
    if get32(side,SIZE-4)!=crc32(&side[..SIZE-4]) {return Err(Error::Integrity);}
    if !dme.starts_with(b"DME2") || !(8..=MAX_LAB_SNAPSHOT_BYTES).contains(&dme.len()) {
        return Err(Error::Habitat);
    }
    if usize::try_from(get32(side,8)).ok()!=Some(dme.len())
        || get32(side,12)!=get32(dme,dme.len()-4)
        || get64(side,16)!=fingerprint(&dme[..dme.len()-4])
    {
        return Err(Error::Binding);
    }
    // Independently enforce all normal DME2 bounds and original CRC/rules.
    let restored=lab_snapshot::restore(dme).map_err(|_| Error::Habitat)?;
    let (region,grid)=restored.experiment.ok_or(Error::Habitat)?;
    let origin=(get16(side,40),get16(side,42));
    if restored.terrain.seed()!=get64(side,24) || grid.tick_count()!=get64(side,32) || region.origin()!=origin {
        return Err(Error::Binding);
    }
    let controller=side[HEADER..HEADER+SNAPSHOT_BYTES].try_into().expect("fixed envelope");
    let trial=Trial::restore(TrialValues { habitat:grid.checkpoint(),controller,origin },&region)
        .map_err(|_| Error::Controller)?;
    if trial.controller.agent_id()!=get64(side,44) {return Err(Error::Controller);}
    Ok(Loaded {terrain:restored.terrain,region,trial})
}

// A cheap stable FNV-1a pairing fingerprint guarding accidental mismatches,
// alongside the normal DME2 CRC and decoded source metadata. Neither this
// nor the sidecar CRC authenticates untrusted files or hides their contents.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h,&v| (h ^ u64::from(v)).wrapping_mul(0x100_0000_01b3))
}
fn get16(p:&[u8],i:usize)->u16 {u16::from_le_bytes(p[i..i+2].try_into().expect("checked envelope"))}
fn get32(p:&[u8],i:usize)->u32 {u32::from_le_bytes(p[i..i+4].try_into().expect("checked envelope"))}
fn get64(p:&[u8],i:usize)->u64 {u64::from_le_bytes(p[i..i+8].try_into().expect("checked envelope"))}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biome_field::Biome,
        surface_dynamics::Weather,
        surface_region::{REGION_SIDE,SurfaceInput},
        wildlife_grid::{Species,WildlifeGrid},
    };
    use super::super::{safe, Intent, OutputAllele};
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU32, Ordering}};

    struct TempPair(PathBuf);
    impl TempPair {
        fn new() -> Self {
            static NONCE: AtomicU32 = AtomicU32::new(0);
            let root=std::env::temp_dir();
            loop {
                let nonce=NONCE.fetch_add(1,Ordering::Relaxed);
                let path=root.join(format!("demiurge-neural-fixture-{}-{nonce}",std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("failed to create disposable pair directory: {e}"),
                }
            }
        }
    }
    impl Drop for TempPair {
        fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); }
    }

    fn start() -> (TerrainEdits,SurfaceRegion,Trial) {
        let mut terrain=TerrainEdits::new(9182);
        terrain.paint((258..265).flat_map(|y|(258..265).map(move|x|(x,y))),Biome::Grass).unwrap();
        let region=SurfaceRegion::new(&terrain,261,261).unwrap();
        let origin=region.origin();
        assert_eq!(origin,(256,256));
        let mut food=vec![0;usize::from(REGION_SIDE).pow(2)];
        food[5*usize::from(REGION_SIDE)+6]=52;
        let mut grid=WildlifeGrid::new(terrain.seed(),REGION_SIDE,REGION_SIDE,food).unwrap();
        let owner=grid.spawn(Species::Grazer,5,5,28,|x,y|safe(&region,origin,x,y)).unwrap();
        let trial=Trial::new(grid,&region,owner,true).unwrap();
        (terrain,region,trial)
    }

    #[test]
    fn real_lab_dme_and_sidecar_unload_reload_and_continue_exactly() {
        let (terrain,mut region,mut trial)=start();
        for _ in 0..4 {
            region.step(Weather::default()).unwrap();
            let receipt=trial.step(&region).unwrap();
            assert_eq!(receipt.forage_eaten,4);
            assert_eq!(receipt.intake_energy,12);
            assert_eq!(receipt.reward,Some(32));
        }

        let (dme,side)=save(&terrain,&region,&trial).unwrap();
        assert_eq!(side.len(),116);
        assert_eq!(dme,lab_snapshot::snapshot(&terrain,&region,&trial.grid).unwrap());
        let ordinary=lab_snapshot::restore(&dme).unwrap().experiment.unwrap();
        assert_eq!(ordinary.1.checkpoint(),trial.grid.checkpoint());
        let before=trial.checkpoint();
        assert!(before.controller[22..].iter().any(|&b| b!=0));
        let mut reference=trial.clone();
        let disk=TempPair::new();
        let dme_path=disk.0.join("world.dme");
        let side_path=disk.0.join("world.dng1");
        fs::write(&dme_path,&dme).unwrap();
        fs::write(&side_path,side).unwrap();
        // Drop the source controller and habitat; independently read both
        // files from disk. The retained oracle is not used by the decoder.
        drop(trial);
        let disk_dme=fs::read(&dme_path).unwrap();
        let disk_side=fs::read(&side_path).unwrap();
        let Loaded {terrain:restored_terrain, region:mut restored_region, trial:mut resumed}
            =load(&disk_dme,&disk_side).unwrap();
        assert_eq!(resumed.checkpoint(),before);
        assert_eq!(save(&restored_terrain,&restored_region,&resumed).unwrap(),(dme,side));
        for i in 0..12 {
            // Encounter an actual water edit after reopen. Region and wildlife
            // each step exactly once, retaining the semantics of the DME2 pair.
            if i==2 {
                region.inject(262,261,SurfaceInput::Water,40).unwrap();
                restored_region.inject(262,261,SurfaceInput::Water,40).unwrap();
            }
            region.step(Weather::default()).unwrap();
            restored_region.step(Weather::default()).unwrap();
            let left=reference.step(&region).unwrap();
            let right=resumed.step(&restored_region).unwrap();
            assert_eq!(left,right);
            assert_eq!(save(&terrain,&region,&reference).unwrap(),save(&restored_terrain,&restored_region,&resumed).unwrap());
        }
        println!("paired legacy DME2 and {}-byte DNG1 sidecar; resumed 12 ticks exactly, including water edit",side.len());
    }

    #[test]
    fn rejects_wrong_habitat_and_malformed_or_stale_companion() {
        let (terrain,mut region,mut trial)=start();
        let (dme,side)=save(&terrain,&region,&trial).unwrap();
        assert_eq!(load(&dme,&side[..SIZE-1]).err(),Some(Error::Envelope));
        let mut b=side;b[4]=2;
        assert_eq!(load(&dme,&b).err(),Some(Error::Version));
        let mut b=side;b[6]=1;
        assert_eq!(load(&dme,&b).err(),Some(Error::Version));
        let mut b=side;b[HEADER+25]^=1;
        assert_eq!(load(&dme,&b).err(),Some(Error::Integrity));
        let mut b=side;b[44..52].copy_from_slice(&2u64.to_le_bytes());
        let c=crc32(&b[..SIZE-4]);b[SIZE-4..].copy_from_slice(&c.to_le_bytes());
        assert_eq!(load(&dme,&b).err(),Some(Error::Controller));
        let mut b=side;b[HEADER+21]=1;
        let c=crc32(&b[..SIZE-4]);b[SIZE-4..].copy_from_slice(&c.to_le_bytes());
        assert_eq!(load(&dme,&b).err(),Some(Error::Controller));
        assert_eq!(load(&terrain.snapshot(),&side).err(),Some(Error::Habitat));

        // Valid DME2, same owner/seed/tick, distinct water data.
        region.inject(262,261,SurfaceInput::Water,40).unwrap();
        let (changed,changed_side)=save(&terrain,&region,&trial).unwrap();
        assert_ne!(dme,changed);
        assert_eq!(load(&changed,&side).err(),Some(Error::Binding));
        assert!(load(&changed,&changed_side).is_ok());

        region.step(Weather::default()).unwrap();
        trial.step(&region).unwrap();
        let (later,later_side)=save(&terrain,&region,&trial).unwrap();
        assert_eq!(load(&later,&changed_side).err(),Some(Error::Binding));
        assert!(load(&later,&later_side).is_ok());
    }

    #[test]
    fn actual_seeded_habitat_learning_changes_the_authorized_grazer_move() {
        use crate::wildlife_grid::anthropos::{Intent, TrialValues};
        const TICKS: u64 = 16;
        const OWNER: u64 = 1;

        fn trained(food: bool, learning: bool) -> Trial {
            let (_, mut region, mut initial) = start();
            if !food { assert!(initial.grid.set_forage(6, 5, 0)); }
            let mut trial = Trial::new(initial.grid, &region, crate::wildlife_grid::AnimalId(OWNER), learning).unwrap();
            let mut gathered = 0;
            for _ in 0..TICKS {
                region.step(Weather::default()).unwrap();
                let receipt = trial.step(&region).unwrap();
                let ledger = receipt.ledger;
                assert_eq!(ledger.forage_before, ledger.forage_after + ledger.forage_eaten);
                assert_eq!(receipt.intake_energy, 3 * receipt.forage_eaten);
                let net = receipt.energy_after.unwrap() as i16 - receipt.energy_before as i16;
                assert_eq!(receipt.reward, Some((net * 4).clamp(-32, 32)));
                gathered += receipt.forage_eaten;
            }
            assert_eq!(trial.controller.decisions(), TICKS);
            assert_eq!(trial.controller.agent_id(), OWNER);
            assert_eq!(gathered > 0, food);
            assert_eq!(trial.controller.learned_delta() == [[0; 5]; 3], !learning);
            println!("trained food={food} learning={learning}, ate={gathered}, energy={}, delta={:?}",
                trial.grazer().unwrap().energy, trial.controller.learned_delta());
            trial
        }

        let rich = trained(true, true);
        let poor = trained(false, true);
        let rich_frozen = trained(true, false);
        let poor_frozen = trained(false, false);
        let (terrain, mut region, seed_fixture) = start();
        let origin = region.origin();
        let mut shared = WildlifeGrid::new(terrain.seed(), REGION_SIDE, REGION_SIDE,
            seed_fixture.grid.forage().to_vec()).unwrap();
        for _ in 0..TICKS {
            region.step(Weather::default()).unwrap();
            shared.step(|x,y| safe(&region, origin, x, y)).unwrap();
        }
        let owner = shared.spawn(Species::Grazer, 5, 5, 28, |x,y| safe(&region, origin, x, y)).unwrap();
        assert_eq!(owner.0, OWNER);
        let common_dme = lab_snapshot::snapshot(&terrain, &region, &shared).unwrap();
        let mut paired = Vec::new();
        let mut cap = None;
        for trained in [&rich, &poor, &rich_frozen, &poor_frozen] {
            let restored = lab_snapshot::restore(&common_dme).unwrap();
            let (r, g) = restored.experiment.unwrap();
            let mut controller = trained.controller.snapshot();
            // Keep exactly the real learned weights and decision count. Reset
            // only DNC1 recurrent memory to the same real fresh history for
            // every arm; bind to the same Grazer ID and exact DME2 habitat.
            controller[22..30].copy_from_slice(&crate::wildlife_grid::neural_fixture::Controller::new(OWNER, false).unwrap().snapshot()[22..30]);
            assert_eq!(controller[30..], trained.controller.snapshot()[30..]);
            let mut non_weights = controller[..30].to_vec();
            non_weights[20] = 0; // The explicit learning-off ablation flag.
            assert_eq!(non_weights, *cap.get_or_insert_with(|| non_weights.clone()));
            let trial = Trial::restore(TrialValues { habitat: g.checkpoint(), controller, origin }, &r).unwrap();
            let (dme, side) = save(&restored.terrain, &r, &trial).unwrap();
            assert_eq!(dme, common_dme);
            paired.push((dme, side));
        }
        let disk = TempPair::new();
        let mut outcomes = Vec::new();
        for (arm, (dme, side)) in paired.into_iter().enumerate() {
            let dme_path = disk.0.join(format!("arm{arm}.dme"));
            let side_path = disk.0.join(format!("arm{arm}.dng1"));
            fs::write(&dme_path, &dme).unwrap();
            fs::write(&side_path, side).unwrap();
            let mut oracle = load(&dme, &side).unwrap();
            let loaded_dme = fs::read(&dme_path).unwrap();
            let loaded_side = fs::read(&side_path).unwrap();
            let mut resumed = load(&loaded_dme, &loaded_side).unwrap();
            assert_eq!(save(&resumed.terrain, &resumed.region, &resumed.trial).unwrap(), (dme, side));
            for step in 0..8 {
                oracle.region.step(Weather::default()).unwrap();
                resumed.region.step(Weather::default()).unwrap();
                let a = oracle.trial.step(&oracle.region).unwrap();
                let b = resumed.trial.step(&resumed.region).unwrap();
                assert_eq!(a, b);
                assert_eq!(save(&oracle.terrain, &oracle.region, &oracle.trial).unwrap(),
                    save(&resumed.terrain, &resumed.region, &resumed.trial).unwrap());
                if step == 0 {
                    let grazer = oracle.trial.grazer().unwrap();
                    let p = a.plan.unwrap();
                    assert_eq!(grazer.id.0, OWNER);
                    assert_eq!((grazer.x, grazer.y), p.accepted);
                    assert_eq!(Some(grazer.energy), a.energy_after);
                    assert_eq!(a.ledger.moved, u16::from(p.accepted != p.original));
                    assert_eq!(a.ledger.forage_before - a.ledger.forage_after, u64::from(a.forage_eaten));
                    println!("arm {arm} actual {:?}, ate {}, E {}->{:?}", a.plan, a.forage_eaten,
                        a.energy_before, a.energy_after);
                    outcomes.push(a);
                }
            }
        }
        let plans: Vec<_> = outcomes.iter().map(|x| x.plan.unwrap()).collect();
        for p in &plans {
            assert_eq!(p.sensors, plans[0].sensors);
            assert_eq!(p.available, [true,false,true]);
            assert_eq!(p.original, (5,5));
            assert_eq!(p.default_destination, (6,5));
        }
        assert_eq!((plans[0].decision.intent, plans[0].accepted), (Intent::Forage, (6,5)));
        assert_eq!((plans[1].decision.intent, plans[1].accepted), (Intent::Rest, (5,5)));
        assert_eq!((outcomes[0].forage_eaten, outcomes[0].energy_after), (4, Some(39)));
        assert_eq!((outcomes[1].forage_eaten, outcomes[1].energy_after), (0, Some(27)));
        assert_eq!((plans[2].decision.intent, plans[2].accepted), (Intent::Forage, (6,5)));
        assert_eq!(outcomes[2], outcomes[3]);
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct BirthReceipt {
        tick: u64,
        parent: crate::wildlife_grid::AnimalId,
        child: crate::wildlife_grid::AnimalId,
        parent_cell: (u16,u16),
        child_cell: (u16,u16),
        transferred: u16,
    }

    /// Test-only transaction after the regular movement, feeding and mortality
    /// phases. Children cannot act in their birth tick. Legacy runtime doesn't
    /// call this and the experimental receipt is not a new save field.
    fn birth_trial_tick(
        region: &SurfaceRegion,
        trial: &mut Trial,
        lineage: &mut Option<BirthReceipt>,
        allele: OutputAllele,
    ) -> super::super::TrialResult {
        use crate::wildlife_grid::VACANT;
        const RESERVE: u16 = 44;
        const TRANSFER: u16 = 24;
        let outcome = trial.step_with_allele(region,allele).unwrap();
        if lineage.is_some() || outcome.forage_eaten == 0 { return outcome; }
        let Ok(parent) = trial.grazer() else { return outcome; };
        if parent.energy < RESERVE + TRANSFER { return outcome; }
        let target = trial.grid.neighbors(parent.x,parent.y).into_iter().flatten()
            .filter(|&i| {
                let (x,y) = trial.grid.coords(i);
                trial.grid.occupancy[i] == VACANT && safe(region, trial.origin, x, y)
            }).min(); // stable row-major selection
        let Some(target) = target else { return outcome; };
        let (x,y) = trial.grid.coords(target);
        let Ok(child) = trial.grid.spawn(Species::Grazer,x,y,TRANSFER,
            |x,y| safe(region, trial.origin, x, y))
        else { return outcome; };
        let donor = trial.grid.animals.iter_mut().find(|a| a.id == parent.id)
            .expect("existing parent remains after successful checked spawn");
        donor.energy -= TRANSFER;
        *lineage = Some(BirthReceipt {
            tick: outcome.ledger.tick, parent: parent.id, child,
            parent_cell:(parent.x,parent.y), child_cell:(x,y), transferred:TRANSFER,
        });
        outcome
    }

    #[test]
    fn seeded_parent_pays_for_a_real_child_before_its_first_later_decision() {
        use crate::wildlife_grid::AnimalId;
        let (terrain, mut region, mut trial) = start();
        let mut lineage = None;
        for _ in 0..3 {
            region.step(Weather::default()).unwrap();
            let receipt = birth_trial_tick(&region, &mut trial, &mut lineage, OutputAllele::NEUTRAL);
            assert_eq!(receipt.forage_eaten,4);
            assert_eq!(lineage,None);
            assert_eq!(trial.grid.animals().len(),1);
        }
        let (dme,side)=save(&terrain,&region,&trial).unwrap();
        let disk=TempPair::new();
        let dme_path=disk.0.join("birth-before.dme");
        let side_path=disk.0.join("birth-before.dng1");
        fs::write(&dme_path,&dme).unwrap();
        fs::write(&side_path,side).unwrap();
        let mut reopened=load(&fs::read(dme_path).unwrap(),&fs::read(side_path).unwrap()).unwrap();
        let mut reopened_lineage=None;
        for hab in [&mut region,&mut reopened.region] {
            hab.step(Weather::default()).unwrap();
            // Make the highest-ranked child cell unavailable through a real
            // water brush; another cardinal neighbor is still safe and empty.
            assert_eq!(hab.inject(262,260,SurfaceInput::Water,40).unwrap().accepted,40);
        }

        let tick4=birth_trial_tick(&region,&mut trial,&mut lineage,OutputAllele::NEUTRAL);
        let copy=birth_trial_tick(&reopened.region,&mut reopened.trial,&mut reopened_lineage,OutputAllele::NEUTRAL);
        assert_eq!(tick4,copy);
        assert_eq!(lineage,reopened_lineage);
        let birth=lineage.expect("well-fed grazer spawned a real child");
        assert_eq!(birth,BirthReceipt {
            tick:4, parent:AnimalId(1), child:AnimalId(2),
            parent_cell:(6,5), child_cell:(5,5), transferred:24
        });
        assert_eq!(tick4.ledger.animals_after,1);
        assert_eq!(tick4.energy_after,Some(72)); // only natural grazing, before transfer
        assert_eq!(trial.grid.animals().len(),2);
        assert_eq!(trial.grazer().unwrap().energy,48);
        let child=trial.grid.animals().iter().find(|a| a.id==birth.child).unwrap();
        assert_eq!((child.x,child.y,child.energy),(5,5,24));
        assert!(safe(&region,trial.origin,child.x,child.y));
        assert_eq!(trial.grid.animals().iter().map(|a|u64::from(a.energy)).sum::<u64>(),
            tick4.ledger.energy_after);
        assert_eq!(trial.grid.checkpoint().next_id,3);
        assert_eq!(save(&terrain,&region,&trial).unwrap(),
            save(&reopened.terrain,&reopened.region,&reopened.trial).unwrap());

        // A separate, fresh zero-weight controller makes its first decision
        // as this child on tick five. No inheritance and no birth-tick action.
        let mut child_trial=Trial::new(trial.grid,&region,birth.child,true).unwrap();
        assert_eq!(child_trial.controller.decisions(),0);
        assert_eq!(child_trial.controller.learned_delta(),[[0;5];3]);
        assert_eq!(child_trial.grid.tick_count(),birth.tick);
        let (dme,side)=save(&terrain,&region,&child_trial).unwrap();
        let mut child_copy=load(&dme,&side).unwrap();
        assert_eq!(save(&child_copy.terrain,&child_copy.region,&child_copy.trial).unwrap(),(dme,side));
        for steps in 1..=4 {
            region.step(Weather::default()).unwrap();
            child_copy.region.step(Weather::default()).unwrap();
            let exact=child_trial.step(&region).unwrap();
            assert_eq!(exact,child_copy.trial.step(&child_copy.region).unwrap());
            if steps==1 {
                let plan=exact.plan.expect("child can make a real accepted decision");
                let animal=child_trial.grazer().unwrap();
                assert_eq!((animal.id,animal.x,animal.y),(birth.child,plan.accepted.0,plan.accepted.1));
                assert_eq!(exact.ledger.tick,birth.tick+1);
                assert_eq!(child_trial.controller.decisions(),1);
                println!("birth {:?}; parent energy 72 -> 48, child energy 24; first child intent {:?} at tick {}",
                    birth,plan.decision.intent,exact.ledger.tick);
            }
            assert_eq!(save(&terrain,&region,&child_trial).unwrap(),
                save(&child_copy.terrain,&child_copy.region,&child_copy.trial).unwrap());
        }
    }

    #[test]
    fn inherited_fixed_preference_is_separate_from_learned_state_on_a_real_child() {
        let (terrain, mut region, mut parent)=start();
        // A small real forage patch is accessible to the future child but
        // less attractive than the existing founder's food patch.
        assert!(parent.grid.set_forage(5,6,4));
        let parent_allele=OutputAllele::rest(92).unwrap();
        assert!(OutputAllele::rest(97).is_none());
        let mut lineage=None;
        for tick in 1..=4 {
            region.step(Weather::default()).unwrap();
            if tick==4 {
                assert_eq!(region.inject(262,260,SurfaceInput::Water,40).unwrap().accepted,40);
            }
            let receipt=birth_trial_tick(&region,&mut parent,&mut lineage,parent_allele);
            assert_eq!(receipt.forage_eaten,4);
            assert_eq!(receipt.plan.unwrap().decision.intent,Intent::Forage);
        }
        let birth=lineage.expect("one actual birth");
        assert_eq!(birth.child.0,2);
        assert_eq!(birth.child_cell,(5,5));
        assert_ne!(parent.controller.learned_delta(),[[0;5];3]);
        // Both matched probes now start from the exact same completed world,
        // including the same newborn ID, physical state and parent.
        let neutral=Trial::new(parent.grid,&region,birth.child,false).unwrap();
        let (dme,side)=save(&terrain,&region,&neutral).unwrap();
        let mut reset=load(&dme,&side).unwrap();
        let mut inherited=load(&dme,&side).unwrap();
        assert_eq!(reset.trial.checkpoint(),inherited.trial.checkpoint());
        for instance in [&mut reset,&mut inherited] {
            assert_eq!(instance.trial.controller.decisions(),0);
            assert_eq!(instance.trial.controller.learned_delta(),[[0;5];3]);
            instance.region.step(Weather::default()).unwrap();
            // Apply the same actual terrain input in both matched child arms.
            assert_eq!(instance.region.inject(260,261,SurfaceInput::Water,40).unwrap().accepted,40);
        }
        // Keep the inherited descriptor separate from the DNC1 bytes. The
        // chosen Rest preference is code-given, not evolved or learned.
        let inherited_receipt=inherited.trial.step_with_allele(&inherited.region,parent_allele).unwrap();
        let neutral_receipt=reset.trial.step(&reset.region).unwrap();
        let a=inherited_receipt.plan.unwrap();
        let b=neutral_receipt.plan.unwrap();
        assert_eq!(a.sensors,b.sensors);
        assert_eq!(a.available,b.available);
        assert_eq!(a.available,[true,false,true]);
        assert_eq!(a.default_destination,b.default_destination);
        assert_eq!(a.decision.scores[2]-b.decision.scores[2],92);
        assert_eq!(a.decision.scores[..2],b.decision.scores[..2]);
        assert_eq!((a.decision.intent,a.accepted,inherited_receipt.forage_eaten,inherited_receipt.energy_after),
            (Intent::Rest,(5,5),0,Some(23)));
        assert_eq!((b.decision.intent,b.accepted,neutral_receipt.forage_eaten,neutral_receipt.energy_after),
            (Intent::Forage,(5,6),4,Some(35)));
        // Controller bytes do not gain the allele even after selection.
        assert_eq!(inherited.trial.controller.snapshot(),reset.trial.controller.snapshot());
        for (probe, receipt, plan) in [
            (&inherited,inherited_receipt,a), (&reset,neutral_receipt,b),
        ] {
            let child=probe.trial.grazer().unwrap();
            assert_eq!((child.id,child.x,child.y),(birth.child,plan.accepted.0,plan.accepted.1));
            assert_eq!(receipt.ledger.tick,birth.tick+1);
            assert_eq!(probe.trial.controller.decisions(),1);
            assert_eq!(probe.trial.controller.learned_delta(),[[0;5];3]);
            assert_eq!(Some(child.energy),receipt.energy_after);
            println!("child {:?} fixed preference probe {:?}: ate {}, energy {} -> {:?}",
                birth.child,plan,receipt.forage_eaten,receipt.energy_before,receipt.energy_after);
        }
    }
}
