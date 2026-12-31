//! A narrow fictional timber lane for comparing dry spread with a wet break.
use crate::{
    cosmogenesis::{BiomeKind, WorldGenSettings, WorldSizePreset},
    omnisphere::{OmnisphereWorld, region_cache::RegionCell},
};

pub const IGNITION: (u16, u16) = (123, 128);
pub const BREAK: (u16, u16) = (129, 128);
pub const EAST: (u16, u16) = (133, 128);

pub fn build() -> Result<OmnisphereWorld, &'static str> {
    let mut world = OmnisphereWorld::new(WorldGenSettings {
        name: "Firebreak".to_owned(),
        seed: 4507,
        size: WorldSizePreset::Tiny,
        starting_civ_density: 0,
        starting_wildlife: 0,
        ..WorldGenSettings::default()
    }, 48);
    for y in 122u16..=134 {
        for x in 118u16..=138 {
            let lane = y == IGNITION.1 && (IGNITION.0..=EAST.0).contains(&x);
            *world.cell_mut(x,y).ok_or("Firebreak terrain outside world")? = RegionCell {
                biome: if lane { BiomeKind::TemperateForest } else { BiomeKind::RockyFoothills },
                elevation: if lane { 126 } else { 179 },
                temperature: 135,
                moisture: if lane { 40 } else { 95 },
                fertility: if lane { 118 } else { 60 },
                timber: if lane { 42 } else { 0 },
                forage: if lane { 8 } else { 0 },
                modified: true,
                ..RegionCell::default()
            };
        }
    }
    Ok(world)
}
