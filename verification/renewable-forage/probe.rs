// Appended by run.sh to an isolated archive under #[cfg(test)] only.
#[cfg(test)]
mod forage_witness {
    use super::*;
    use demiurge_core::{settlement::Settlement, settlement_snapshot::{self,MAX_WORLD_SNAPSHOT_BYTES},
        surface_region::{SurfaceRegion,REGION_SIDE,REGION_TILES},
        terrain_edits::TerrainEdits, wildlife_grid::WildlifeGrid};

    const SEED:u64=1;
    const X:u16=80;
    const Y:u16=79; // Seeded low point with no lower cardinal outlet.
    const W:i32=588;
    const H:i32=1174;
    const CAP:u16=15;
    const CREDIT:u16=4;

    fn fixture(depth:u16, stock:u16) -> Vec<u8> {
        let mut terrain=TerrainEdits::new(SEED);
        for y in 64..96 { terrain.paint((64..96).map(|x| (x,y)),Biome::Sand).unwrap(); }
        terrain.paint([(X,Y)],Biome::Grass).unwrap();
        let mut lab=SurfaceRegion::new(&terrain,X,Y).unwrap();
        let center=lab.tile(X,Y).unwrap();
        assert!([(X-1,Y),(X+1,Y),(X,Y-1),(X,Y+1)].into_iter()
            .all(|(x,y)| lab.tile(x,y).unwrap().elevation>=center.elevation));
        if depth!=0 {
            assert_eq!(lab.inject(X,Y,SurfaceInput::Water,depth).unwrap().accepted,depth);
        }
        let grid=WildlifeGrid::new(SEED,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        let mut grid=grid;
        let (ox,oy)=lab.origin();
        assert!(grid.set_forage(X-ox,Y-oy,stock));
        let camp=Settlement::found(&lab,X,Y+1).unwrap();
        settlement_snapshot::snapshot(&terrain,&lab,&grid,&camp).unwrap()
    }

    // An explicit verification-only credit. The shipping Step never calls this.
    // Freeze an eligibility snapshot after real native stepping; nothing in
    // this function changes water, fire, fuel, terrain, camp or actor state.
    fn stage_credit(bytes:&[u8]) -> (Vec<u8>,u16) {
        let before=settlement_snapshot::restore(bytes).unwrap();
        let (lab,mut grid)=before.lab.experiment.unwrap();
        let camp=before.camp.unwrap();
        let (ox,oy)=lab.origin();
        let (lx,ly)=(X-ox,Y-oy);
        let i=usize::from(ly)*usize::from(REGION_SIDE)+usize::from(lx);
        let tile=lab.tile(X,Y).unwrap();
        let current=grid.forage()[i];
        let eligible=lab.baseline_biome(X,Y)==Some(Biome::Grass)
            && (1..=3).contains(&tile.water) && tile.lava==0 && !tile.burning;
        let add=if eligible { CREDIT.min(CAP.saturating_sub(current)) } else { 0 };
        if add==0 { return (bytes.to_vec(),0); }
        let original=grid.checkpoint();
        assert!(grid.set_forage(lx,ly,current+add));
        let output=settlement_snapshot::snapshot(&before.lab.terrain,&lab,&grid,&camp).unwrap();
        let after=settlement_snapshot::restore(&output).unwrap();
        let (same_lab,after_grid)=after.lab.experiment.unwrap();
        let mut expected=original;
        expected.forage[i]+=add;
        assert_eq!(same_lab.checkpoint(),lab.checkpoint());
        assert_eq!(after.lab.terrain.snapshot(),before.lab.terrain.snapshot());
        assert_eq!(after.camp.unwrap().checkpoint_bytes(),camp.checkpoint_bytes());
        assert_eq!(after_grid.checkpoint(),expected);
        (output,add)
    }

    fn save(world:*mut WorldView) -> Vec<u8> {
        let mut bytes=vec![0;MAX_WORLD_SNAPSHOT_BYTES];
        let n=unsafe { dm_world_snapshot(world,bytes.as_mut_ptr(),bytes.len() as i32) };
        assert!(n>0);
        bytes.truncate(n as usize);
        assert!(bytes.starts_with(b"DME3"));
        bytes
    }
    fn open(bytes:&[u8]) -> *mut WorldView {
        let world=dm_world_create();
        assert_eq!(unsafe { dm_world_restore(world,bytes.as_ptr(),bytes.len() as i32) },1);
        assert_eq!(save(world),bytes);
        world
    }
    fn choose(world:*mut WorldView,tool:u8) {
        let (x,y)=(0..H).rev().step_by(4).find_map(|y| (0..W).step_by(4).find_map(|x| {
            let p=(x as f32,y as f32);
            (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(tool))).then_some(p)
        })).unwrap();
        assert_eq!(unsafe { dm_world_tap(world,W,H,x,y) },2);
    }
    fn touch(world:*mut WorldView) -> i32 {
        let v=unsafe { &*world }.viewport(W,H).unwrap();
        let px=(f32::from(X-v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x);
        let py=(f32::from(Y-v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y);
        assert_eq!(pick_world_tile(&v,W,H,px,py),Some((X,Y)));
        unsafe { dm_world_tap(world,W,H,px,py) }
    }
    fn step(world:*mut WorldView) {
        choose(world,terrain_toolbar::TOOL_STEP);
        assert_eq!(touch(world),3);
    }
    fn close(world:*mut WorldView) { unsafe { dm_world_destroy(world) } }

    #[test]
    fn prepared_shallow_dme3_credit_is_consumed_by_the_same_grazer_after_native_reopen() {
        // Prepared depths are not Rain button amounts. No water is added
        // after fixture creation: real native Steps must retain depth.
        for (depth,stock,expected) in [(0,0,0),(32,0,0),(3,14,1),(3,50,0)] {
            let w=open(&fixture(depth,stock));
            step(w);
            let before=save(w);
            let read=settlement_snapshot::restore(&before).unwrap();
            assert_eq!(read.lab.experiment.unwrap().0.tile(X,Y).unwrap().water,depth);
            let (staged,add)=stage_credit(&before);
            assert_eq!(add,expected);
            assert_eq!(staged==before,expected==0);
            close(w);
        }
        let baseline=open(&fixture(3,0));
        step(baseline);
        choose(baseline,terrain_toolbar::TOOL_GRAZER);
        assert_eq!(touch(baseline),3);
        let initial=save(baseline);
        close(baseline);

        let quiet=open(&initial);
        step(quiet);
        let (_,quiet_grid)=settlement_snapshot::restore(&save(quiet)).unwrap().lab.experiment.unwrap();
        assert_eq!(quiet_grid.animals()[0].energy,31);
        assert_eq!(quiet_grid.forage().iter().copied().map(u64::from).sum::<u64>(),0);
        close(quiet);

        let mut state=initial;
        for turn in 0..3 {
            let read=settlement_snapshot::restore(&state).unwrap();
            let (lab,grid)=read.lab.experiment.unwrap();
            let actor=grid.animals()[0];
            assert_eq!(lab.tile(X,Y).unwrap().water,3);
            assert_eq!(actor.energy,32+11*turn);
            let (staged,added)=stage_credit(&state);
            assert_eq!(added,4);
            let a=open(&staged);
            let b=open(&staged);
            step(a);
            step(b);
            state=save(a);
            assert_eq!(state,save(b));
            let d=settlement_snapshot::restore(&state).unwrap();
            let (next_lab,next_grid)=d.lab.experiment.unwrap();
            let fed=next_grid.animals()[0];
            assert_eq!(next_grid.animals().len(),1);
            assert_eq!(next_grid.checkpoint().next_id,grid.checkpoint().next_id);
            assert_eq!((fed.id,fed.x,fed.y,fed.energy),(actor.id,actor.x,actor.y,actor.energy-1+12));
            let before_sum=grid.forage().iter().copied().map(u64::from).sum::<u64>();
            let after_sum=next_grid.forage().iter().copied().map(u64::from).sum::<u64>();
            let eaten=(fed.energy+1-actor.energy)/3;
            assert_eq!(before_sum+u64::from(added),after_sum+u64::from(eaten));
            assert_eq!(eaten,4);
            assert_eq!(next_lab.tile(X,Y).unwrap().fuel,lab.tile(X,Y).unwrap().fuel);
            assert_eq!(d.camp.unwrap().ledger().wood,read.camp.unwrap().ledger().wood);
            println!("native Step {}: depth {}, +{} forage, ate {}, actor {} energy {}, exact resume",
                next_lab.tick_count(),next_lab.tile(X,Y).unwrap().water,added,eaten,fed.id.0,fed.energy);
            close(a);
            close(b);
        }
        // Run three ordinary consecutive Steps without more credits. One
        // side cold-reopens mid-run; the other never reopens or reselects.
        let continuous=open(&state);
        let mut interrupted=open(&state);
        for i in 0..3 {
            if i==0 { choose(continuous,terrain_toolbar::TOOL_STEP); }
            if i<=1 { choose(interrupted,terrain_toolbar::TOOL_STEP); }
            assert_eq!(touch(continuous),3);
            assert_eq!(touch(interrupted),3);
            assert_eq!(save(continuous),save(interrupted));
            if i==0 {
                let checkpoint=save(interrupted);
                close(interrupted);
                interrupted=open(&checkpoint);
            }
        }
        close(interrupted);
        close(continuous);

    }
}
