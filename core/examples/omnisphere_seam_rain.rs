use demiurge_core::{biome_field::Biome, surface_dynamics::Weather, surface_registry::SurfaceRegistry, terrain_edits::TerrainEdits};

fn main() {
    let mut terrain = TerrainEdits::new(2701);
    for y in 0..64 { terrain.paint((0..64).map(|x| (x,y)),Biome::Sand).unwrap(); }
    let mut r=SurfaceRegistry::new(terrain.seed());
    for (x,y) in [(0,0),(32,0),(0,32),(32,32)] { r.activate(&terrain,x,y).unwrap(); }
    let dump=|title,r:&SurfaceRegistry| {
        println!("{title}: rows=29..34, columns=29..34; pipes divide 32-tile regions");
        for y in 29..=34 {
            if y==32 { println!("------------+------------"); }
            for x in 29..=34 {
                if x==32 { print!("|"); }
                print!("{:3} ",r.tile(x,y).unwrap().water);
            }
            println!();
        }
    };
    dump("Before", &r);
    let rain=r.rain(31,31,37).unwrap();
    assert_eq!((rain.accepted,rain.cross_region_accepted,rain.changed_cells),(185,74,5));
    println!("Rain: {rain:?}");
    dump("Rain, before ticking", &r);
    let tick=r.step(Weather::default()).unwrap();
    assert_eq!((tick.total.water_before,tick.total.water_after),(185,185));
    println!("Physics tick: accepted seam flow {}, water {} -> {}",tick.cross_region_water,tick.total.water_before,tick.total.water_after);
    dump("After one physics tick", &r);
}
