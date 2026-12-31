#![forbid(unsafe_code)]
//! Authoritative deterministic terrain. Independent of Android UI and frame cadence.

pub mod anthropos;
pub mod asset_manifest;
pub mod backup_inspection;
pub mod biome_field;
pub mod biosphere;
pub mod brush_mask;
pub mod civilization;
pub mod civilization_snapshot;
pub mod cosmogenesis;
pub mod divinity;
pub mod engine_bridge;
pub mod euphonia;
pub mod lab_snapshot;
pub mod living_kingdoms;
pub mod omnisphere;
pub mod realm_habitat;
pub mod realm_seasons;
pub mod realm_wildlife_seed;
pub mod realm_wildlife_tools;
pub mod settlement;
pub mod settlement_snapshot;
pub mod sim_clock;
pub mod terrain_edits;
pub mod surface_dynamics;
pub mod surface_region;
pub mod wildlife_grid;
mod snapshot;
pub use snapshot::SnapshotError;

pub const WADE_MAX: u8 = 4;
pub const MAX_WATER: u8 = 120;
pub const ENGINE_REVISION: &str = "e35589df9d6f43b42ec987c7b088bde65bf0afd4";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub elevation: u8,
    pub water: u8,
    pub forage: u8,
}

impl Cell {
    pub fn wadeable(self) -> bool {
        self.water <= WADE_MAX
    }

    /// Host-assigned LUMEN atlas slots, not engine materials or raw water depths.
    pub fn depth_atlas_id(self) -> i16 {
        match self.water {
            0 => 16,
            1..=4 => 17,
            5..=16 => 18,
            17..=40 => 19,
            _ => 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    seed: u64,
    width: u16,
    height: u16,
    revision: u64,
    cells: Vec<Cell>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterEdit {
    pub before: u8,
    pub after: u8,
    pub revision: u64,
}

fn lattice(seed: u64, x: u16, y: u16) -> u16 {
    let mut a = seed ^ (u64::from(x) << 32) ^ u64::from(y);
    a = (a ^ (a >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    a = (a ^ (a >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((a ^ (a >> 31)) & 255) as u16
}

fn terrain(seed: u64, x: u16, y: u16) -> Cell {
    let (cx, cy, dx, dy) = (x / 8, y / 8, x % 8, y % 8);
    let sample = |i, j| lattice(seed, cx + i, cy + j);
    let top = sample(0, 0) * (8 - dx) + sample(1, 0) * dx;
    let bottom = sample(0, 1) * (8 - dx) + sample(1, 1) * dx;
    let elevation = ((top * (8 - dy) + bottom * dy) / 64) as u8;
    let water = 86u8.saturating_sub(elevation);
    let forage = if water <= WADE_MAX {
        (lattice(seed ^ 0x6c61_6e64, cx, cy) % 24 + 8) as u8
    } else {
        0
    };
    Cell { elevation, water, forage }
}

impl World {
    pub fn generate(seed: u64, width: u16, height: u16) -> Option<Self> {
        if !(1..=128).contains(&width) || !(1..=128).contains(&height) {
            return None;
        }
        let cells = (0..height)
            .flat_map(|y| (0..width).map(move |x| terrain(seed, x, y)))
            .collect();
        Some(Self { seed, width, height, revision: 0, cells })
    }

    fn index(&self, x: u16, y: u16) -> Option<usize> {
        (x < self.width && y < self.height)
            .then(|| usize::from(y) * usize::from(self.width) + usize::from(x))
    }

    pub fn cell(&self, x: u16, y: u16) -> Option<Cell> {
        Some(self.cells[self.index(x, y)?])
    }

    pub fn edit_water(&mut self, x: u16, y: u16, delta: i16) -> Option<WaterEdit> {
        let index = self.index(x, y)?;
        let before = self.cells[index].water;
        let after = (i32::from(before) + i32::from(delta)).clamp(0, i32::from(MAX_WATER)) as u8;
        if before != after {
            self.revision = self.revision.checked_add(1)?;
            self.cells[index].water = after;
        }
        Some(WaterEdit { before, after, revision: self.revision })
    }

    pub fn depth_atlas_ids(&self, output: &mut [i16]) -> bool {
        if self.cells.len() != output.len() {
            return false;
        }
        for (id, cell) in output.iter_mut().zip(&self.cells) {
            *id = cell.depth_atlas_id();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_is_seeded_bounded_and_repeatable() {
        for seed in 0..64 {
            let a = World::generate(seed, 48, 32).unwrap();
            assert_eq!(a, World::generate(seed, 48, 32).unwrap());
            assert_ne!(a.cells, World::generate(seed + 1, 48, 32).unwrap().cells);
            assert!(a.cells.iter().all(|c| c.water <= MAX_WATER));
        }
        assert!(World::generate(0, 0, 3).is_none());
        assert!(World::generate(0, 129, 64).is_none());
    }

    #[test]
    fn draining_one_unit_changes_passability_and_only_target_atlas_id() {
        let mut w = World::generate(4507, 48, 32).unwrap();
        let (x, y) = (16, 6);
        let initial = w.cell(x, y).unwrap();
        let target = w.index(x, y).unwrap();
        w.edit_water(x, y, 5 - i16::from(initial.water)).unwrap();
        let mut blocked = vec![0; 48 * 32];
        assert!(w.depth_atlas_ids(&mut blocked));
        assert_eq!(blocked[target], 18);
        assert!(!w.cell(x, y).unwrap().wadeable());
        let edit = w.edit_water(x, y, -1).unwrap();
        assert_eq!((edit.before, edit.after), (5, 4));
        assert!(w.cell(x, y).unwrap().wadeable());
        let mut drained = vec![0; blocked.len()];
        assert!(w.depth_atlas_ids(&mut drained));
        assert_eq!(drained[target], 17);
        assert_eq!(blocked.iter().zip(&drained).filter(|(a, b)| a != b).count(), 1);
    }

    #[test]
    fn saturated_noop_and_out_of_bounds_do_not_dirty_revision() {
        let mut w = World::generate(0, 4, 4).unwrap();
        assert_eq!(w.edit_water(0, 0, i16::MAX).unwrap().after, MAX_WATER);
        let copy = w.clone();
        assert_eq!(w.edit_water(0, 0, i16::MAX).unwrap().revision, copy.revision);
        assert!(w.edit_water(4, 0, 1).is_none());
        assert_eq!(w, copy);
        let mut short = [99; 2];
        assert!(!w.depth_atlas_ids(&mut short));
        assert_eq!(short, [99; 2]);
    }
}
