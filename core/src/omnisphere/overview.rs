//! Immutable procedural baseline memo for one aligned overview grid. Explicitly
//! outside residency, authoring, saves, and all simulation reads.

use std::sync::MutexGuard;

use crate::cosmogenesis::WorldGenSettings;

use super::{OmnisphereWorld, RegionCell, StoredCell};

const MAX_AXIS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grid {
    origin: [usize; 2],
    cols: usize,
    rows: usize,
    stride: usize,
}

impl Grid {
    fn point(self, col: usize, row: usize) -> (u16, u16) {
        (
            (self.origin[0] + col * self.stride + self.stride / 2) as u16,
            (self.origin[1] + row * self.stride + self.stride / 2) as u16,
        )
    }
}

#[derive(Default)]
pub(super) struct BaselineGrid {
    settings: Option<WorldGenSettings>,
    layout: Option<Grid>,
    slots: Vec<Option<RegionCell>>,
    #[cfg(test)]
    generated: usize,
}

/// Scope one overview frame, avoiding a per-cell lock. Stored authoritative
/// state always wins, even over a warm baseline. Contention or poisoned caches
/// are harmless: callers can use the uncached world sampler.
pub struct OverviewSampler<'a> {
    world: &'a OmnisphereWorld,
    grid: Grid,
    cache: MutexGuard<'a, BaselineGrid>,
}

impl OmnisphereWorld {
    pub fn overview_sampler(
        &self, origin: [usize; 2], cols: usize, rows: usize, stride: usize,
    ) -> Option<OverviewSampler<'_>> {
        if !(1..=MAX_AXIS).contains(&cols)
            || !(1..=MAX_AXIS).contains(&rows)
            || stride < 2
            || !stride.is_power_of_two()
        {
            return None;
        }
        for (start, len) in origin.into_iter().zip([cols, rows]) {
            let last = start.checked_add((len - 1).checked_mul(stride)?)?.checked_add(stride / 2)?;
            if last >= usize::from(self.side()) {
                return None;
            }
        }
        let grid = Grid { origin, cols, rows, stride };
        let mut cache = self.overview_baseline.try_lock().ok()?;
        if cache.settings.as_ref() != Some(&self.settings) || cache.layout != Some(grid) {
            if cache.settings.as_ref() != Some(&self.settings) {
                cache.settings = Some(self.settings.clone());
            }
            cache.layout = Some(grid);
            cache.slots.clear();
            cache.slots.resize(cols * rows, None);
        }
        Some(OverviewSampler { world: self, grid, cache })
    }
}

impl OverviewSampler<'_> {
    pub fn sample(&mut self, col: usize, row: usize) -> Option<RegionCell> {
        if col >= self.grid.cols || row >= self.grid.rows {
            return None;
        }
        let (x, y) = self.grid.point(col, row);
        match self.world.stored_cell(x, y) {
            StoredCell::Authoritative(value) => value,
            StoredCell::Pristine => {
                let i = row * self.grid.cols + col;
                if let Some(cell) = self.cache.slots[i] {
                    return Some(cell);
                }
                let cell = self.world.baseline_cell(x, y);
                self.cache.slots[i] = Some(cell);
                #[cfg(test)]
                { self.cache.generated += 1; }
                Some(cell)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omnisphere::region_cache::RegionCoord;

    #[test]
    fn warm_baselines_yield_to_resident_and_archived_cells_without_touching_lru() {
        let mut world = OmnisphereWorld::new(WorldGenSettings::default(), 4);
        let (x, y) = (37, 37);
        let pristine = world.sample_or_cached(x, y).unwrap();
        let mut sampler = world.overview_sampler([36, 36], 2, 2, 2).unwrap();
        assert_eq!(sampler.sample(0, 0), Some(pristine));
        assert_eq!(sampler.sample(0, 0), Some(pristine));
        assert_eq!(sampler.cache.generated, 1);
        drop(sampler);

        let edited = world.cell_mut(x, y).unwrap();
        edited.water = 722;
        edited.magic = 94;
        let edited = *edited;
        let origin = RegionCoord::from_tile(x, y);
        let before = world.cache.get(origin).unwrap().last_access_seq;
        let saved = world.export_dme5(vec![], vec![]).unwrap();
        let mut sampler = world.overview_sampler([36, 36], 2, 2, 2).unwrap();
        assert_eq!(sampler.sample(0, 0), Some(edited));
        assert_eq!(sampler.cache.generated, 1);
        drop(sampler);
        assert_eq!(world.cache.get(origin).unwrap().last_access_seq, before);
        assert_eq!(world.export_dme5(vec![], vec![]).unwrap(), saved);

        // All are distinct dirty chunks, so the first edit is evicted by LRU.
        for tx in [65, 97, 129, 161] {
            world.cell_mut(tx, y).unwrap().magic = 55;
        }
        assert!(world.cache.get(origin).is_none());
        assert!(world.cache.archived_dirty.contains_key(&origin));
        let count = world.cache.resident_len();
        let saved = world.export_dme5(vec![], vec![]).unwrap();
        let mut sampler = world.overview_sampler([36, 36], 2, 2, 2).unwrap();
        assert_eq!(sampler.sample(0, 0), Some(edited));
        assert_eq!(sampler.cache.generated, 1);
        drop(sampler);
        assert_eq!(world.cache.resident_len(), count);
        assert_eq!(world.export_dme5(vec![], vec![]).unwrap(), saved);
    }

    #[test]
    fn grid_validates_bounds_and_invalidates_on_exact_settings_changes() {
        let mut world = OmnisphereWorld::new(WorldGenSettings::default(), 4);
        assert!(world.overview_sampler([usize::MAX, 0], 2, 2, 2).is_none());
        assert!(world.overview_sampler([0, 0], 129, 2, 2).is_none());
        assert!(world.overview_sampler([0, 0], 2, 2, 1).is_none());
        let mut frame = world.overview_sampler([36, 36], 2, 2, 2).unwrap();
        assert_eq!(frame.sample(2, 0), None);
        assert!(frame.sample(0, 0).is_some());
        assert_eq!(frame.cache.generated, 1);
        // Renderer fallback refuses a recursive/concurrent acquisition rather
        // than blocking or sharing mutable baseline buffers.
        assert!(world.overview_sampler([36, 36], 2, 2, 2).is_none());
        drop(frame);

        let old_hash = world.settings.settings_hash();
        world.settings.name.push('!');
        assert_eq!(world.settings.settings_hash(), old_hash);
        let mut frame = world.overview_sampler([36, 36], 2, 2, 2).unwrap();
        assert_eq!(frame.sample(0, 0), world.sample_or_cached(37, 37));
        assert_eq!(frame.cache.generated, 2, "exact settings, not only settings_hash");
        drop(frame);

        world.settings.seed += 1;
        let mut frame = world.overview_sampler([36, 36], 2, 2, 2).unwrap();
        assert_eq!(frame.sample(0, 0), world.sample_or_cached(37, 37));
        assert_eq!(frame.cache.generated, 3);
    }
}
