//! An authored nursery basin for observing the live forage and wildlife rules.
use crate::{
    cosmogenesis::{BiomeKind, WorldGenSettings, WorldSizePreset},
    omnisphere::{OmnisphereWorld, region_cache::RegionCell},
};

pub const CENTER: (u16, u16) = (144, 144);
pub const START_DEPTH: u16 = 90;

pub fn build() -> Result<OmnisphereWorld, &'static str> {
    let mut world = OmnisphereWorld::new(WorldGenSettings {
        name: "Wetland Nursery".to_owned(),
        seed: 4507,
        size: WorldSizePreset::Tiny,
        starting_wildlife: 0,
        starting_civ_density: 0,
        ..WorldGenSettings::default()
    }, 48);
    for y in CENTER.1 - 8..=CENTER.1 + 8 {
        for x in CENTER.0 - 8..=CENTER.0 + 8 {
            let (dx, dy) = (u32::from(x.abs_diff(CENTER.0)), u32::from(y.abs_diff(CENTER.1)));
            let pond = dx * dx + dy * dy <= 17;
            *world.cell_mut(x,y).ok_or("Wetland Nursery terrain outside world")? = RegionCell {
                biome: if pond { BiomeKind::Marshland } else { BiomeKind::Grassland },
                elevation: if pond { 104 } else { 185 },
                water: if pond { START_DEPTH } else { 0 },
                forage: 0,
                moisture: if pond { 128 } else { 108 },
                temperature: 140,
                fertility: 128,
                modified: true,
                ..RegionCell::default()
            };
        }
    }
    Ok(world)
}
