//! Narrow world-surface residency abstraction for single- and multi-region simulation.
//!
//! Aligns cleanly with Aliyah's `experiment/omnisphere-surface-registry` design:
//! civilizations NEVER simulate or harvest from unloaded regions.

use crate::{
    WADE_MAX,
    biome_field::Biome,
    surface_dynamics::SurfaceTile,
    surface_region::{REGION_SIDE, SurfaceRegion},
};

/// 32-aligned region origin coordinate `(origin_x, origin_y)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionCoord {
    pub x: u16,
    pub y: u16,
}

impl RegionCoord {
    pub const fn containing(tile_x: u16, tile_y: u16) -> Self {
        Self {
            x: (tile_x / REGION_SIDE) * REGION_SIDE,
            y: (tile_y / REGION_SIDE) * REGION_SIDE,
        }
    }

    pub const fn from_origin((x, y): (u16, u16)) -> Self {
        Self { x, y }
    }

    pub const fn to_origin(self) -> (u16, u16) {
        (self.x, self.y)
    }

    pub const fn contains(self, tile_x: u16, tile_y: u16) -> bool {
        tile_x >= self.x && tile_x < self.x + REGION_SIDE
            && tile_y >= self.y && tile_y < self.y + REGION_SIDE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileResidency {
    Loaded,
    Unloaded,
}

/// Authoritative read-only surface view consumed by `CivilizationState`.
/// Implementations must faithfully report `None` / `Unloaded` for tiles
/// outside resident regions.
pub trait WorldSurfaceAccess {
    fn world_seed(&self) -> u64;
    fn tick_count(&self) -> u64;
    fn is_loaded(&self, x: u16, y: u16) -> bool;
    fn live_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile>;
    fn baseline_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile>;
    fn baseline_biome(&self, x: u16, y: u16) -> Option<Biome>;
    fn loaded_regions(&self) -> Vec<RegionCoord>;

    fn residency(&self, x: u16, y: u16) -> TileResidency {
        if self.is_loaded(x, y) { TileResidency::Loaded } else { TileResidency::Unloaded }
    }

    fn is_terrain_walkable(&self, x: u16, y: u16) -> bool {
        self.live_tile(x, y).is_some_and(|t| {
            t.water <= u16::from(WADE_MAX) && t.lava == 0 && !t.burning
        })
    }

    fn is_tile_hot(&self, x: u16, y: u16) -> bool {
        self.live_tile(x, y).is_some_and(|t| t.burning || t.lava > 0)
    }

    fn has_adjacent_heat(&self, x: u16, y: u16) -> bool {
        [
            x.checked_sub(1).map(|nx| (nx, y)),
            x.checked_add(1).map(|nx| (nx, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            y.checked_add(1).map(|ny| (x, ny)),
        ]
        .into_iter()
        .flatten()
        .any(|(nx, ny)| {
            self.live_tile(nx, ny).is_some_and(|t| {
                t.water == 0 && (t.lava > 0 || (t.burning && t.fuel > 0))
            })
        })
    }
}

/// Adapts the existing single active 32×32 `SurfaceRegion` without copying.
pub struct SingleRegionSurface<'a> {
    seed: u64,
    region: &'a SurfaceRegion,
}

impl<'a> SingleRegionSurface<'a> {
    pub fn new(seed: u64, region: &'a SurfaceRegion) -> Self {
        Self { seed, region }
    }
}

impl WorldSurfaceAccess for SingleRegionSurface<'_> {
    fn world_seed(&self) -> u64 { self.seed }
    fn tick_count(&self) -> u64 { self.region.tick_count() }
    fn is_loaded(&self, x: u16, y: u16) -> bool { self.region.contains(x, y) }
    fn live_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> { self.region.tile(x, y) }
    fn baseline_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> { self.region.baseline_tile(x, y) }
    fn baseline_biome(&self, x: u16, y: u16) -> Option<Biome> { self.region.baseline_biome(x, y) }
    fn loaded_regions(&self) -> Vec<RegionCoord> {
        vec![RegionCoord::from_origin(self.region.origin())]
    }
}

/// Adapts a slice of resident `SurfaceRegion`s for multi-region civilizations
/// and the Grand Trials scaling harness. Unlisted regions report `Unloaded`.
pub struct MultiRegionSurface<'a> {
    seed: u64,
    tick: u64,
    regions: &'a [SurfaceRegion],
}

impl<'a> MultiRegionSurface<'a> {
    pub fn new(seed: u64, tick: u64, regions: &'a [SurfaceRegion]) -> Self {
        Self { seed, tick, regions }
    }

    fn find(&self, x: u16, y: u16) -> Option<&'a SurfaceRegion> {
        self.regions.iter().find(|r| r.contains(x, y))
    }
}

impl WorldSurfaceAccess for MultiRegionSurface<'_> {
    fn world_seed(&self) -> u64 { self.seed }
    fn tick_count(&self) -> u64 { self.tick }
    fn is_loaded(&self, x: u16, y: u16) -> bool { self.find(x, y).is_some() }
    fn live_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> { self.find(x, y)?.tile(x, y) }
    fn baseline_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> { self.find(x, y)?.baseline_tile(x, y) }
    fn baseline_biome(&self, x: u16, y: u16) -> Option<Biome> { self.find(x, y)?.baseline_biome(x, y) }
    fn loaded_regions(&self) -> Vec<RegionCoord> {
        self.regions.iter().map(|r| RegionCoord::from_origin(r.origin())).collect()
    }
}
