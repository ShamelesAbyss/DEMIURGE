//! Small hand-shaped basin for inspecting the ordinary Living Kingdoms hydrology.
use crate::{
    cosmogenesis::{BiomeKind, WorldArchetype, WorldGenSettings, WorldSizePreset, sample_tile},
    omnisphere::{OmnisphereWorld, region_cache::RegionCell},
};

pub const SOURCE: (u16, u16) = (123, 128);
pub const CAMERA: (f32, f32) = (128.5, 128.5);
pub const BASIN: (u16, u16) = (133, 128);

pub fn build() -> Result<OmnisphereWorld, &'static str> {
    let mut settings = WorldGenSettings {
        name: "Watercourse QA".to_owned(),
        seed: 4507,
        archetype: WorldArchetype::Supercontinent,
        size: WorldSizePreset::Tiny,
        land_water_ratio: 86,
        starting_civ_density: 0,
        starting_wildlife: 0,
        ..WorldGenSettings::default()
    };
    // Stable selection of the first baseline inland channel. Its current
    // hydrology must not be excluded as pre-existing offshore/ice topology.
    let inland = |s: &WorldGenSettings| {
        (SOURCE.0..=BASIN.0).all(|x| !sample_tile(s, x, SOURCE.1).biome.is_water())
    };
    if !inland(&settings) {
        settings.seed = (4508..4572)
            .find(|seed| inland(&WorldGenSettings { seed: *seed, ..settings.clone() }))
            .ok_or("Missing inland seed for Watercourse QA")?;
    }
    let mut world = OmnisphereWorld::new(settings, 48);
    for y in 123u16..=133 {
        for x in 119u16..=137 {
            let at = (x, y);
            let bed = y == SOURCE.1 && (SOURCE.0..=BASIN.0).contains(&x);
            let meadow = !bed && at != (SOURCE.0 - 1, SOURCE.1);
            *world.cell_mut(x, y).ok_or("Watercourse terrain outside world")? = RegionCell {
                biome: if bed { BiomeKind::Beach } else { BiomeKind::Grassland },
                elevation: if bed { 146 - 8 * ((x - SOURCE.0) as u8) } else { 228 },
                moisture: if bed { 76 } else { 105 },
                fertility: if meadow { 110 } else { 72 },
                forage: if meadow { 8 } else { 0 },
                temperature: 120,
                modified: true,
                ..RegionCell::default()
            };
        }
    }
    Ok(world)
}
