//! Converts a bounded view of the Rust climate into EIDOLITH atlas IDs.
use demiurge_core::biome_field::{self, Biome};

pub const MAX_VIEW_SIDE: u16 = 128;

pub fn atlas_id(biome: Biome) -> i16 {
    match biome {
        Biome::DeepOcean => 32,
        Biome::Shallows => 33,
        Biome::Sand => 34,
        Biome::Grass => 35,
        Biome::Forest => 36,
        Biome::Hills => 37,
        Biome::Mountain => 38,
        Biome::Snow => 39,
        Biome::Lava => 40,
    }
}

/// Copy a row-major viewport into a caller-owned buffer. The origin is a
/// world-space tile, so panning overlaps exactly without regenerating a world.
/// Reject invalid bounds without writing any part of the output.
pub fn project(
    seed: u64,
    x: u16,
    y: u16,
    cols: u16,
    rows: u16,
    out: &mut [i16],
) -> bool {
    if !(1..=MAX_VIEW_SIDE).contains(&cols)
        || !(1..=MAX_VIEW_SIDE).contains(&rows)
        || x.checked_add(cols - 1).is_none_or(|v| v > biome_field::MAX_COORD)
        || y.checked_add(rows - 1).is_none_or(|v| v > biome_field::MAX_COORD)
        || usize::from(cols) * usize::from(rows) != out.len()
    {
        return false;
    }
    for (index, slot) in out.iter_mut().enumerate() {
        let col = (index % usize::from(cols)) as u16;
        let row = (index / usize::from(cols)) as u16;
        *slot = atlas_id(biome_field::sample(seed, x + col, y + row).expect("validated window").biome);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_atlas::{compose_terrain_atlas, TERRAIN_ATLAS_FIRST_ID, TERRAIN_ATLAS_LAST_ID};

    #[test]
    fn overlapped_windows_agree_after_panning() {
        let mut before = [0; 64];
        let mut after = [0; 64];
        assert!(project(4507, 128, 173, 8, 8, &mut before));
        assert!(project(4507, 129, 175, 8, 8, &mut after));
        for row in 0..6 {
            assert_eq!(before[8 * (row + 2) + 1..8 * (row + 3)], after[8 * row..8 * row + 7]);
        }
    }

    #[test]
    fn out_of_bounds_does_not_poison_cached_tiles() {
        let mut out = [55; 4];
        assert!(!project(0, 511, 510, 2, 2, &mut out));
        assert!(!project(0, 0, 0, 0, 2, &mut out));
        assert!(!project(0, u16::MAX, 0, 2, 2, &mut out));
        assert_eq!(out, [55; 4]);
        assert!(project(0, 510, 510, 2, 2, &mut out));
    }

    #[test]
    fn every_projected_slot_has_opaque_procedural_pixel_data() {
        let mut atlas = vec![0; 448 * 420 * 4];
        assert!(compose_terrain_atlas(&mut atlas));
        let mut ids = [0; 128 * 128];
        for seed in 0..4 {
            assert!(project(seed, 128, 256, 128, 128, &mut ids));
            for id in ids {
                assert!((TERRAIN_ATLAS_FIRST_ID..=TERRAIN_ATLAS_LAST_ID).contains(&id));
                let id = usize::try_from(id).unwrap();
                let left = (id % 16) * 28 + 2;
                let top = (id / 16) * 28 + 2;
                assert_eq!(atlas[4 * (448 * top + left) + 3], 255);
            }
        }
    }
}
