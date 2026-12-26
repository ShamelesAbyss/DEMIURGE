//! Explicitly writes only a new experimental file; does not open an app save path.
use demiurge_core::{
    biome_field::Biome,
    settlement::{CampTrailKitchen, trail_kitchen_persistence::{MAX_TRAIL_KITCHEN_SNAPSHOT_BYTES, restore, snapshot}},
    surface_dynamics::Weather,
    surface_region::{REGION_SIDE, REGION_TILES, SurfaceRegion},
    terrain_edits::TerrainEdits,
    wildlife_grid::WildlifeGrid,
};
use std::{error::Error, fs::{File, OpenOptions}, io::{Read, Write}, path::Path};

fn record(path: &Path) -> Result<(), Box<dyn Error>> {
    let mut terrain=TerrainEdits::new(14);
    terrain.paint((76..=84).flat_map(|y|(76..=84).map(move|x|(x,y))),Biome::Forest)
        .map_err(|e|format!("{e:?}"))?;
    terrain.paint([(82,80)],Biome::Grass).map_err(|e|format!("{e:?}"))?;
    let mut region=SurfaceRegion::new(&terrain,80,80).ok_or("missing seeded region")?;
    let mut wildlife=WildlifeGrid::new(terrain.seed(),REGION_SIDE,REGION_SIDE,vec![30;REGION_TILES])
        .ok_or("invalid seeded wildlife")?;
    let mut camp=CampTrailKitchen::found(&region,80,80).map_err(|e|format!("{e:?}"))?;
    let mut advance=|c:&mut CampTrailKitchen| -> Result<_,Box<dyn Error>> {
        region.step(Weather::default()).ok_or("surface clock exhausted")?;
        wildlife.step(|_,_|true).ok_or("wildlife clock exhausted")?;
        Ok(c.step(&region).map_err(|e|format!("{e:?}"))?)
    };
    for _ in 0..3 { advance(&mut camp)?; }
    // Separate borrow for the build action against the same live patch.
    camp.establish(&region,82,80).map_err(|e|format!("{e:?}"))?;
    region.step(Weather::default()).ok_or("surface clock exhausted")?;
    wildlife.step(|_,_|true).ok_or("wildlife clock exhausted")?;
    let report=camp.step(&region).map_err(|e|format!("{e:?}"))?;
    let bytes=snapshot(&terrain,&region,&wildlife,&camp).map_err(|e|format!("{e:?}"))?;
    let mut file=OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    println!("Wrote {} bytes; last kitchen harvest: {}",bytes.len(),report.extra_food);
    Ok(())
}
fn inspect(path:&Path) -> Result<(), Box<dyn Error>> {
    let mut bytes=Vec::new();
    File::open(path)?.take(MAX_TRAIL_KITCHEN_SNAPSHOT_BYTES as u64+1).read_to_end(&mut bytes)?;
    if bytes.len()>MAX_TRAIL_KITCHEN_SNAPSHOT_BYTES { return Err("input exceeds bounded trial format".into()); }
    let reopened=restore(&bytes).map_err(|e|format!("{e:?}"))?;
    let camp=reopened.camp.ok_or("checkpoint contains no settlement")?;
    let (region,_)=reopened.lab.experiment.ok_or("checkpoint contains no lab")?;
    println!("Reopened experimental camp: site={:?}, remaining forage={:?}, tick={}",
        camp.site(),camp.remaining_site_forage(),region.tick_count());
    Ok(())
}
fn main() -> Result<(), Box<dyn Error>> {
    let mut args=std::env::args_os().skip(1);
    let (Some(mode),Some(path),None)=(args.next(),args.next(),args.next())
        else { return Err("usage: trail_kitchen_checkpoint record|inspect PATH".into()) };
    match mode.to_str() {
        Some("record") => record(Path::new(&path)),
        Some("inspect") => inspect(Path::new(&path)),
        _ => Err("mode must be record or inspect".into()),
    }
}
