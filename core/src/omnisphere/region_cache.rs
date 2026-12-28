//! OMNISPHERE — Region residency cache & macro summaries for sparse worlds.
//!
//! Keeps hot `32×32` regions resident under a strict byte/count budget governed
//! by AEGIS while distantly archived regions retain exact macro summaries so
//! civilizations and ecosystems keep progressing without holding millions of tiles.

use std::collections::BTreeMap;

use crate::cosmogenesis::{BiomeKind, WorldGenSettings, sample_tile};

pub const REGION_SIDE: usize = 32;
pub const REGION_CELLS: usize = REGION_SIDE * REGION_SIDE;

/// Coordinates of a `32×32` region inside worlds up to `8192×8192` (`256×256` regions).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionCoord {
    pub rx: u16,
    pub ry: u16,
}

impl RegionCoord {
    #[inline]
    pub const fn from_tile(tx: u16, ty: u16) -> Self {
        Self {
            rx: tx / REGION_SIDE as u16,
            ry: ty / REGION_SIDE as u16,
        }
    }

    #[inline]
    pub const fn origin_tile(self) -> (u16, u16) {
        (self.rx * REGION_SIDE as u16, self.ry * REGION_SIDE as u16)
    }

    #[inline]
    pub const fn local_index(tx: u16, ty: u16) -> usize {
        (ty as usize % REGION_SIDE) * REGION_SIDE + (tx as usize % REGION_SIDE)
    }

    pub fn neighbors_4(self, regions_per_side: u16) -> [Option<Self>; 4] {
        [
            self.ry.checked_sub(1).map(|ry| Self { rx: self.rx, ry }),
            (self.rx + 1 < regions_per_side).then_some(Self { rx: self.rx + 1, ry: self.ry }),
            (self.ry + 1 < regions_per_side).then_some(Self { rx: self.rx, ry: self.ry + 1 }),
            self.rx.checked_sub(1).map(|rx| Self { rx, ry: self.ry }),
        ]
    }
}

/// Compact simulation state for one cell inside a resident `32×32` region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionCell {
    pub biome: BiomeKind,
    pub elevation: u8,
    pub moisture: u8,
    pub temperature: u8,
    pub water: u16,
    pub fire: u8,
    pub lava: u8,
    pub ash: u8,
    pub forage: u8,
    pub timber: u8,
    pub fertility: u8,
    pub magic: u8,
    pub modified: bool,
}

impl Default for RegionCell {
    fn default() -> Self {
        Self {
            biome: BiomeKind::Grassland,
            elevation: 120,
            moisture: 128,
            temperature: 128,
            water: 0,
            fire: 0,
            lava: 0,
            ash: 0,
            forage: 8,
            timber: 4,
            fertility: 128,
            magic: 0,
            modified: false,
        }
    }
}

impl RegionCell {
    pub fn approx_bytes() -> usize {
        core::mem::size_of::<Self>()
    }
}

/// Compact aggregate summary retained even when a region's cell buffer is evicted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegionMacroSummary {
    pub dominant_biome: u8,
    pub avg_elevation: u8,
    pub avg_moisture: u8,
    pub avg_temperature: u8,
    pub wildlife_count: u32,
    pub citizen_count: u32,
    pub settlement_count: u16,
    pub total_water: u32,
    pub active_fires: u16,
    pub modified_cells: u16,
    pub resource_stock: u32,
    pub magic_charge: u16,
    pub last_sim_tick: u64,
}

/// Full resident region data allocated lazily when near the camera or edited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidentRegion {
    pub coord: RegionCoord,
    pub cells: Box<[RegionCell; REGION_CELLS]>,
    pub summary: RegionMacroSummary,
    pub last_access_seq: u64,
    pub dirty: bool,
}

impl ResidentRegion {
    pub fn generate(settings: &WorldGenSettings, coord: RegionCoord, seq: u64) -> Self {
        let (ox, oy) = coord.origin_tile();
        let mut cells = Box::new([RegionCell::default(); REGION_CELLS]);
        let mut elev_sum: u32 = 0;
        let mut moist_sum: u32 = 0;
        let mut temp_sum: u32 = 0;
        let mut water_sum: u32 = 0;
        let mut biome_counts = [0u16; 16];

        for ly in 0..REGION_SIDE {
            let wy = oy + ly as u16;
            for lx in 0..REGION_SIDE {
                let wx = ox + lx as u16;
                let s = sample_tile(settings, wx, wy);
                let water = match s.biome {
                    BiomeKind::DeepOcean => 600,
                    BiomeKind::Shallows => 200,
                    BiomeKind::FrozenLake => 140,
                    _ if s.river_flow >= 120 => 100,
                    _ => 0,
                };
                let forage = match s.biome {
                    BiomeKind::FlowerMeadow => 24,
                    BiomeKind::Grassland => 16,
                    BiomeKind::TemperateForest | BiomeKind::DenseJungle => 14,
                    BiomeKind::Marshland => 12,
                    BiomeKind::AetherGrove => 20,
                    BiomeKind::Beach | BiomeKind::RockyFoothills => 5,
                    _ => 0,
                };
                let timber = match s.biome {
                    BiomeKind::DenseJungle => 18,
                    BiomeKind::TemperateForest => 14,
                    BiomeKind::AetherGrove => 12,
                    BiomeKind::Marshland => 6,
                    BiomeKind::Grassland | BiomeKind::FlowerMeadow => 2,
                    _ => 0,
                };
                let fertility = match s.biome {
                    BiomeKind::FlowerMeadow => 220,
                    BiomeKind::Grassland => 185,
                    BiomeKind::TemperateForest | BiomeKind::DenseJungle => 170,
                    BiomeKind::Marshland => 150,
                    BiomeKind::AetherGrove => 245,
                    BiomeKind::Desert | BiomeKind::VolcanicWasteland => 35,
                    BiomeKind::SnowPeak | BiomeKind::Mountain => 20,
                    _ => 80,
                };
                let lava = if s.biome == BiomeKind::VolcanicWasteland && s.prop_seed > 224 {
                    120
                } else {
                    0
                };
                let magic = if s.biome.is_magical() {
                    180
                } else {
                    0
                };
                let idx = ly * REGION_SIDE + lx;
                cells[idx] = RegionCell {
                    biome: s.biome,
                    elevation: s.elevation,
                    moisture: s.moisture,
                    temperature: s.temperature,
                    water,
                    fire: 0,
                    lava,
                    ash: 0,
                    forage,
                    timber,
                    fertility,
                    magic,
                    modified: false,
                };
                elev_sum += u32::from(s.elevation);
                moist_sum += u32::from(s.moisture);
                temp_sum += u32::from(s.temperature);
                water_sum += u32::from(water);
                biome_counts[s.biome as usize] += 1;
            }
        }

        let dominant = biome_counts
            .iter()
            .enumerate()
            .max_by_key(|&(_, c)| c)
            .map(|(i, _)| i as u8)
            .unwrap_or(3);

        let summary = RegionMacroSummary {
            dominant_biome: dominant,
            avg_elevation: (elev_sum / REGION_CELLS as u32) as u8,
            avg_moisture: (moist_sum / REGION_CELLS as u32) as u8,
            avg_temperature: (temp_sum / REGION_CELLS as u32) as u8,
            total_water: water_sum,
            ..RegionMacroSummary::default()
        };

        Self {
            coord,
            cells,
            summary,
            last_access_seq: seq,
            dirty: false,
        }
    }

    pub fn refresh_summary(&mut self, tick: u64) {
        let mut elev_sum: u32 = 0;
        let mut moist_sum: u32 = 0;
        let mut temp_sum: u32 = 0;
        let mut water_sum: u32 = 0;
        let mut fires: u16 = 0;
        let mut modified: u16 = 0;
        let mut resource_stock: u32 = 0;
        let mut magic_charge: u32 = 0;
        let mut biome_counts = [0u16; 16];

        for c in self.cells.iter() {
            elev_sum += u32::from(c.elevation);
            moist_sum += u32::from(c.moisture);
            temp_sum += u32::from(c.temperature);
            water_sum += u32::from(c.water);
            if c.fire > 0 {
                fires = fires.saturating_add(1);
            }
            if c.modified {
                modified = modified.saturating_add(1);
            }
            resource_stock = resource_stock.saturating_add(u32::from(c.forage) + u32::from(c.timber));
            magic_charge = magic_charge.saturating_add(u32::from(c.magic));
            biome_counts[c.biome as usize] += 1;
        }
        let dominant = biome_counts
            .iter()
            .enumerate()
            .max_by_key(|&(_, c)| c)
            .map(|(i, _)| i as u8)
            .unwrap_or(self.summary.dominant_biome);
        self.summary.dominant_biome = dominant;
        self.summary.avg_elevation = (elev_sum / REGION_CELLS as u32) as u8;
        self.summary.avg_moisture = (moist_sum / REGION_CELLS as u32) as u8;
        self.summary.avg_temperature = (temp_sum / REGION_CELLS as u32) as u8;
        self.summary.total_water = water_sum;
        self.summary.active_fires = fires;
        self.summary.modified_cells = modified;
        self.summary.resource_stock = resource_stock;
        self.summary.magic_charge = (magic_charge / 16).min(u32::from(u16::MAX)) as u16;
        self.summary.last_sim_tick = tick;
    }

    pub fn approx_bytes(&self) -> usize {
        core::mem::size_of::<Self>() + REGION_CELLS * RegionCell::approx_bytes()
    }
}

/// Bounded LRU residency cache for `ResidentRegion` instances.
/// Clean evicted regions regenerate deterministically; dirty regions are stashed
/// in `archived_dirty` (or persisted to DME5 chunk store) so player edits never vanish.
pub struct RegionCache {
    max_resident: usize,
    access_seq: u64,
    resident: BTreeMap<RegionCoord, ResidentRegion>,
    pub summaries: BTreeMap<RegionCoord, RegionMacroSummary>,
    pub archived_dirty: BTreeMap<RegionCoord, Vec<u8>>,
    pub evictions: u64,
    pub hits: u64,
    pub misses: u64,
}

impl RegionCache {
    pub fn new(max_resident: usize) -> Self {
        Self {
            max_resident: max_resident.max(4),
            access_seq: 0,
            resident: BTreeMap::new(),
            summaries: BTreeMap::new(),
            archived_dirty: BTreeMap::new(),
            evictions: 0,
            hits: 0,
            misses: 0,
        }
    }

    pub fn max_resident(&self) -> usize {
        self.max_resident
    }

    pub fn set_max_resident(&mut self, max_resident: usize) {
        self.max_resident = max_resident.max(4);
    }

    pub fn resident_len(&self) -> usize {
        self.resident.len()
    }

    pub fn tracked_bytes(&self) -> usize {
        let res: usize = self.resident.values().map(ResidentRegion::approx_bytes).sum();
        let arch: usize = self.archived_dirty.values().map(Vec::len).sum();
        let sum = self.summaries.len() * core::mem::size_of::<(RegionCoord, RegionMacroSummary)>();
        res + arch + sum
    }

    pub fn resident_coords(&self) -> impl Iterator<Item = &RegionCoord> {
        self.resident.keys()
    }

    pub fn get(&self, coord: RegionCoord) -> Option<&ResidentRegion> {
        self.resident.get(&coord)
    }

    pub fn get_mut_if_resident(&mut self, coord: RegionCoord) -> Option<&mut ResidentRegion> {
        self.access_seq = self.access_seq.wrapping_add(1);
        let seq = self.access_seq;
        if let Some(r) = self.resident.get_mut(&coord) {
            r.last_access_seq = seq;
            self.hits = self.hits.saturating_add(1);
            Some(r)
        } else {
            None
        }
    }

    pub fn iter_resident_mut(&mut self) -> impl Iterator<Item = (&RegionCoord, &mut ResidentRegion)> {
        self.resident.iter_mut()
    }

    pub fn iter_resident(&self) -> impl Iterator<Item = (&RegionCoord, &ResidentRegion)> {
        self.resident.iter()
    }

    pub fn insert_loaded(&mut self, mut region: ResidentRegion) {
        self.access_seq = self.access_seq.wrapping_add(1);
        region.last_access_seq = self.access_seq;
        let coord = region.coord;
        self.summaries.insert(coord, region.summary);
        self.resident.insert(coord, region);
        self.evict_excess_except(Some(coord));
    }

    pub fn ensure_resident(
        &mut self,
        settings: &WorldGenSettings,
        coord: RegionCoord,
    ) -> &mut ResidentRegion {
        self.access_seq = self.access_seq.wrapping_add(1);
        let seq = self.access_seq;
        if self.resident.contains_key(&coord) {
            self.hits = self.hits.saturating_add(1);
            let r = self.resident.get_mut(&coord).unwrap();
            r.last_access_seq = seq;
            return r;
        }
        self.misses = self.misses.saturating_add(1);
        self.evict_excess_except(Some(coord));
        let region = if let Some(raw) = self.archived_dirty.remove(&coord) {
            crate::omnisphere::persistence::decode_region_chunk(&raw)
                .unwrap_or_else(|_| ResidentRegion::generate(settings, coord, seq))
        } else {
            ResidentRegion::generate(settings, coord, seq)
        };
        self.summaries.insert(coord, region.summary);
        self.resident.insert(coord, region);
        let r = self.resident.get_mut(&coord).unwrap();
        r.last_access_seq = seq;
        r
    }

    pub fn evict_excess_except(&mut self, protect: Option<RegionCoord>) {
        while self.resident.len() >= self.max_resident {
            let victim = self
                .resident
                .iter()
                .filter(|(c, _)| Some(**c) != protect)
                .min_by_key(|(_, r)| (u8::from(r.dirty), r.last_access_seq))
                .map(|(c, _)| *c);
            let Some(vc) = victim else { break };
            if let Some(removed) = self.resident.remove(&vc) {
                self.summaries.insert(vc, removed.summary);
                if removed.dirty {
                    if let Ok(encoded) = crate::omnisphere::persistence::encode_region_chunk(&removed) {
                        self.archived_dirty.insert(vc, encoded);
                    }
                }
                self.evictions = self.evictions.saturating_add(1);
            }
        }
    }
}
