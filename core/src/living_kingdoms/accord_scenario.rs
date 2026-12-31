//! Authored political sandbox: a flooded ford divides two provisioned towns.
//! Only start state is scripted; diplomacy uses the live CONCORDIA poll.
use super::{Culture, LivingKingdoms, OmnisphereWorld};
use crate::{
    civilization::{concordia::TreatyKind, hominis::Occupation},
    cosmogenesis::{BiomeKind, WorldGenSettings, WorldSizePreset},
    omnisphere::region_cache::RegionCell,
};

const SEED: u64 = 4507;
pub const WEST: (u16, u16) = (112, 112);
pub const EAST: (u16, u16) = (120, 112);
pub const FORD: (u16, u16) = (116, 112);

pub fn build() -> Result<(OmnisphereWorld, LivingKingdoms), &'static str> {
    let mut world = OmnisphereWorld::new(WorldGenSettings {
        name: "Border Accord".to_owned(),
        seed: SEED,
        size: WorldSizePreset::Tiny,
        starting_wildlife: 0,
        starting_civ_density: 0,
        ..WorldGenSettings::default()
    }, 48);
    for y in 100u16..=132 {
        for x in 100u16..=132 {
            let near = |center: (u16, u16)| x.abs_diff(center.0) <= 2 && y.abs_diff(center.1) <= 2;
            let on_ford = (x, y) == FORD;
            let dry = near(WEST) || near(EAST) || (y == FORD.1 && (WEST.0..=EAST.0).contains(&x));
            *world.cell_mut(x, y).ok_or("Border Accord terrain outside world")? = RegionCell {
                biome: if dry { BiomeKind::Beach } else { BiomeKind::DeepOcean },
                elevation: if on_ford { 138 } else if dry { 200 } else { 75 },
                water: if on_ford { 48 } else if dry { 0 } else { 600 },
                timber: if dry && !on_ford { 16 } else { 0 },
                forage: if dry && !on_ford { 12 } else { 0 },
                fertility: 120,
                moisture: if dry { 112 } else { 240 },
                modified: true,
                ..RegionCell::default()
            };
        }
    }
    let mut kingdoms = LivingKingdoms::new(SEED);
    let lhs = kingdoms.found(&mut world, Culture::Human, WEST.0, WEST.1).map_err(|_| "Missing west camp")?;
    let rhs = kingdoms.found(&mut world, Culture::Dwarf, EAST.0, EAST.1).map_err(|_| "Missing east camp")?;
    for inhabitant in &mut kingdoms.civilization.inhabitants {
        if inhabitant.occupation != Occupation::Leader { inhabitant.occupation = Occupation::Healer; }
    }
    for id in [lhs, rhs] {
        kingdoms.civilization.polis.get_mut(id).ok_or("Missing accord camp")?.inventory.food = 70;
    }
    let pair = kingdoms.civilization.diplomacy.ensure(lhs, rhs);
    pair.treaty = TreatyKind::Conflict;
    pair.conflict_ticks = 1;
    pair.trust = -25;
    kingdoms.refresh_territory(&world);
    Ok((world, kingdoms))
}
