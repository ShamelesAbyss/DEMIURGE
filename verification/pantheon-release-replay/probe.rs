
#[cfg(test)]
mod pantheon_release_witness {
    use super::*;
    use demiurge_core::civilization_snapshot::{restore_any, MAX_WORLD_V4_BYTES};
    use std::{env, fs, path::PathBuf};
    const W:i32=588;
    const H:i32=1174;
    fn save(v:*mut WorldView)->Vec<u8> {
        let mut b=vec![0;MAX_WORLD_V4_BYTES];
        let n=unsafe {dm_world_snapshot(v,b.as_mut_ptr(),b.len() as i32)};
        assert!(n>0);
        b.truncate(n as usize);
        b
    }
    fn select(v:*mut WorldView,tool:u8) {
        if unsafe { (&*v).selected_tool() } == tool { return; }
        let (x,y)=(0..H).rev().step_by(4).find_map(|y|(0..W).step_by(4).find_map(|x|
            (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(tool))).then_some((x,y)))).unwrap();
        assert_eq!(unsafe{dm_world_tap(v,W,H,x as f32,y as f32)},2);
    }
    fn step(v:*mut WorldView) {
        select(v,terrain_toolbar::TOOL_STEP);
        assert_eq!(unsafe{dm_world_tap(v,W,H,W as f32/2.,H as f32/2.)},3);
    }
    fn sites(b:&[u8])->(u64,Vec<(u32,(u16,u16))>) {
        assert!(b.starts_with(b"DME4"));
        let civ=restore_any(b).unwrap().civilization.unwrap();
        (civ.tick,civ.polis.iter().map(|c|(c.id.0,c.site)).collect())
    }
    #[test]
    fn pantheon_stable_release_two_camps() {
        let d=PathBuf::from(env::var_os("PROBE_DIR").unwrap());
        let v=dm_world_create();
        unsafe {
            if env::var("PROBE_LEG").unwrap()=="release" {
                select(v,terrain_toolbar::TOOL_CAMP);
                let (x,y)=(W as f32/2.,H as f32/2.);
                assert_eq!(dm_world_tap(v,W,H,x,y),3);
                let legacy=save(v);
                assert!(legacy.starts_with(b"DME3"));
                let pitch=(&*v).viewport(W,H).unwrap().tile_pitch;
                assert_eq!(dm_world_tap(v,W,H,x+2.*pitch,y),-5);
                assert_eq!(save(v),legacy);
                assert_eq!(dm_world_tap(v,W,H,x+6.*pitch,y),3);
                step(v);
                let b=save(v);
                let (tick,camps)=sites(&b);
                assert_eq!(tick,1);
                assert_eq!(camps,vec![(1,(256,256)),(2,(262,256))]);
                fs::write(d.join("stable.dme"),&b).unwrap();
                step(v);
                let after=save(v);
                assert_eq!(sites(&after),(tick+1,camps));
                fs::write(d.join("stable-step.dme"),after).unwrap();
            } else {
                let expected=fs::read(d.join("stable.dme")).unwrap();
                let initial=save(v);
                let (tick,camps)=sites(&expected);
                let mut broken=expected.clone();
                *broken.last_mut().unwrap()^=1;
                assert!(dm_prepare_world_restore(broken.as_ptr(),broken.len() as i32).is_null());
                assert_eq!(save(v),initial);
                let mut prepared=dm_prepare_world_restore(expected.as_ptr(),expected.len() as i32);
                assert!(!prepared.is_null());
                assert_eq!(save(v),initial);
                assert_eq!(dm_finish_world_restore(v,&mut prepared),1);
                assert!(prepared.is_null());
                assert_eq!(dm_world_clock_rate(v),0);
                assert_eq!(dm_world_pump(v,1_000_000_000),0);
                assert_eq!(save(v),expected);
                step(v);
                let after=save(v);
                assert_eq!(sites(&after),(tick+1,camps));
                assert_eq!(after,fs::read(d.join("stable-step.dme")).unwrap());
            }
            dm_world_destroy(v);
        }
    }
}
