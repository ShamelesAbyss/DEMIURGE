//! Founders' Road: a provisioned starter town, the one ford, and an empty site.
//! No daughter town or travelers exist before a real expedition is ordered.
use super::{Culture, LivingKingdoms, OmnisphereWorld};
use crate::{
    civilization::hominis::Occupation,
    cosmogenesis::{BiomeKind, WorldGenSettings, WorldSizePreset},
    omnisphere::region_cache::RegionCell,
};

const SEED: u64 = 4507;
pub const HOME: (u16, u16) = (112, 112);
pub const FORD: (u16, u16) = (116, 112);
pub const SITE: (u16, u16) = (120, 112);

pub fn build() -> Result<(OmnisphereWorld, LivingKingdoms), &'static str> {
    let mut world = OmnisphereWorld::new(WorldGenSettings {
        name: "Founders' Road".to_owned(),
        seed: SEED,
        size: WorldSizePreset::Tiny,
        starting_wildlife: 0,
        starting_civ_density: 0,
        ..WorldGenSettings::default()
    }, 48);
    for y in 100u16..=132 {
        for x in 100u16..=132 {
            let near = |(cx,cy): (u16,u16)| x.abs_diff(cx) <= 2 && y.abs_diff(cy) <= 2;
            let crossing = y == FORD.1 && (HOME.0..=SITE.0).contains(&x);
            let dry = near(HOME) || near(SITE) || crossing;
            *world.cell_mut(x, y).ok_or("Founders' Road terrain outside world")? = RegionCell {
                biome: if dry { BiomeKind::Grassland } else { BiomeKind::DeepOcean },
                elevation: if (x,y) == FORD { 80 } else if dry { 205 } else { 75 },
                water: if dry { 0 } else { 600 },
                timber: if near(HOME) { 18 } else { 0 },
                forage: if near(HOME) || near(SITE) { 20 } else { 0 },
                fertility: 125,
                moisture: if dry { 112 } else { 238 },
                modified: true,
                ..RegionCell::default()
            };
        }
    }
    let mut kingdoms = LivingKingdoms::new(SEED);
    let home = kingdoms.found(&mut world, Culture::Dwarf, HOME.0, HOME.1)
        .map_err(|_| "Missing Founders' Road starter town")?;
    let capital = kingdoms.civilization.polis.get_mut(home).ok_or("Missing sponsor")?;
    capital.inventory.food = 72;
    capital.inventory.wood = 22;
    capital.prosperity_ticks = 24;
    capital.famine_ticks = 0;
    for resident in &mut kingdoms.civilization.inhabitants {
        resident.age_ticks = resident.age_ticks.max(24);
        if resident.occupation != Occupation::Leader {
            resident.occupation = Occupation::Healer;
        }
    }
    kingdoms.refresh_territory(&world);
    Ok((world, kingdoms))
}
