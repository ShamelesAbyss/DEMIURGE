//! Convert a changed local simulation cell to a real procedural atlas tile.
use demiurge_core::{biome_field::Biome, surface_dynamics::SurfaceTile};
use crate::climate_view::atlas_id;

pub const FIRE_ID: i16 = 41;
pub const ASH_ID: i16 = 42;
pub const COOLED_STONE_ID: i16 = 43;

pub fn visible_tile(base: &SurfaceTile, now: &SurfaceTile) -> Option<i16> {
    if now.burning { return Some(FIRE_ID); }
    if now.lava > 0 && (now.lava != base.lava || now.water != base.water) {
        return Some(atlas_id(Biome::Lava));
    }
    if now.water > 0 && (now.water != base.water || now.lava != base.lava) {
        return Some(atlas_id(if now.water >= 128 { Biome::DeepOcean } else { Biome::Shallows }));
    }
    if now.stone > base.stone { return Some(COOLED_STONE_ID); }
    if now.fuel < base.fuel { return Some(ASH_ID); }
    if now.water == 0 && base.water > 0 { return Some(atlas_id(Biome::Sand)); }
    if now.lava == 0 && base.lava > 0 { return Some(COOLED_STONE_ID); }
    None
}

/// Patterned opaque texture cells for burning, ash and cooled lava. The
/// normal biome painter's footprints and all other atlas space are untouched.
pub fn compose(rgba: &mut [u8]) -> bool {
    const W: usize = 448;
    const H: usize = 420;
    if rgba.len() != W * H * 4 { return false; }
    for id in [FIRE_ID, ASH_ID, COOLED_STONE_ID] {
        let idu = id as usize;
        let ox = idu % 16 * 28;
        let oy = idu / 16 * 28;
        for ay in 0..28usize {
            for ax in 0..28usize {
                let x = ax.saturating_sub(2).min(23);
                let y = ay.saturating_sub(2).min(23);
                let grain = ((x * 73 + y * 139 + x * y * 17) % 23) as u8;
                let pixel = match id {
                    FIRE_ID if (x * 7 + y * 3 + y * y) % 19 < 5 => [238, 98 + grain, 26, 255],
                    FIRE_ID if (x * 11 + y * 13) % 31 < 4 => [245, 176 + grain, 62, 255],
                    FIRE_ID => [61 + grain, 32 + grain / 2, 37, 255],
                    ASH_ID => [39 + grain, 35 + grain, 44 + grain, 255],
                    _ if (x * 3 + y * 2 + x / 3) % 17 < 2 => [41, 46, 61, 255],
                    _ => [74 + grain, 81 + grain, 96 + grain, 255],
                };
                let offset = ((oy + ay) * W + ox + ax) * 4;
                rgba[offset..offset + 4].copy_from_slice(&pixel);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composed_slots_and_gutters_are_distinct_and_opaque() {
        let mut pixels = vec![0; 448 * 420 * 4];
        assert!(compose(&mut pixels));
        let origin = |id: usize| (id % 16 * 28, id / 16 * 28);
        let rgba = |x: usize, y: usize| {
            let o = (y * 448 + x) * 4;
            [pixels[o], pixels[o + 1], pixels[o + 2], pixels[o + 3]]
        };
        let (x, y) = origin(FIRE_ID as usize);
        assert_eq!(rgba(x, y), rgba(x + 2, y + 2));
        assert_eq!(rgba(x + 27, y + 27), rgba(x + 25, y + 25));
        let (a, b) = origin(ASH_ID as usize);
        assert_ne!(rgba(x, y), rgba(a, b));
        assert_eq!(rgba(a, b)[3], 255);
        let (a, b) = origin(40);
        assert_eq!(rgba(a, b), [0; 4]);
    }

    #[test]
    fn actual_regional_flow_changes_only_the_wet_receiving_tile_in_control_pair() {
        use demiurge_core::{
            surface_dynamics::Weather,
            surface_region::SurfaceInput,
            surface_registry::{RegionalTileSample, SurfaceRegistry},
            terrain_edits::TerrainEdits,
        };

        let seed = 1;
        let mut terrain = TerrainEdits::new(seed);
        for y in 0..32 { terrain.paint((0..64).map(|x| (x, y)), Biome::Sand).unwrap(); }
        let mut registry = SurfaceRegistry::new(seed);
        assert_eq!(registry.activate(&terrain, 0, 0), Ok(true));
        assert_eq!(registry.activate(&terrain, 32, 0), Ok(true));

        let ((sx, sy), (dx, dy)) = (1..31u16).find_map(|y| {
            [((31, y), (32, y)), ((32, y), (31, y))].into_iter().find(|&((sx, sy), (dx, dy))| {
                let lower = registry.tile(dx, dy).unwrap().elevation;
                registry.tile(sx, sy).unwrap().elevation > lower
                    && [(sx - 1, sy), (sx + 1, sy), (sx, sy - 1), (sx, sy + 1)].into_iter()
                        .filter(|&p| p != (dx, dy))
                        .all(|(x, y)| registry.tile(x, y).unwrap().elevation > lower)
            })
        }).expect("real downhill seam on the fixed seed");
        let control = (dx, if dy < 28 { dy + 3 } else { dy - 3 });
        let ids = |world: &SurfaceRegistry| {
            [(dx, dy), control].map(|(x, y)| match world.sample(x, y) {
                RegionalTileSample::Active { baseline, current } =>
                    visible_tile(baseline, current).unwrap_or_else(|| atlas_id(Biome::Sand)),
                other => panic!("region should be active: {other:?}"),
            })
        };
        assert_eq!(ids(&registry), [atlas_id(Biome::Sand); 2]);
        assert_eq!(registry.inject(sx, sy, SurfaceInput::Water, 64).unwrap().accepted, 64);
        let after_injection = registry.checkpoint();
        let mut reopened = SurfaceRegistry::from_checkpoint(&after_injection).unwrap();
        let step = registry.step(Weather::default()).unwrap();
        assert_eq!((step.cross_region_water, step.total.water_before, step.total.water_after), (32, 64, 64));
        assert_eq!(reopened.step(Weather::default()).unwrap(), step);
        assert_eq!(ids(&registry), [atlas_id(Biome::Shallows), atlas_id(Biome::Sand)]);
        assert_eq!(ids(&reopened), ids(&registry));
        assert_eq!(registry.checkpoint(), reopened.checkpoint());
    }

    #[test]
    fn visual_reaction_prefers_real_fluid_then_exposed_cooled_stone() {
        let before = SurfaceTile::default();
        let wet = SurfaceTile { water: 9, stone: 3, ..before };
        let dry = SurfaceTile { water: 0, ..wet };
        assert_eq!(visible_tile(&before, &before), None);
        assert_eq!(visible_tile(&before, &wet), Some(atlas_id(Biome::Shallows)));
        assert_eq!(visible_tile(&before, &dry), Some(COOLED_STONE_ID));
    }
}
