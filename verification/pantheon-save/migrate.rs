
#[cfg(test)]
mod pantheon_save_migration {
    use super::*;
    use crate::world_ffi::pantheon_save_legacy;
    use demiurge_core::{
        civilization::polis::ResourceKind, civilization_snapshot::{restore_any,MAX_WORLD_V4_BYTES},
        settlement_snapshot::restore, terrain_edits::TerrainEdits,
        settlement::Settlement, surface_region::SurfaceRegion,
    };
    use std::{env,fs,path::PathBuf};

    fn save(w:*mut WorldView)->Vec<u8> {
        let mut out=vec![0;MAX_WORLD_V4_BYTES];
        let n=unsafe { dm_world_snapshot(w,out.as_mut_ptr(),out.len() as i32) };
        assert!(n>0);
        out.truncate(n as usize);
        out
    }

    #[test]
    fn pantheon_save_official_aion_archive_migrates_and_resumes() {
        let d=PathBuf::from(env::var_os("PROBE_DIR").unwrap());
        let source = fs::read(d.join("source.dme")).unwrap();
        let old = restore(&source).unwrap();
        let camp = old.camp.unwrap();
        let lab = old.lab.experiment.unwrap();
        let old_ledger=camp.ledger();
        unsafe {
            let a=dm_world_create();
            assert_eq!(dm_world_restore(a,source.as_ptr(),source.len() as i32),1);
            assert_eq!(save(a),source);
            assert_eq!(dm_world_upgrade_pantheon(a),1);
            let dme4=save(a);
            assert!(dme4.starts_with(b"DME4"));
            assert_eq!(dm_world_upgrade_pantheon(a),1);
            assert_eq!(save(a),dme4);
            let decoded=restore_any(&dme4).unwrap();
            assert_eq!(decoded.terrain,old.lab.terrain);
            assert_eq!(decoded.experiment.unwrap(),lab);
            let civ=decoded.civilization.unwrap();
            let s=civ.polis.iter().next().unwrap();
            assert_eq!(civ.polis.iter().count(),1);
            assert_eq!(civ.tick,camp.tick_count());
            assert_eq!(s.site,camp.site());
            assert_eq!(s.population_count,u16::from(camp.population()));
            assert_eq!(s.legacy_houses,camp.houses());
            assert_eq!(s.inventory.get(ResourceKind::Food),u32::from(old_ledger.food.stored));
            assert_eq!(s.inventory.get(ResourceKind::Wood),u32::from(old_ledger.wood.stored));
            for (name,expected,actual) in [("food",old_ledger.food.remaining,civ.ledger.iter().map(|(_,t)|t.food_remaining()).sum::<u16>()),("wood",old_ledger.wood.remaining,civ.ledger.iter().map(|(_,t)|t.wood_remaining()).sum::<u16>())] {
                assert_eq!(expected,actual,"{name} remaining must survive migration without refund");
            }
            let b=dm_world_create();
            let mut corrupt=dme4.clone();
            *corrupt.last_mut().unwrap()^=1;
            assert_eq!(dm_world_restore(b,corrupt.as_ptr(),corrupt.len() as i32),0);
            assert_eq!(dm_world_restore(b,dme4.as_ptr(),dme4.len() as i32),1);
            assert_eq!(save(b),dme4);
            for w in [a,b] { pantheon_save_legacy::action(w,terrain_toolbar::TOOL_STEP,(256,256),3); }
            let after=save(a);
            assert_eq!(save(b),after);
            assert_eq!(restore_any(&after).unwrap().civilization.unwrap().tick,camp.tick_count()+1);
            dm_world_destroy(b); dm_world_destroy(a);
        }
    }

    #[test]
    fn pantheon_save_hill_stock_does_not_refund_legacy_food() {
        let mut terrain=TerrainEdits::new(4507);
        terrain.paint((252..=260).flat_map(|y|(252..=260).map(move|x|(x,y))),Biome::Hills).unwrap();
        let lab=SurfaceRegion::new(&terrain,256,256).unwrap();
        let camp=Settlement::found(&lab,256,256).unwrap();
        assert_eq!(camp.ledger().food.remaining,0);
        let civ=demiurge_core::civilization::CivilizationState::migrate_legacy_camp(4507,&lab,&camp);
        assert_eq!(civ.ledger.iter().map(|(_,t)|t.food_remaining()).sum::<u16>(),0);
        assert_eq!(demiurge_core::civilization::polis::TileStock::from_biome_and_tile(
            Biome::Hills, lab.baseline_tile(256,256).unwrap()).food_remaining(),4,
            "an ordinary Pantheon Hills tile still has its new baseline food");
    }
}
