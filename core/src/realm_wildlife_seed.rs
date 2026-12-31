//! Deterministic, bounded founding populations for a fresh Omnisphere realm.
//! Sampling a pristine region is read-only; starting density zero is truly empty.
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    WADE_MAX,
    biosphere::{BiosphereEcosystem, SpeciesId, TrophicClass},
    cosmogenesis::BiomeKind,
    engine_bridge::DeterministicRng,
    omnisphere::{
        OmnisphereWorld,
        region_cache::{RegionCell, RegionCoord, ResidentRegion},
    },
};

const CENTER_SITES: usize = 12;
const WORLD_SITES: usize = 8;
// Try a local school/herd within a few tiles of its anchor; climate and
// availability are checked again for each actual occupied tile.
const NEARBY: [(i16, i16); 13] = [
    (0, 0), (1, 0), (-1, 0), (0, 1), (0, -1),
    (1, 1), (-1, 1), (1, -1), (-1, -1),
    (2, 0), (-2, 0), (0, 2), (0, -2),
];

/// Seed an empty, tick-zero ecosystem once. Returns the population added.
/// Does not revive a saved or simulated ecosystem, load regions, or modify terrain.
pub fn seed_natural(
    world: &OmnisphereWorld,
    ecosystem: &mut BiosphereEcosystem,
    density: u8,
) -> usize {
    if density == 0 || ecosystem.tick != 0 || !ecosystem.creatures.is_empty()
        || ecosystem.seed != world.settings.seed || ecosystem.world_side != world.side()
    {
        return 0;
    }

    let side = world.side();
    let cap = (5 + usize::from(density.min(100))).min(ecosystem.max_creatures);
    let mid = i32::from(side / 2);
    let near = i32::from((side / 4).min(34));
    let mut rng = DeterministicRng::new(world.settings.seed ^ 0x7417_10AF_E201_7B38);
    let mut samples = NaturalTerrain { world, pristine: BTreeMap::new() };
    let mut used = BTreeSet::new();
    let mut count = 0;

    for i in 0..CENTER_SITES + WORLD_SITES {
        if count >= cap { break; }
        let local = |value: u64| -> u16 {
            (mid + (value % (near * 2 + 1) as u64) as i32 - near)
                .clamp(2, i32::from(side - 3)) as u16
        };
        let (x, y) = if i < CENTER_SITES {
            (local(rng.next_bounded((near * 2 + 1) as u64)),
             local(rng.next_bounded((near * 2 + 1) as u64)))
        } else {
            (2 + rng.next_bounded(u64::from(side - 4)) as u16,
             2 + rng.next_bounded(u64::from(side - 4)) as u16)
        };
        let Some(cell) = samples.cell(x, y) else { continue; };
        let mut group = candidates(cell);
        let rotate = rng.next_bounded(group.len() as u64) as usize;
        group.rotate_left(rotate);
        // Prefer a group which actually suits the anchor. If the anchor is
        // burning or none of the local fauna tolerate its climate, skip the site.
        let Some(sp) = group.into_iter().find(|&sp| suitable(sp, cell)) else { continue; };
        let qty = match (sp, sp.descriptor().trophic) {
            (SpeciesId::ShoalGlimmer, _) => 2 + usize::from(density > 20) + usize::from(density > 60),
            (SpeciesId::AbyssLeviathan, _) | (_, TrophicClass::Mystic) => 1,
            (_, TrophicClass::Carnivore) => 1 + usize::from(density > 50),
            _ => 1 + usize::from(density > 15) + usize::from(density > 45),
        };
        let mut spawned = 0;
        for (ox, oy) in NEARBY {
            if count >= cap || spawned >= qty { break; }
            let (Some(px), Some(py)) = (x.checked_add_signed(ox), y.checked_add_signed(oy)) else { continue; };
            if px < 1 || py < 1 || px > side - 3 || py > side - 3 || used.contains(&(px, py))
                || !samples.cell(px, py).is_some_and(|c| suitable(sp, c))
            {
                continue;
            }
            if ecosystem.spawn(sp, f32::from(px) + 0.5, f32::from(py) + 0.5, None).is_none() {
                return count;
            }
            used.insert((px, py));
            spawned += 1;
            count += 1;
        }
    }
    count
}

fn candidates(c: RegionCell) -> [SpeciesId; 4] {
    use SpeciesId::*;
    if c.water > u16::from(WADE_MAX) && c.biome != BiomeKind::FrozenLake {
        return if c.biome == BiomeKind::DeepOcean {
            [ShoalGlimmer, AbyssLeviathan, ShoalGlimmer, AbyssLeviathan]
        } else {
            [ShoalGlimmer; 4]
        };
    }
    match c.biome {
        BiomeKind::Grassland | BiomeKind::FlowerMeadow => [VeldtGrazer, VeldtGrazer, AmberPollinator, DuskProwler],
        BiomeKind::TemperateForest | BiomeKind::DenseJungle => [CanopyStag, CanopyStag, BriarBoar, AmberPollinator],
        BiomeKind::Marshland => [MireBear, BriarBoar, BriarBoar, GaleSwift],
        BiomeKind::SnowPeak | BiomeKind::Mountain => [TundraElk, GlacierFang, GaleSwift, TundraElk],
        BiomeKind::Desert | BiomeKind::RockyFoothills | BiomeKind::CrystalSteppe => [CragViper, SunHawk, GaleSwift, SunHawk],
        BiomeKind::AetherGrove => [AetherWisp, CanopyStag, AmberPollinator, AetherWisp],
        BiomeKind::VolcanicWasteland => [AshVulture, EmberDrake, AshVulture, CragViper],
        BiomeKind::Beach => [GaleSwift, GaleSwift, SunHawk, GaleSwift],
        _ => [GaleSwift; 4],
    }
}

fn suitable(sp: SpeciesId, cell: RegionCell) -> bool {
    use SpeciesId::*;
    let desc = sp.descriptor();
    if cell.fire > 0 || cell.lava > 0 || !(desc.ideal_temp_min..=desc.ideal_temp_max).contains(&cell.temperature) {
        return false;
    }
    if desc.is_aquatic {
        return cell.water > u16::from(WADE_MAX) && cell.biome != BiomeKind::FrozenLake
            && (sp != AbyssLeviathan || (cell.biome == BiomeKind::DeepOcean && cell.water >= 400));
    }
    if cell.water > u16::from(WADE_MAX) || cell.biome.is_water() { return false; }
    match sp {
        GaleSwift => cell.elevation >= 100,
        AetherWisp => cell.biome == BiomeKind::AetherGrove && cell.magic > 0,
        EmberDrake => cell.biome == BiomeKind::VolcanicWasteland,
        AmberPollinator => cell.forage > 0 && matches!(cell.biome, BiomeKind::FlowerMeadow
            | BiomeKind::Grassland | BiomeKind::TemperateForest | BiomeKind::DenseJungle | BiomeKind::AetherGrove),
        _ if matches!(desc.trophic, TrophicClass::Herbivore | TrophicClass::Omnivore) => cell.forage > 0,
        _ => true,
    }
}

struct NaturalTerrain<'a> {
    world: &'a OmnisphereWorld,
    // At most the regions touched by the 20 local placement stencils.
    pristine: BTreeMap<RegionCoord, ResidentRegion>,
}
impl NaturalTerrain<'_> {
    fn cell(&mut self, x: u16, y: u16) -> Option<RegionCell> {
        if !self.world.in_bounds(x, y) { return None; }
        let coord = RegionCoord::from_tile(x, y);
        if self.world.cache.get(coord).is_some() || self.world.cache.archived_dirty.contains_key(&coord) {
            return self.world.sample_or_cached(x, y);
        }
        let region = self.pristine.entry(coord)
            .or_insert_with(|| ResidentRegion::generate(&self.world.settings, coord, 0));
        Some(region.cells[RegionCoord::local_index(x, y)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmogenesis::{WorldArchetype, WorldGenSettings, WorldSizePreset};

    fn fixture() -> OmnisphereWorld {
        OmnisphereWorld::new(WorldGenSettings {
            seed: 4507, size: WorldSizePreset::Tiny, archetype: WorldArchetype::Continents,
            ..WorldGenSettings::default()
        }, 48)
    }

    #[test]
    fn starters_repeat_exactly_without_requiring_residency_or_writes() {
        let w = fixture();
        let mut warm = fixture();
        let _ = warm.stream_around_camera(128, 128, 2);
        let (mut a, mut b) = (BiosphereEcosystem::new(4507, 256, 256), BiosphereEcosystem::new(4507, 256, 256));
        let before = w.state_hash();
        let count = seed_natural(&w, &mut a, 80);
        assert!(count > 10, "sparse predictable populations: {count}");
        assert_eq!(count, seed_natural(&warm, &mut b, 80));
        assert_eq!(a.encode_checkpoint(), b.encode_checkpoint());
        assert_eq!(before, w.state_hash());
        assert_eq!(w.cache.resident_len(), 0);
        assert_eq!(seed_natural(&w, &mut a, 80), 0);
    }

    #[test]
    fn the_archipelago_starts_actual_schools_in_real_generated_water() {
        let w = OmnisphereWorld::new(WorldGenSettings {
            seed: 4507, size: WorldSizePreset::Tiny, archetype: WorldArchetype::Archipelago,
            land_water_ratio: 24, ..WorldGenSettings::default()
        }, 48);
        let mut life = BiosphereEcosystem::new(4507, 256, 256);
        seed_natural(&w, &mut life, 90);
        let school: Vec<_> = life.creatures.iter()
            .filter(|c| c.species == SpeciesId::ShoalGlimmer).collect();
        assert!(school.len() >= 2, "a water-rich realm should start actual fish");
        let mut terrain = NaturalTerrain { world: &w, pristine: BTreeMap::new() };
        assert!(school.iter().all(|c| terrain.cell(c.x as u16, c.y as u16)
            .is_some_and(|tile| tile.water > u16::from(WADE_MAX))));
        assert!(school.iter().enumerate().any(|(i, a)| school.iter().skip(i + 1)
            .any(|b| (a.x - b.x).abs() + (a.y - b.y).abs() <= 2.0)));
    }

    #[test]
    fn habitat_legality_checks_each_animal_and_zero_starts_empty() {
        let w = fixture();
        let mut life = BiosphereEcosystem::new(4507, 256, 256);
        let empty = life.encode_checkpoint();
        assert_eq!(seed_natural(&w, &mut life, 0), 0);
        assert_eq!(life.encode_checkpoint(), empty);
        let count = seed_natural(&w, &mut life, 90);
        assert!(count > 0);
        let mut lookup = NaturalTerrain { world: &w, pristine: BTreeMap::new() };
        let mut positions = BTreeSet::new();
        for animal in &life.creatures {
            let at = (animal.x as u16, animal.y as u16);
            assert!(positions.insert(at));
            let c = lookup.cell(at.0, at.1).unwrap();
            assert!(suitable(animal.species, c));
            assert!(if animal.species.descriptor().is_aquatic {
                c.water > u16::from(WADE_MAX) && c.biome != BiomeKind::FrozenLake
            } else { c.water <= u16::from(WADE_MAX) && !c.biome.is_water() });
        }
        let fish = SpeciesId::ShoalGlimmer;
        let field = RegionCell { water: 0, temperature: 120, ..RegionCell::default() };
        assert!(!suitable(fish, field));
        assert!(suitable(fish, RegionCell { water: 200, biome: BiomeKind::Shallows, ..field }));
        assert!(!suitable(fish, RegionCell { water: 200, biome: BiomeKind::FrozenLake, ..field }));
        assert!(!suitable(SpeciesId::VeldtGrazer, RegionCell { fire: 1, ..field }));
    }
}
