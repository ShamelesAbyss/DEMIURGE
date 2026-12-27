#[cfg(test)]
mod pantheon_save_legacy {
    use super::*;
    use demiurge_core::settlement_snapshot::{restore, MAX_WORLD_SNAPSHOT_BYTES};
    use std::{env, fs, path::PathBuf};

    const W:i32=588;
    const H:i32=1174;
    const CENTER:(u16,u16)=(256,256);
    const IMPACT:(u16,u16)=(260,260);

    fn path(name:&str)->PathBuf { PathBuf::from(env::var_os("PROBE_DIR").unwrap()).join(name) }

    pub(super) fn action(v:*mut WorldView, key:u8, site:(u16,u16), expected:i32) {
        let (x,y)=(0..H).rev().step_by(3).find_map(|y|(0..W).step_by(3).find_map(|x|
            (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(key))).then_some((x,y))
        )).unwrap();
        unsafe {
            let select=if key==terrain_toolbar::TOOL_QUENCH {7} else {2};
            assert_eq!(dm_world_tap(v,W,H,x as f32,y as f32),select);
            let vp=(&*v).viewport(W,H).unwrap();
            let x=vp.origin_x+(f32::from(site.0)-f32::from(vp.offset_x)+0.5)*vp.tile_pitch;
            let y=vp.origin_y+(f32::from(site.1)-f32::from(vp.offset_y)+0.5)*vp.tile_pitch;
            assert_eq!(pick_world_tile(&vp,W,H,x,y),Some(site));
            assert_eq!(dm_world_tap(v,W,H,x,y),expected,"tool {key} at {site:?}");
        }
    }

    fn save(v:*mut WorldView)->Vec<u8> {
        let mut b=vec![0;MAX_WORLD_SNAPSHOT_BYTES];
        let n=unsafe { dm_world_snapshot(v,b.as_mut_ptr(),b.len() as i32) };
        assert!(n>0);
        b.truncate(n as usize);
        b
    }

    #[test]
    fn pantheon_save_legacy_replay() {
        use terrain_toolbar::*;
        let v=dm_world_create();
        if env::var("PROBE_LEG").unwrap()=="release" {
            action(v,TOOL_CAMP,CENTER,3);
            action(v,TOOL_STEP,CENTER,3);
            let dry=save(v);
            action(v,TOOL_RAIN,CENTER,3);
            assert_ne!(save(v),dry);
            action(v,TOOL_DRAIN,CENTER,3);
            assert_eq!(save(v),dry,"paused Rain→Drain exactly reverses the checkpoint");

            let (lab,_) = restore(&dry).unwrap().lab.experiment.unwrap();
            let fire_site = (256..=264).flat_map(|y|(256..=264).map(move |x|(x,y)))
                .find(|&(x,y)| lab.tile(x,y).is_some_and(|tile| tile.fuel>0 && tile.water==0 && tile.lava==0))
                .expect("fixture needs a dry fuel tile");
            action(v,TOOL_IGNITE,fire_site,3);
            let fire=save(v);
            let decoded=restore(&fire).unwrap();
            assert!(decoded.lab.experiment.unwrap().0.tile(fire_site.0,fire_site.1).unwrap().burning);
            action(v,TOOL_QUENCH,fire_site,3);
            assert_eq!(save(v),dry,"without a Step, Quench reverses ignition exactly");

            action(v,TOOL_METEOR,IMPACT,6);
            let meteor=save(v);
            let (lab,_)=restore(&meteor).unwrap().lab.experiment.unwrap();
            assert!(lab.tile(IMPACT.0,IMPACT.1).unwrap().lava>0);
            assert_eq!(lab.tick_count(),1);
            action(v,TOOL_DRAIN,IMPACT,-6);
            assert_eq!(save(v),meteor,"Drain does not undo a meteor or remove lava");
            fs::write(path("source.dme"),meteor).unwrap();
            action(v,TOOL_STEP,CENTER,3);
            fs::write(path("release-after.dme"),save(v)).unwrap();
        } else {
            let incoming=fs::read(path("source.dme")).unwrap();
            let original=save(v);
            let mut corrupt=incoming.clone();
            *corrupt.last_mut().unwrap()^=1;
            unsafe {
                assert!(dm_prepare_world_restore(corrupt.as_ptr(),corrupt.len() as i32).is_null());
                assert_eq!(save(v),original);
                let mut prepared=dm_prepare_world_restore(incoming.as_ptr(),incoming.len() as i32);
                assert!(!prepared.is_null());
                assert_eq!(save(v),original);
                assert_eq!(dm_finish_world_restore(v,&mut prepared),1);
                assert!(prepared.is_null());
                assert_eq!(dm_world_clock_rate(v),0);
            }
            assert_eq!(save(v),incoming);
            action(v,TOOL_STEP,CENTER,3);
            assert_eq!(save(v),fs::read(path("release-after.dme")).unwrap(),"same next Step");
        }
        unsafe { dm_world_destroy(v); }
    }
}
