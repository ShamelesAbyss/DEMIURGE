//! Convert a changed local simulation cell to a real procedural atlas tile.
use demiurge_core::{biome_field::Biome, surface_dynamics::SurfaceTile};
use crate::{climate_view::atlas_id, terrain_atlas::{blend, field}};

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

fn exposed_ground(x: usize, y: usize, grain: u8, ash: bool) -> [u8; 4] {
    // Periodic multi-scale fields only run while the startup atlas is filled.
    // Keep cooled crust blue-slate and ash warmer and drier; neither borrows
    // the living hazard colors. Vary tone across flakes instead of flat fill.
    let broad = field(x, y, 8, if ash { 201 } else { 321 });
    let detail = field(x, y, 4, if ash { 263 } else { 347 });
    let variation = i32::from(grain) - 11;
    let color = if ash {
        let loam = blend([58, 54, 50], [125, 111, 91],
            (broad * 3 + detail * 2) / 5 + variation);
        let crease = (detail - broad).abs();
        if crease > 54 {
            blend(loam, [60, 49, 43], (crease - 53).min(75))
        } else {
            loam
        }
    } else {
        let depth = (broad * 2 + detail * 3) / 5;
        let band = match depth {
            0..=103 => 57,
            104..=133 => 91,
            134..=161 => 123,
            _ => 151,
        };
        let plate = blend([53, 67, 80], [130, 147, 156], band + variation / 2);
        // Deliberately broken hairline fissures, not a repeating full-width
        // diagonal. Each tuple is a native (x,y), with a one-pixel bevel below.
        let cracks = [(3,4),(4,5),(5,5),(6,6),(6,7),
                      (14,3),(15,3),(15,4),(16,5),(17,5),
                      (9,11),(9,12),(10,13),(11,13),(12,14),
                      (19,14),(20,15),(21,15),(22,16),(22,17),
                      (2,19),(3,19),(4,20),(4,21),(5,22),
                      (14,20),(15,20),(16,19),(17,19)];
        if cracks.contains(&(x,y)) {
            blend(plate, [46, 58, 69], 121)
        } else if y > 0 && cracks.contains(&(x,y-1)) {
            blend(plate, [133, 150, 155], 75)
        } else {
            plate
        }
    };
    [color[0], color[1], color[2], 255]
}

/// One native display path for direct material IDs, neighbouring shore cells
/// outside the viewport, and the subsequent per-cell art variants.
pub(crate) fn decorate_viewport(
    terrain: &demiurge_core::terrain_edits::TerrainEdits,
    viewport: crate::world_camera::WorldViewport,
    tiles: &mut [i16],
    overlay: impl Fn(u16, u16) -> Option<i16>,
) {
    let (x, y, cols, rows) = (viewport.offset_x, viewport.offset_y, viewport.cols, viewport.rows);
    for (i, slot) in tiles.iter_mut().enumerate() {
        let tx = x + (i % usize::from(cols)) as u16;
        let ty = y + (i / usize::from(cols)) as u16;
        if let Some(id) = overlay(tx, ty) { *slot = id; }
    }
    crate::shoreline_atlas::decorate(terrain.seed(), x, y, cols, rows, tiles, |tx, ty| {
        overlay(tx, ty).or_else(|| terrain.biome_at(tx, ty).map(atlas_id))
    });
    crate::terrain_atlas::apply_terrain_display_variants(terrain.seed(), x, y, cols, tiles);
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
                    _ => exposed_ground(x, y, grain, id == ASH_ID),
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
    fn ash_and_cool_crust_have_distinct_color_temperature_and_depth() {
        let mut a = vec![0x19; 448 * 420 * 4];
        let mut b = a.clone();
        assert!(compose(&mut a));
        assert!(compose(&mut b));
        assert_eq!(a, b);
        for (id, warm) in [(ASH_ID, true),(COOLED_STONE_ID,false)] {
            let ox = id as usize % 16 * 28;
            let oy = id as usize / 16 * 28;
            let mut values = [false; 256];
            for y in 0..28 {
                for x in 0..28 {
                    let p = ((oy + y) * 448 + ox + x) * 4;
                    let q = ((oy + y.clamp(2,25)) * 448 + ox + x.clamp(2,25)) * 4;
                    assert_eq!(&a[p..p+4], &a[q..q+4]);
                    assert_eq!(a[p+3], 255);
                    assert_eq!(a[p] >= a[p+2], warm);
                    values[a[p] as usize] = true;
                }
            }
            assert!(values.into_iter().filter(|&x| x).count() >= 24);
        }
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
