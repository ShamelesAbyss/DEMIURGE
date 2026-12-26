//! A headless and reproducible resource-accounting witness, not gameplay UI.
use demiurge_core::{
    biome_field::Biome, settlement::Settlement,
    surface_dynamics::Weather, surface_region::SurfaceRegion, terrain_edits::TerrainEdits,
};

fn run(seed: u64, flood: bool) -> Result<(), String> {
    let mut edits = TerrainEdits::new(seed);
    edits.paint((75..=85).flat_map(|y| (75..=85).map(move |x| (x, y))), Biome::Forest)
        .map_err(|e| format!("paint: {e:?}"))?;
    let mut lab = SurfaceRegion::new(&edits, 80, 80).ok_or("lab could not initialize")?;
    let mut camp = Settlement::found(&lab, 80, 80).map_err(|e| format!("found: {e:?}"))?;
    println!("\nseed {seed} | {}", if flood { "flood pulse at turn 8" } else { "no flood" });
    println!("turn  land    people  houses  food-in  wood-in  food-left  wood-left");
    for _ in 0..24 {
        let turn = lab.tick_count() + 1;
        let weather = if turn == 8 && flood {
            Weather { rain_per_tile: 300, evaporation_per_tile: 0 }
        } else {
            Weather { rain_per_tile: 0, evaporation_per_tile: 3 }
        };
        lab.step(weather).ok_or("lab rejected a tick")?;
        let r = camp.step(&lab).map_err(|e| format!("step: {e:?}"))?;
        let l = camp.ledger();
        if !camp.validate() { return Err("unbalanced resource ledger".to_owned()); }
        println!("{turn:>4}  {:<6}  {:>6}  {:>6}  {:>7}  {:>7}  {:>9}  {:>9}",
            if r.site_safe { "dry" } else { "closed" }, camp.population(), camp.houses(),
            r.gathered_food, r.gathered_wood, l.food.stored, l.wood.stored);
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let seed = std::env::args().nth(1).map(|n| n.parse::<u64>())
        .transpose().map_err(|_| "seed must be an unsigned 64-bit integer")?.unwrap_or(4507);
    run(seed, false)?;
    run(seed, true)
}
