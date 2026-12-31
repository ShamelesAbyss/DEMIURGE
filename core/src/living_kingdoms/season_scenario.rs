//! Turning Year: two real freshwater ponds differ only in base temperature.
use crate::{
    cosmogenesis::{BiomeKind, WorldGenSettings, WorldSizePreset},
    omnisphere::{OmnisphereWorld, region_cache::RegionCell},
};

pub const COOL: (u16, u16) = (139, 144);
pub const WARM: (u16, u16) = (150, 144);

pub fn build() -> Result<OmnisphereWorld, &'static str> {
    let mut world = OmnisphereWorld::new(WorldGenSettings {
        name: "Turning Year".to_owned(),
        seed: 4507,
        size: WorldSizePreset::Tiny,
        starting_wildlife: 0,
        starting_civ_density: 0,
        ..WorldGenSettings::default()
    }, 48);
    for y in 136u16..=152 {
        for x in 132u16..=157 {
            let within = |(cx,cy): (u16,u16)| x.abs_diff(cx)<=3 && y.abs_diff(cy)<=3;
            let cool = within(COOL);
            let pond = cool || within(WARM);
            *world.cell_mut(x,y).ok_or("Turning Year terrain outside world")? = RegionCell {
                biome: if pond { BiomeKind::Marshland } else { BiomeKind::Grassland },
                elevation: if pond { 104 } else { 185 },
                water: if pond { 90 } else { 0 },
                forage: 0,
                moisture: 128,
                temperature: if cool { 54 } else { 125 },
                fertility: 128,
                modified: true,
                ..RegionCell::default()
            };
        }
    }
    Ok(world)
}
