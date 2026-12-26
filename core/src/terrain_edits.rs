//! Bounded, authoritative biome edits over an immutable seeded climate field.
use crate::biome_field::{self, Biome, MAX_COORD};
use std::collections::{BTreeSet, BTreeMap};

#[path = "terrain_edit_snapshot.rs"]
pub(crate) mod terrain_edit_snapshot;
pub use terrain_edit_snapshot::{MAX_TERRAIN_EDIT_SNAPSHOT_BYTES, TerrainEditSnapshotError};

pub const MAX_BRUSH_TILES: usize = 625;
pub const MAX_EDITED_TILES: usize = 16_384;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum EditError {
    OutOfBounds,
    BrushTooLarge,
    WorldEditBudget,
    RevisionExhausted,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct EditReceipt {
    pub changed: usize,
    pub revision: u64,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TerrainEdits {
    seed: u64,
    revision: u64,
    overlay: BTreeMap<(u16, u16), Biome>,
    budget: usize,
}

impl TerrainEdits {
    pub fn new(seed: u64) -> Self {
        Self { seed, revision: 0, overlay: BTreeMap::new(), budget: MAX_EDITED_TILES }
    }

    pub fn seed(&self) -> u64 { self.seed }
    pub fn revision(&self) -> u64 { self.revision }
    pub fn edit_count(&self) -> usize { self.overlay.len() }

    pub fn biome_at(&self, x: u16, y: u16) -> Option<Biome> {
        self.overlay.get(&(x, y)).copied().or_else(|| {
            biome_field::sample(self.seed, x, y).map(|sample| sample.biome)
        })
    }

    /// Paint atomic stroke with a bounded number of submitted coordinates.
    /// Duplicate hits count once, and painting the base biome removes the override.
    pub fn paint(
        &mut self, cells: impl IntoIterator<Item = (u16, u16)>, biome: Biome,
    ) -> Result<EditReceipt, EditError> {
        let mut unique = BTreeSet::new();
        for (i, key @ (x, y)) in cells.into_iter().enumerate() {
            if i >= MAX_BRUSH_TILES { return Err(EditError::BrushTooLarge); }
            if x > MAX_COORD || y > MAX_COORD { return Err(EditError::OutOfBounds); }
            unique.insert(key);
        }
        let mut size = self.overlay.len();
        let mut staged = Vec::with_capacity(unique.len());
        for key @ (x, y) in unique {
            let initial = biome_field::sample(self.seed, x, y).expect("checked coordinate").biome;
            let existing = self.overlay.get(&key).copied();
            let target = (initial != biome).then_some(biome);
            if existing == target { continue; }
            match (existing, target) {
                (None, Some(_)) => size += 1,
                (Some(_), None) => size -= 1,
                _ => {}
            }
            staged.push((key, target));
        }
        if size > self.budget { return Err(EditError::WorldEditBudget); }
        if staged.is_empty() {
            return Ok(EditReceipt { changed: 0, revision: self.revision });
        }
        let next = self.revision.checked_add(1).ok_or(EditError::RevisionExhausted)?;
        let changed = staged.len();
        for (key, target) in staged {
            if let Some(biome) = target {
                self.overlay.insert(key, biome);
            } else {
                self.overlay.remove(&key);
            }
        }
        self.revision = next;
        Ok(EditReceipt { changed, revision: next })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn different(b: Biome) -> Biome {
        if b == Biome::Lava { Biome::Grass } else { Biome::Lava }
    }

    #[test]
    fn deduplicates_noops_and_reverts_to_procedural_tile() {
        let mut e = TerrainEdits::new(4507);
        let base = e.biome_at(511, 511).unwrap();
        let painted = different(base);
        assert_eq!(e.paint([(511,511); 4], painted).unwrap(), EditReceipt {changed:1, revision:1});
        assert_eq!(e.biome_at(511,511), Some(painted));
        assert_eq!(e.paint([(511,511)], painted).unwrap(), EditReceipt {changed:0, revision:1});
        assert_eq!(e.paint([(511,511)], base).unwrap(), EditReceipt {changed:1, revision:2});
        assert_eq!(e.edit_count(), 0);
        assert_eq!(e.biome_at(511,511), Some(base));
    }

    #[test]
    fn invalid_stroke_never_partially_commits() {
        let mut e = TerrainEdits::new(0);
        let base = e.clone();
        assert_eq!(e.paint([(0,0),(512,0)], Biome::Lava), Err(EditError::OutOfBounds));
        assert_eq!(e.paint([(0,0); MAX_BRUSH_TILES+1], Biome::Lava), Err(EditError::BrushTooLarge));
        assert_eq!(e, base);
        assert_eq!(e.biome_at(512, 511), None);
    }

    #[test]
    fn edit_budget_enforced_without_partial_paint() {
        let mut e = TerrainEdits::new(4507);
        e.budget = 1;
        let targets = (0..512).filter(|&x| e.biome_at(x,0) != Some(Biome::Lava))
            .take(2).map(|x| (x,0)).collect::<Vec<_>>();
        assert_eq!(targets.len(), 2);
        let base = e.clone();
        assert_eq!(e.paint(targets, Biome::Lava), Err(EditError::WorldEditBudget));
        assert_eq!(e, base);
    }
}
