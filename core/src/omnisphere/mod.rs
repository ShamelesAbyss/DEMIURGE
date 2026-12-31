//! OMNISPHERE — Massive sparse persistent region-based worlds.
//!
//! Replaces the single 32×32 isolated laboratory model with seamless streaming
//! worlds from `256×256` (`Tiny`) up to `8192×8192` (`Titanic`, 65,536 regions)
//! backed by:
//! - Bounded LRU `RegionCache` (governed by `AEGIS` budgets).
//! - Deterministic cross-region water/fire/migration seam physics.
//! - Multi-resolution `CHRONOS` regional tick frequencies.
//! - Chunked `DME5` persistence with CRC-32 validation & lossless `DME1..DME4` migration.

mod inland_flow;
mod inland_fire;
mod overview;
pub use overview::OverviewSampler;
pub mod persistence;
pub mod region_cache;
pub mod seam_physics;

use crate::cosmogenesis::{BiomeKind, WorldGenSettings};
use crate::engine_bridge::{ChunkCoord, TitanheartRuntime, fnv1a_mix};
use persistence::{Dme5Bundle, PersistenceError, decode_dme5_bundle, encode_dme5_bundle, encode_region_chunk};
use region_cache::{REGION_SIDE, RegionCache, RegionCell, RegionCoord, RegionMacroSummary};
use seam_physics::step_cross_region_seams;

/// Sparse persistent world spanning `256×256` to `8192×8192` without dense allocation.
pub struct OmnisphereWorld {
    pub settings: WorldGenSettings,
    pub tick: u64,
    pub cache: RegionCache,
    pub seam_transfers: u64,
    last_inland_cascades: Vec<InlandCascade>,
    overview_baseline: std::sync::Mutex<overview::BaselineGrid>,
}

/// An accepted local downhill water transfer in the most recent inland tick.
/// Bounded presentation evidence, not a second simulation or save field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InlandCascade {
    pub from: (u16, u16),
    pub to: (u16, u16),
    pub amount: u16,
}

enum StoredCell {
    Authoritative(Option<RegionCell>),
    Pristine,
}

impl OmnisphereWorld {
    pub fn new(settings: WorldGenSettings, max_resident_regions: usize) -> Self {
        Self {
            settings: settings.sanitized(),
            tick: 0,
            cache: RegionCache::new(max_resident_regions),
            seam_transfers: 0,
            last_inland_cascades: Vec::new(),
            overview_baseline: std::sync::Mutex::default(),
        }
    }

    pub fn side(&self) -> u16 {
        self.settings.size.side()
    }

    pub fn regions_per_side(&self) -> u16 {
        self.settings.size.regions_per_side()
    }

    pub fn total_addressable_regions(&self) -> u32 {
        self.settings.size.total_regions()
    }

    pub fn in_bounds(&self, tx: u16, ty: u16) -> bool {
        tx < self.side() && ty < self.side()
    }

    /// Stream and keep hot the `radius`-region square around camera tile `(cx, cy)`.
    pub fn stream_around_camera(&mut self, cx: u16, cy: u16, radius: u16) -> usize {
        let max_r = self.regions_per_side().saturating_sub(1);
        let center = RegionCoord::from_tile(cx.min(self.side() - 1), cy.min(self.side() - 1));
        let min_rx = center.rx.saturating_sub(radius);
        let max_rx = center.rx.saturating_add(radius).min(max_r);
        let min_ry = center.ry.saturating_sub(radius);
        let max_ry = center.ry.saturating_add(radius).min(max_r);
        let mut touched = 0usize;
        for ry in min_ry..=max_ry {
            for rx in min_rx..=max_rx {
                let _ = self.cache.ensure_resident(&self.settings, RegionCoord { rx, ry });
                touched += 1;
            }
        }
        touched
    }

    pub fn sample_or_cached(&self, tx: u16, ty: u16) -> Option<RegionCell> {
        if !self.in_bounds(tx, ty) {
            return None;
        }
        match self.stored_cell(tx, ty) {
            StoredCell::Authoritative(cell) => cell,
            StoredCell::Pristine => Some(self.baseline_cell(tx, ty)),
        }
    }

    fn stored_cell(&self, tx: u16, ty: u16) -> StoredCell {
        let coord = RegionCoord::from_tile(tx, ty);
        let index = RegionCoord::local_index(tx, ty);
        if let Some(region) = self.cache.get(coord) {
            StoredCell::Authoritative(Some(region.cells[index]))
        } else if let Some(raw) = self.cache.archived_dirty.get(&coord) {
            StoredCell::Authoritative(persistence::archived_cell(raw, index))
        } else {
            StoredCell::Pristine
        }
    }

    fn baseline_cell(&self, tx: u16, ty: u16) -> RegionCell {
        let s = crate::cosmogenesis::sample_tile(&self.settings, tx, ty);
        RegionCell {
            biome: s.biome,
            elevation: s.elevation,
            moisture: s.moisture,
            temperature: s.temperature,
            water: match s.biome {
                BiomeKind::DeepOcean => 600,
                BiomeKind::Shallows => 200,
                _ if s.river_flow >= 120 => 100,
                _ => 0,
            },
            forage: 8,
            timber: if matches!(s.biome, BiomeKind::TemperateForest | BiomeKind::DenseJungle) {
                14
            } else {
                0
            },
            fertility: 128,
            ..RegionCell::default()
        }
    }

    pub fn cell_mut(&mut self, tx: u16, ty: u16) -> Option<&mut RegionCell> {
        if !self.in_bounds(tx, ty) {
            return None;
        }
        let coord = RegionCoord::from_tile(tx, ty);
        let idx = RegionCoord::local_index(tx, ty);
        let reg = self.cache.ensure_resident(&self.settings, coord);
        reg.dirty = true;
        reg.cells[idx].modified = true;
        Some(&mut reg.cells[idx])
    }

    pub fn region_summary(&self, coord: RegionCoord) -> Option<RegionMacroSummary> {
        self.cache.summaries.get(&coord).copied()
    }

    /// Advance local environmental physics inside hot regions plus cross-region seams.
    /// Distant non-resident regions advance cheaply via their macro summary.
    pub fn step_tick(&mut self, engine: Option<&mut TitanheartRuntime>) -> u64 {
        self.step_tick_mode(engine, false)
    }

    /// Advance Living Kingdoms with conservative interior and seam water flow.
    /// Historical callers retain their prior present and save semantics.
    pub fn step_tick_with_inland_flow(&mut self, engine: Option<&mut TitanheartRuntime>) -> u64 {
        self.step_tick_mode(engine, true)
    }

    /// Recent accepted steep transfers; empty before any inland tick, after a
    /// legacy tick, and after reopening a save.
    pub fn last_inland_cascades(&self) -> &[InlandCascade] {
        &self.last_inland_cascades
    }

    fn step_tick_mode(&mut self, engine: Option<&mut TitanheartRuntime>, inland: bool) -> u64 {
        self.last_inland_cascades.clear();
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let max_r = self.regions_per_side();

        // Update fire, ash, and vegetation on resident terrain.
        let coords: Vec<RegionCoord> = self.cache.resident_coords().copied().collect();
        let mut active_updates: u64 = 0;
        for coord in &coords {
            if let Some(reg) = self.cache.get_mut_if_resident(*coord) {
                for i in 0..REGION_SIDE * REGION_SIDE {
                    let c = &mut reg.cells[i];
                    if c.fire > 0 {
                        if c.water > 12 {
                            c.fire = 0;
                            c.water = c.water.saturating_sub(8);
                        } else {
                            c.fire = c.fire.saturating_sub(2);
                            if c.timber > 0 {
                                c.timber = c.timber.saturating_sub(1);
                                c.ash = c.ash.saturating_add(4);
                            }
                            if c.fire == 0 && c.forage > 0 {
                                c.forage = c.forage.saturating_sub(2);
                            }
                        }
                        c.modified = true;
                        reg.dirty = true;
                        active_updates += 1;
                    } else if tick % 12 == 0 && c.water > 0 && c.water <= 24 && c.timber > 0 && c.forage < 24 {
                        c.forage = c.forage.saturating_add(1);
                        c.modified = true;
                        reg.dirty = true;
                        active_updates += 1;
                    }
                }
                if !inland {
                    reg.refresh_summary(tick);
                    let summary = reg.summary;
                    self.cache.summaries.insert(*coord, summary);
                }
            }
        }

        let seams = if inland {
            let flux = inland_flow::step(&mut self.cache, &self.settings, tick, &mut self.last_inland_cascades);
            let fire = inland_fire::step(&mut self.cache, tick);
            active_updates += flux.transfers - flux.seam_transfers + fire.interior;
            for coord in &coords {
                if let Some(region) = self.cache.get_mut_if_resident(*coord) {
                    region.refresh_summary(tick);
                    let summary = region.summary;
                    self.cache.summaries.insert(*coord, summary);
                }
            }
            flux.seam_transfers + fire.seams
        } else {
            step_cross_region_seams(&mut self.cache, max_r)
        };
        self.seam_transfers = self.seam_transfers.saturating_add(seams);

        // Optional CHRONOS multi-resolution tick sync
        if let Some(rt) = engine {
            for coord in coords.iter().take(16) {
                let _ = rt.chronos.world.ensure_region(ChunkCoord {
                    x: i32::from(coord.rx),
                    y: i32::from(coord.ry),
                });
            }
            let _ = rt.chronos.step_deterministic(rt.executor.as_mut());
        }

        active_updates + seams
    }

    /// Encode all dirty/archived chunks into a portable, CRC-checked `DME5` bundle.
    pub fn export_dme5(
        &self,
        embedded_civ_dme4: Vec<u8>,
        neural_brain_blob: Vec<u8>,
    ) -> Result<Vec<u8>, PersistenceError> {
        let mut chunks = self.cache.archived_dirty.clone();
        for (coord, reg) in self.cache.iter_resident() {
            if reg.dirty {
                chunks.insert(*coord, encode_region_chunk(reg)?);
            }
        }
        encode_dme5_bundle(&Dme5Bundle {
            settings: self.settings.clone(),
            tick: self.tick,
            chunks,
            embedded_civ_dme4,
            neural_brain_blob,
        })
    }

    /// Restore an `OmnisphereWorld` from a `DME5` bundle; rejects corruption.
    pub fn import_dme5(
        bytes: &[u8],
        max_resident: usize,
    ) -> Result<(Self, Vec<u8>, Vec<u8>), PersistenceError> {
        let bundle = decode_dme5_bundle(bytes)?;
        let mut world = Self::new(bundle.settings, max_resident);
        world.tick = bundle.tick;
        for (coord, raw) in bundle.chunks {
            world.cache.archived_dirty.insert(coord, raw);
        }
        Ok((world, bundle.embedded_civ_dme4, bundle.neural_brain_blob))
    }

    /// Deterministic hash over settings, tick, and dirty/resident summary state.
    pub fn state_hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        fnv1a_mix(&mut h, &self.settings.settings_hash().to_le_bytes());
        fnv1a_mix(&mut h, &self.tick.to_le_bytes());
        for (coord, sum) in &self.cache.summaries {
            fnv1a_mix(&mut h, &coord.rx.to_le_bytes());
            fnv1a_mix(&mut h, &coord.ry.to_le_bytes());
            fnv1a_mix(&mut h, &sum.total_water.to_le_bytes());
            fnv1a_mix(&mut h, &sum.active_fires.to_le_bytes());
            fnv1a_mix(&mut h, &sum.modified_cells.to_le_bytes());
            fnv1a_mix(&mut h, &sum.resource_stock.to_le_bytes());
        }
        h
    }
}
