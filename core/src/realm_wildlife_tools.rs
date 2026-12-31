//! Deliberate single-animal release. No terrain changes or region-cache loads.
use crate::{
    WADE_MAX,
    biosphere::{BiosphereEcosystem, SpeciesId},
    cosmogenesis::{BiomeKind, sample_tile},
    omnisphere::{OmnisphereWorld, region_cache::RegionCoord},
};

const TILE_OCCUPANCY_LIMIT: usize = 4;
// Same local climate grace used by live habitat decisions. This is the site's
// baseline climate, not a prediction of every later seasonal condition.
const TEMPERATURE_GRACE: i16 = 18;

pub fn place_wildlife(
    world: &OmnisphereWorld,
    ecosystem: &mut BiosphereEcosystem,
    species: SpeciesId,
    x: u16,
    y: u16,
) -> String {
    let desc = species.descriptor();
    let reject = |reason: &str| format!("{} not placed: {reason}.", desc.name);
    let side = world.side();
    // BIOSPHERE clamps spawned locations; pick an in-range position that
    // preserves the player's chosen tile, including the last playable tile.
    if side != ecosystem.world_side || x == 0 || y == 0
        || x > side.saturating_sub(2) || y > side.saturating_sub(2)
    {
        return reject("choose a tile inside the world");
    }
    if ecosystem.creatures.len() >= ecosystem.max_creatures {
        return reject("wildlife population is at its limit");
    }
    let coord = RegionCoord::from_tile(x,y);
    let (biome, water, fire, lava, temperature) =
        if world.cache.get(coord).is_some() || world.cache.archived_dirty.contains_key(&coord) {
            let Some(c) = world.sample_or_cached(x,y) else {
                return reject("tile data is unavailable");
            };
            (c.biome,c.water,c.fire,c.lava,c.temperature)
        } else {
            // sample_or_cached's pristine fallback is only a viewport preview;
            // match actual region generation for the placement inputs instead.
            let c = sample_tile(&world.settings,x,y);
            let water = match c.biome {
                BiomeKind::DeepOcean => 600,
                BiomeKind::Shallows => 200,
                BiomeKind::FrozenLake => 140,
                _ if c.river_flow >= 120 => 100,
                _ => 0,
            };
            let lava = if c.biome == BiomeKind::VolcanicWasteland && c.prop_seed > 224 {
                120
            } else {
                0
            };
            (c.biome,water,0,lava,c.temperature)
        };
    if fire > 0 || lava > 0 {
        return reject("fire or active lava makes this tile unsafe");
    }
    if desc.is_aquatic {
        if water <= u16::from(WADE_MAX) || biome == BiomeKind::FrozenLake {
            return reject("needs unfrozen swimmable water");
        }
        if species == SpeciesId::AbyssLeviathan && water <= 360 {
            return reject("needs deep water");
        }
    } else if biome.is_water() || water > u16::from(WADE_MAX) {
        return reject("needs a dry release site");
    }
    if species == SpeciesId::AetherWisp && !biome.is_magical() {
        return reject("needs magical ground such as an Aether Grove");
    }
    if species == SpeciesId::EmberDrake && biome != BiomeKind::VolcanicWasteland {
        return reject("needs safe volcanic ground");
    }
    let t = i16::from(temperature);
    if t < i16::from(desc.ideal_temp_min) - TEMPERATURE_GRACE {
        return reject("the local climate is too cold");
    }
    if t > i16::from(desc.ideal_temp_max) + TEMPERATURE_GRACE {
        return reject("the local climate is too hot");
    }
    if ecosystem.creatures.iter()
        .filter(|c| c.health > 0 && c.x as u16 == x && c.y as u16 == y)
        .take(TILE_OCCUPANCY_LIMIT).count() == TILE_OCCUPANCY_LIMIT
    {
        return reject("too many creatures on this tile");
    }
    let max = f32::from(side - 2);
    if let Some(id) = ecosystem.spawn(
        species, (f32::from(x) + 0.5).min(max), (f32::from(y) + 0.5).min(max), None,
    ) {
        format!("Spawned {} #{id} at {x},{y}.", desc.name)
    } else {
        reject("wildlife population is at its limit")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmogenesis::{WorldGenSettings, WorldSizePreset};
    use crate::omnisphere::region_cache::RegionCell;

    fn fixture() -> (OmnisphereWorld, BiosphereEcosystem) {
        let mut world = OmnisphereWorld::new(WorldGenSettings {
            seed: 4507, size: WorldSizePreset::Tiny, ..WorldGenSettings::default()
        }, 48);
        *world.cell_mut(128,128).unwrap() = RegionCell {
            biome: BiomeKind::Grassland, temperature: 130, forage: 18, ..RegionCell::default()
        };
        *world.cell_mut(129,128).unwrap() = RegionCell {
            biome: BiomeKind::Shallows, temperature: 130, water: 140, ..RegionCell::default()
        };
        let population = BiosphereEcosystem::new(4507,world.side(),32);
        (world,population)
    }

    #[test]
    fn selected_swimmer_and_land_creature_are_exact_and_do_not_edit_world() {
        let (world,mut fauna) = fixture();
        let before = world.sample_or_cached(128,128).unwrap();
        assert_eq!(place_wildlife(&world,&mut fauna,SpeciesId::ShoalGlimmer,129,128),
            "Spawned Shoal Glimmer #1 at 129,128.");
        assert_eq!(place_wildlife(&world,&mut fauna,SpeciesId::CanopyStag,128,128),
            "Spawned Canopy Stag #2 at 128,128.");
        assert_eq!(fauna.creatures.iter().map(|c| c.species).collect::<Vec<_>>(),
            vec![SpeciesId::ShoalGlimmer,SpeciesId::CanopyStag]);
        assert_eq!(world.sample_or_cached(128,128).unwrap(), before);
        let bytes = fauna.encode_checkpoint();
        let reloaded = BiosphereEcosystem::decode_checkpoint(&bytes,4507,world.side()).unwrap();
        assert_eq!(reloaded.encode_checkpoint(), bytes);
    }

    #[test]
    fn dry_fish_fire_and_climate_rejections_leave_checkpoint_bytes_unchanged() {
        let (mut world,mut fauna) = fixture();
        world.cell_mut(129,128).unwrap().fire = 1;
        let before = fauna.encode_checkpoint();
        assert!(place_wildlife(&world,&mut fauna,SpeciesId::ShoalGlimmer,128,128)
            .contains("unfrozen swimmable water"));
        assert!(place_wildlife(&world,&mut fauna,SpeciesId::ShoalGlimmer,129,128)
            .contains("fire or active lava"));
        world.cell_mut(128,128).unwrap().temperature = 160;
        assert!(place_wildlife(&world,&mut fauna,SpeciesId::TundraElk,128,128)
            .contains("too hot"));
        assert_eq!(fauna.encode_checkpoint(), before);
    }

    #[test]
    fn placement_respects_occupancy_and_total_capacity() {
        let (world,mut fauna) = fixture();
        for _ in 0..TILE_OCCUPANCY_LIMIT {
            assert!(place_wildlife(&world,&mut fauna,SpeciesId::CanopyStag,128,128)
                .starts_with("Spawned"));
        }
        assert!(place_wildlife(&world,&mut fauna,SpeciesId::VeldtGrazer,128,128)
            .contains("too many creatures"));
        while fauna.creatures.len() < fauna.max_creatures {
            fauna.spawn(SpeciesId::VeldtGrazer,124.,124.,None).unwrap();
        }
        let before = fauna.encode_checkpoint();
        assert!(place_wildlife(&world,&mut fauna,SpeciesId::ShoalGlimmer,129,128)
            .contains("population is at its limit"));
        assert_eq!(fauna.encode_checkpoint(), before);
    }

    #[test]
    fn untouched_region_can_be_checked_without_loading_or_advancing_the_cache() {
        let (world,mut fauna) = fixture();
        let before = fauna.encode_checkpoint();
        let coord = RegionCoord::from_tile(64,64);
        assert!(world.cache.get(coord).is_none());
        let expected = sample_tile(&world.settings,64,64);
        let receipt = place_wildlife(&world,&mut fauna,SpeciesId::AetherWisp,64,64);
        if !expected.biome.is_magical() {
            assert!(receipt.contains("needs magical ground") || receipt.contains("needs a dry release site")
                || receipt.contains("active lava"));
            assert_eq!(fauna.encode_checkpoint(),before);
        }
        assert!(world.cache.get(coord).is_none());
        assert!(!world.cache.archived_dirty.contains_key(&coord));
    }
    #[test]
    fn river_release_follows_live_depth_after_cold_reopen_without_streaming_tile() {
        let (mut world, mut fauna) = fixture();
        // Tiny seed 4507, existing unedited freshwater rather than a made-up pool.
        let (x, y) = (32, 44);
        let sample = sample_tile(&world.settings, x, y);
        assert!(sample.river_flow >= 120 && !sample.biome.is_water());
        let coord = RegionCoord::from_tile(x, y);
        assert!(world.cache.get(coord).is_none());
        let before = fauna.encode_checkpoint();
        assert!(place_wildlife(&world, &mut fauna, SpeciesId::CanopyStag, x, y)
            .contains("dry release site"));
        assert!(place_wildlife(&world, &mut fauna, SpeciesId::AbyssLeviathan, x, y)
            .contains("deep water"));
        assert_eq!(fauna.encode_checkpoint(), before);
        assert!(place_wildlife(&world, &mut fauna, SpeciesId::ShoalGlimmer, x, y)
            .starts_with("Spawned Shoal Glimmer"));
        assert!(world.cache.get(coord).is_none());

        let live = world.cell_mut(x, y).unwrap();
        assert_eq!(live.water, 100);
        live.water = u16::from(WADE_MAX);
        let payload = world.export_dme5(vec![], vec![]).unwrap();
        let reopened = OmnisphereWorld::import_dme5(&payload, 48).unwrap().0;
        assert!(reopened.cache.get(coord).is_none());
        assert!(reopened.cache.archived_dirty.contains_key(&coord));

        let before = fauna.encode_checkpoint();
        assert!(place_wildlife(&reopened, &mut fauna, SpeciesId::ShoalGlimmer, x, y)
            .contains("unfrozen swimmable water"));
        assert_eq!(fauna.encode_checkpoint(), before);
        assert!(place_wildlife(&reopened, &mut fauna, SpeciesId::CanopyStag, x, y)
            .starts_with("Spawned Canopy Stag"));
        assert_eq!(fauna.creatures.len(), 2);
        assert!(reopened.cache.get(coord).is_none());
    }
}
