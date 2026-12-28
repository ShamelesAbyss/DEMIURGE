use demiurge_core::{WADE_MAX,lab_snapshot,surface_region::{SurfaceRegion,REGION_SIDE},wildlife_grid::WildlifeGrid};
use demiurge_lumen_host::{terrain_toolbar as bar,world_frame::WorldView};
use eidolith::genesis_alife::{GenesisAdaptationMode,GenesisConfig,GenesisRuntime,HabitatState,TrophicRole};
use std::ffi::c_void;

unsafe extern "C" {
    fn dm_world_create() -> *mut c_void;
    fn dm_world_destroy(view: *mut c_void);
    fn dm_world_tap(view: *mut c_void, w:i32, h:i32,x:f32,y:f32) -> i32;
    fn dm_world_snapshot(view:*const c_void, out:*mut u8, capacity:i32) -> i32;
}
const W:i32=588;
const H:i32=1174;
fn choose(world:*mut c_void,id:u8) {
    for y in (H-300..H).rev().step_by(3) {
        for x in (0..W).step_by(3) {
            if bar::hit(W,H,x as f32,y as f32)==Some(Some(id)) {
                assert_eq!(unsafe{dm_world_tap(world,W,H,x as f32,y as f32)},2);
                return;
            }
        }
    }
    panic!("could not find real toolbar control");
}
fn snapshot(world:*mut c_void)->Vec<u8>{
    let mut bytes=vec![0;demiurge_core::settlement_snapshot::MAX_WORLD_SNAPSHOT_BYTES];
    let n=unsafe{dm_world_snapshot(world,bytes.as_mut_ptr(),bytes.len() as i32)};
    assert!(n>0);
    bytes.truncate(n as usize);
    bytes
}
fn parse(bytes:&[u8])->(SurfaceRegion,WildlifeGrid){
    lab_snapshot::restore(bytes).unwrap().experiment.unwrap()
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Probe { food:i64, walkable:u32, flood:u32, burning:u32, lava:u32, wetness:u32 }
fn read_patch(region:&SurfaceRegion,grid:&WildlifeGrid,(cx,cy):(u16,u16))->Probe {
    let (sx,sy)=region.origin();
    let mut p=Probe { food:0,walkable:0,flood:0,burning:0,lava:0,wetness:0 };
    for y in cy-2..=cy+2 {
        for x in cx-2..=cx+2 {
            let t=region.tile(x,y).expect("fixed 5x5 window inside Lab");
            let w = t.water > u16::from(WADE_MAX);
            p.flood+=u32::from(w);
            p.burning+=u32::from(t.burning);
            p.lava+=u32::from(t.lava>0);
            p.wetness+=u32::from(t.water.min(32));
            if !w && !t.burning && t.lava==0 {
                let local=(usize::from(y-sy)*usize::from(REGION_SIDE))+usize::from(x-sx);
                p.food+=i64::from(grid.forage()[local]);
                p.walkable+=1;
            }
        }
    }
    p
}
fn shadow(seed:u64,p:Probe,food_cap:i64)->(f32,Vec<(usize,i64,u64)>){
    let mut c=GenesisConfig::standard(seed);
    c.max_population=4;
    c.repro_energy_threshold=1_000_000;
    c.adaptation=GenesisAdaptationMode::FrozenModelFallback;
    c.controls.enable_training=false;
    let mut g=GenesisRuntime::new(c).unwrap();
    // This intentionally aggregates cell observations, not routes or actor identity.
    // Temperature is not in the game habitat observation: keep it constant in both runs.
    let habitat=HabitatState {
        habitat_id:0,temp_c:20.,moisture:p.wetness as f32/(25.*32.),
        hazard:((0.5*p.flood as f32+p.burning as f32+p.lava as f32)/25.).clamp(0.,1.),
        food_stock:p.food,food_regen_per_tick:0,food_cap,
        carrying_capacity:p.walkable.max(1),
        births:0,deaths:0,migrated_in:0,migrated_out:0,
    };
    let suitability=habitat.suitability(20.,0.3,3);
    g.add_habitat(habitat);
    for _ in 0..3 { g.spawn_founder(0,TrophicRole::Herbivore,55,1.,20.).unwrap(); }
    let trace=(0..8).map(|_|{
        let report=g.step_tick();
        (report.live_population,g.organisms().values().map(|o|o.energy).sum(),g.state_hash())
    }).collect();
    (suitability,trace)
}
fn main(){
    let world=unsafe{dm_world_create()};
    choose(world,bar::TOOL_STEP);
    assert_eq!(unsafe{dm_world_tap(world,W,H,294.,587.)},3);
    let baseline=snapshot(world);
    let (dry,dry_grid)=parse(&baseline);
    let origin=dry.origin();
    let (cx,cy)=(origin.0+5,origin.1+5);
    let v=unsafe{(&mut *world.cast::<WorldView>()).frame(W,H).unwrap().viewport};
    let x=(f32::from(cx)-f32::from(v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x);
    let y=(f32::from(cy)-f32::from(v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y);
    let pulse=|tool,expected| {
        choose(world,tool);
        assert_eq!(unsafe{dm_world_tap(world,W,H,x,y)},expected);
        snapshot(world)
    };
    let rain=pulse(bar::TOOL_RAIN,3);
    let drain=pulse(bar::TOOL_DRAIN,3);
    let impact=pulse(bar::TOOL_METEOR,6);
    assert_eq!(&impact[..4],b"DME2");
    let profiles=[("dry",&baseline),("rain",&rain),("drain",&drain),("meteor",&impact)]
        .map(|(name,b)| {
            let (region,grid)=parse(b);
            assert_eq!(region.tick_count(),dry.tick_count(),"only real weather, no step");
            assert_eq!(grid.checkpoint(),dry_grid.checkpoint(),"observation does not revise game wildlife");
            (name,read_patch(&region,&grid,(cx,cy)))
        });
    let dry_obs=profiles[0].1; let rain_obs=profiles[1].1; let drain_obs=profiles[2].1; let impact_obs=profiles[3].1;
    assert!(dry_obs.food>0 && rain_obs.flood>dry_obs.flood && rain_obs.food<dry_obs.food);
    assert_eq!(dry_obs,drain_obs);
    assert!(impact_obs.burning>drain_obs.burning && impact_obs.lava>drain_obs.lava);
    let cap=dry_obs.food;
    let trace=profiles.map(|(name,p)| {
        let a=shadow(4507,p,cap);
        assert_eq!(a,shadow(4507,p,cap),"same seed/input replay");
        println!("{name} {p:?} suitability={:.3} energy={:?} live={:?}",a.0,
            a.1.iter().map(|r|r.1).collect::<Vec<_>>(),a.1.iter().map(|r|r.0).collect::<Vec<_>>());
        a
    });
    assert_eq!(trace[0],trace[2]);
    assert_ne!(trace[0],trace[1]);
    assert_ne!(trace[2],trace[3]);
    assert_eq!(snapshot(world),impact,"AION observation and ticking leave active game save bytes untouched");
    println!("seed=4507 target={cx},{cy} paired shadow traces passed; no GNS2 write, no game actor changes");
    unsafe{dm_world_destroy(world)};
}
