//! Opt-in active surface registry. No renderer, old-save replacement, or
//! second persistent cell authority. Existing closed labs do not use it.
use std::collections::BTreeMap;

use crate::{
    biome_field::MAX_COORD,
    brush_mask::{Brush, BrushMode, Tile},
    surface_dynamics::{SurfaceTick, SurfaceTile, Weather, step_topology_with_deltas},
    surface_region::{DrainReceipt, InjectionReceipt, REGION_SIDE, REGION_TILES, SurfaceInput, SurfaceRegion, SurfaceRegionState},
    terrain_edits::TerrainEdits,
};

/// Hard limit: 16 × 32 × 32 physical cells; no camera dependency, eviction,
/// retries that allocate, or full-world dense backing.
pub const MAX_ACTIVE_SURFACE_REGIONS: usize = 16;
/// Separate, hard-capped frozen page budget. Sparse by region, not per cell.
pub const MAX_DORMANT_SURFACE_REGIONS: usize = 32;
mod dormant;
pub use dormant::DORMANT_SURFACE_PAGE_BYTES;
type Point = (u16, u16);

/// Read-only state at a world cell. Sampling never loads or activates regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionalTileSample<'a> {
    Active {
        baseline: &'a SurfaceTile,
        current: &'a SurfaceTile,
    },
    Dormant,
    Inactive,
    OutOfWorld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryError {
    OutOfWorld,
    SeedMismatch,
    Capacity,
    DormantCapacity,
    DormantRequiresReload,
    InactiveCenter,
    TickExhausted,
    InvalidCheckpoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryTick {
    pub epoch: u64,
    pub regions_stepped: usize,
    pub total: SurfaceTick,
    /// Accepted, not proposed; subset of total movement across active seams.
    pub cross_region_water: u64,
    pub cross_region_lava: u64,
}

/// Accounting for a radius-one Rain tap. All amounts are exact integer water
/// units. Accepted cross-region amounts are a subset of accepted, not tick flow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegistryRain {
    pub requested: u32,
    pub outside_world: u32,
    pub accepted: u32,
    pub saturated: u32,
    pub inactive: u32,
    pub frozen: u32,
    pub cross_region_accepted: u32,
    pub changed_cells: u8,
}

/// Typed checkpoint, deliberately not a public wire or Android save format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceRegistryState {
    pub seed: u64,
    pub epoch: u64,
    /// Strict row-major origin order (top then left).
    pub regions: Vec<SurfaceRegionState>,
    /// Bounded OMDP pages, also in strict row-major origin order. The typed
    /// envelope is not wired to the active game's DME save format.
    pub dormant_pages: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceRegistry {
    seed: u64,
    epoch: u64,
    // Keys are (top, left), so lexicographic order is row-major.
    active: BTreeMap<Point, SurfaceRegion>,
    dormant: BTreeMap<Point, Vec<u8>>,
}

fn owner(x: u16, y: u16) -> Point {
    (y / REGION_SIDE * REGION_SIDE, x / REGION_SIDE * REGION_SIDE)
}

/// Reusable scratch for an explicit host lane. This is an optimization
/// only: it is neither part of a registry nor serialized into checkpoints.
#[derive(Default)]
pub struct RegistryWorkspace {
    origins: Vec<Point>,
    cells: Vec<TopologyCell>,
    neighbors: Vec<[Option<usize>; 4]>,
    tiles: Vec<SurfaceTile>,
    deltas: Vec<i32>,
    #[cfg(test)]
    rebuilds: usize,
}

struct TopologyCell {
    point: Point,
    owner: Point,
    local_index: usize,
}

impl RegistryWorkspace {
    fn refresh(&mut self, active: &BTreeMap<Point, SurfaceRegion>) {
        if self.origins.iter().copied().ne(active.keys().copied()) {
            self.origins.clear();
            self.origins.extend(active.keys().copied());
            self.cells.clear();
            let side = usize::from(REGION_SIDE);
            for &key in &self.origins {
                let (top, left) = key;
                for local_index in 0..REGION_TILES {
                    let y = top + (local_index / side) as u16;
                    let x = left + (local_index % side) as u16;
                    self.cells.push(TopologyCell { point: (y, x), owner: key, local_index });
                }
            }
            self.cells.sort_unstable_by_key(|cell| cell.point);
            let idx = |p| self.cells.binary_search_by_key(&p, |cell| cell.point).ok();
            self.neighbors.clear();
            self.neighbors.extend(self.cells.iter().map(|TopologyCell { point: (y,x), .. }| [
                y.checked_sub(1).and_then(|v| idx((v, *x))),
                x.checked_sub(1).and_then(|v| idx((*y, v))),
                x.checked_add(1).and_then(|v| idx((*y, v))),
                y.checked_add(1).and_then(|v| idx((v, *x))),
            ]));
            #[cfg(test)]
            { self.rebuilds = self.rebuilds.saturating_add(1); }
        }
        // Even with identical active origins, every value comes from the
        // live owner. A restore or a manual brush can change these values.
        self.tiles.clear();
        self.tiles.extend(self.cells.iter().map(|cell| {
            active.get(&cell.owner).expect("previously owned region").tiles()[cell.local_index]
        }));
    }
}

impl SurfaceRegistry {
    pub fn new(seed: u64) -> Self {
        Self { seed, epoch: 0, active: BTreeMap::new(), dormant: BTreeMap::new() }
    }

    pub fn seed(&self) -> u64 { self.seed }

    /// Borrow the painted baseline and authoritative current cell without
    /// creating another grid or changing checkpoint state.
    pub fn sample(&self, x: u16, y: u16) -> RegionalTileSample<'_> {
        if x > MAX_COORD || y > MAX_COORD {
            return RegionalTileSample::OutOfWorld;
        }
        let key = owner(x, y);
        if let Some(region) = self.active.get(&key) {
            if let (Some(baseline), Some(current)) =
                (region.baseline_tile(x, y), region.tile(x, y))
            {
                return RegionalTileSample::Active { baseline, current };
            }
        }
        if self.dormant.contains_key(&key) {
            RegionalTileSample::Dormant
        } else {
            RegionalTileSample::Inactive
        }
    }

    /// Explicit activation only. Duplicate activation is idempotent and
    /// cannot reset wet cells or local age even after a terrain repaint.
    pub fn activate(&mut self, terrain: &TerrainEdits, x: u16, y: u16) -> Result<bool, RegistryError> {
        if terrain.seed() != self.seed {
            return Err(RegistryError::SeedMismatch);
        }
        if x > MAX_COORD || y > MAX_COORD {
            return Err(RegistryError::OutOfWorld);
        }
        let k = owner(x, y);
        if self.active.contains_key(&k) {
            return Ok(false);
        }
        if self.dormant.contains_key(&k) {
            return Err(RegistryError::DormantRequiresReload);
        }
        if self.active.len() == MAX_ACTIVE_SURFACE_REGIONS {
            return Err(RegistryError::Capacity);
        }
        let region = SurfaceRegion::new(terrain, x, y).ok_or(RegistryError::OutOfWorld)?;
        self.active.insert(k, region);
        Ok(true)
    }

    /// Move a live patch into a single, bounded frozen page. A frozen patch
    /// has no live grid, does not tick and cannot accept ordinary edits.
    pub fn unload(&mut self, x: u16, y: u16) -> Result<bool, RegistryError> {
        if x > MAX_COORD || y > MAX_COORD { return Err(RegistryError::OutOfWorld); }
        let k = owner(x, y);
        let Some(region) = self.active.get(&k) else { return Ok(false) };
        if self.dormant.len() == MAX_DORMANT_SURFACE_REGIONS {
            return Err(RegistryError::DormantCapacity);
        }
        let page = dormant::encode(self.seed, self.epoch, &region.checkpoint());
        self.active.remove(&k);
        self.dormant.insert(k, page);
        Ok(true)
    }

    /// Reopen original painted baseline and frozen cells, without simulating
    /// elapsed dormant ticks or re-sampling current terrain paint.
    pub fn reload(&mut self, x: u16, y: u16) -> Result<bool, RegistryError> {
        if x > MAX_COORD || y > MAX_COORD { return Err(RegistryError::OutOfWorld); }
        let k = owner(x, y);
        let Some(page) = self.dormant.get(&k) else { return Ok(false) };
        if self.active.len() == MAX_ACTIVE_SURFACE_REGIONS {
            return Err(RegistryError::Capacity);
        }
        let region = dormant::decode(page, self.seed, self.epoch)?;
        if owner(region.origin().0, region.origin().1) != k || self.active.contains_key(&k) {
            return Err(RegistryError::InvalidCheckpoint);
        }
        self.dormant.remove(&k);
        self.active.insert(k, region);
        Ok(true)
    }

    pub fn tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        self.active.get(&owner(x, y))?.tile(x, y)
    }

    pub fn inject(&mut self, x: u16, y: u16, kind: SurfaceInput, amount: u16) -> Option<InjectionReceipt> {
        self.active.get_mut(&owner(x, y))?.inject(x, y, kind, amount)
    }

    /// Deposit into active tiles in the canonical five-cell brush. A center
    /// outside the world or any active region rejects the entire action.
    /// Requested units count all five nominal cells; clipped or unavailable
    /// portions never mutate state. No physics, clock, or activation occurs.
    pub fn rain(&mut self, x: u16, y: u16, amount: u16) -> Result<RegistryRain, RegistryError> {
        if x > MAX_COORD || y > MAX_COORD { return Err(RegistryError::OutOfWorld); }
        let center = owner(x, y);
        if !self.active.contains_key(&center) { return Err(RegistryError::InactiveCenter); }
        let brush = Brush::new(BrushMode::Circle, 1).expect("fixed valid radius");
        let units = u32::from(amount);
        let mut result = RegistryRain { requested: 5 * units, outside_world: 5 * units, ..RegistryRain::default() };
        for tile in brush.tiles(Tile { x, y }).expect("validated center") {
            let k = owner(tile.x, tile.y);
            result.outside_world -= units;
            match self.active.get_mut(&k) {
                Some(region) => {
                    let added = region.inject(tile.x, tile.y, SurfaceInput::Water, amount)
                        .expect("owner contains tile").accepted;
                    let accepted = u32::from(added);
                    result.accepted += accepted;
                    result.saturated += units - accepted;
                    result.changed_cells += u8::from(added != 0);
                    if k != center { result.cross_region_accepted += accepted; }
                }
                None if self.dormant.contains_key(&k) => result.frozen += units,
                None => result.inactive += units,
            }
        }
        debug_assert_eq!(result.requested, result.outside_world + result.accepted
                         + result.saturated + result.inactive + result.frozen);
        Ok(result)
    }

    /// Perform the published closed-lab Drain action for this active owner.
    /// Its radius-one brush deliberately does not cross a region boundary.
    /// The underlying region enforces the cap and tick-zero water floor.
    pub fn drain_local(&mut self, x: u16, y: u16) -> Result<DrainReceipt, RegistryError> {
        if x > MAX_COORD || y > MAX_COORD { return Err(RegistryError::OutOfWorld); }
        self.active.get_mut(&owner(x, y))
            .and_then(|region| region.drain(x, y))
            .ok_or(RegistryError::InactiveCenter)
    }

    pub fn checkpoint(&self) -> SurfaceRegistryState {
        SurfaceRegistryState {
            seed: self.seed,
            epoch: self.epoch,
            regions: self.active.values().map(SurfaceRegion::checkpoint).collect(),
            dormant_pages: self.dormant.values().cloned().collect(),
        }
    }

    /// Validate privately, then return an owned registry; no partially
    /// restored region can become visible. Existing single-region saves must
    /// be decoded by their original reader before explicit migration.
    pub fn from_checkpoint(saved: &SurfaceRegistryState) -> Result<Self, RegistryError> {
        if saved.regions.len() > MAX_ACTIVE_SURFACE_REGIONS {
            return Err(RegistryError::Capacity);
        }
        if saved.dormant_pages.len() > MAX_DORMANT_SURFACE_REGIONS {
            return Err(RegistryError::DormantCapacity);
        }
        let mut attempt = Self::new(saved.seed);
        attempt.epoch = saved.epoch;
        let mut prior = None;
        for state in &saved.regions {
            let key = (state.origin.1, state.origin.0);
            if prior.is_some_and(|p| p >= key) || state.ticks > saved.epoch {
                return Err(RegistryError::InvalidCheckpoint);
            }
            prior = Some(key);
            let region = SurfaceRegion::from_checkpoint(saved.seed, state)
                .ok_or(RegistryError::InvalidCheckpoint)?;
            attempt.active.insert(key, region);
        }
        let mut prior = None;
        for page in &saved.dormant_pages {
            let region = dormant::decode(page, saved.seed, saved.epoch)?;
            let (x, y) = region.origin();
            let key = owner(x, y);
            if prior.is_some_and(|p| p >= key) || attempt.active.contains_key(&key) {
                return Err(RegistryError::InvalidCheckpoint);
            }
            prior = Some(key);
            attempt.dormant.insert(key, page.clone());
        }
        Ok(attempt)
    }

    /// A shared snapshot governs internal and seam transfers together.
    /// Missing neighbors are closed; camera and renderer state are not inputs.
    pub fn step(&mut self, weather: Weather) -> Result<RegistryTick, RegistryError> {
        self.step_with_workspace(weather, &mut RegistryWorkspace::default())
    }

    /// Same deterministic tick with a reusable topology and tile copy.
    /// The dynamics kernel may still allocate its own per-step buffers.
    pub fn step_with_workspace(
        &mut self,
        weather: Weather,
        workspace: &mut RegistryWorkspace,
    ) -> Result<RegistryTick, RegistryError> {
        let epoch = self.epoch.checked_add(1).ok_or(RegistryError::TickExhausted)?;
        if self.active.values().any(|r| r.tick_count() == u64::MAX) {
            return Err(RegistryError::TickExhausted);
        }
        workspace.refresh(&self.active);
        let RegistryWorkspace { cells, neighbors, tiles, deltas, .. } = workspace;
        let (total, cross_region_water, cross_region_lava) =
            step_topology_with_deltas(tiles, weather, |i| neighbors[i], |a, b| cells[a].owner != cells[b].owner, deltas);
        for (cell, &tile) in cells.iter().zip(tiles.iter()) {
            self.active.get_mut(&cell.owner).expect("previously owned tile")
                .replace_tick_tile(cell.local_index, tile);
        }
        for region in self.active.values_mut() {
            region.advance_external_tick();
        }
        self.epoch = epoch;
        Ok(RegistryTick { epoch, regions_stepped: self.active.len(), total, cross_region_water, cross_region_lava })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{biome_field::Biome, surface_dynamics::{FLUID_CAPACITY, SurfaceGrid}};

    fn pair(seed: u64, reverse: bool, vertical: bool, sand: bool) -> SurfaceRegistry {
        let (width, height) = if vertical { (32, 64) } else { (64, 32) };
        let mut terrain = TerrainEdits::new(seed);
        if sand {
            // Real terrain painting before activation preserves pinned climate
            // elevation and starts with no pre-existing fluids.
            for y in 0..height {
                terrain.paint((0..width).map(|x| (x, y)), Biome::Sand).unwrap();
            }
        }
        let mut registry = SurfaceRegistry::new(seed);
        let mut order = [(0, 0), (width - 1, height - 1)];
        if reverse { order.reverse(); }
        for (x, y) in order {
            assert_eq!(registry.activate(&terrain, x, y), Ok(true));
        }
        registry
    }

    fn slope(registry: &SurfaceRegistry, vertical: bool) -> Option<(Point, Point)> {
        for lane in 1..31u16 {
            let (a, b) = if vertical { ((lane, 31), (lane, 32)) } else { ((31, lane), (32, lane)) };
            for ((sx, sy), (dx, dy)) in [(a, b), (b, a)] {
                let source = registry.tile(sx, sy).unwrap().elevation;
                let dest = registry.tile(dx, dy).unwrap().elevation;
                let every_other_higher = [(sx,sy-1), (sx-1,sy), (sx+1,sy), (sx,sy+1)]
                    .into_iter()
                    .filter(|&(x, y)| (x, y) != (dx, dy))
                    .all(|(x,y)| registry.tile(x,y).is_none_or(|t| t.elevation > dest));
                if source > dest && every_other_higher { return Some(((sx, sy), (dx, dy))); }
            }
        }
        None
    }

    #[test]
    fn actual_seeded_water_crosses_horizontal_and_vertical_seam_conservatively() {
        for vertical in [false, true] {
            let (mut r, source, dest) = (0..32).find_map(|seed| {
                let registry = pair(seed, false, vertical, true);
                slope(&registry, vertical).map(|(s, d)| (registry, s, d))
            }).expect("at least one seeded downhill seam in bounded search");
            let (sx,sy)=source; let (dx,dy)=dest;
            assert_eq!(r.inject(sx,sy,SurfaceInput::Water,64).unwrap().accepted,64);
            let before=r.checkpoint();
            let result=r.step(Weather::default()).unwrap();
            assert_eq!((result.epoch,result.regions_stepped,result.cross_region_water),(1,2,32));
            assert_eq!((result.total.water_before,result.total.water_after),(64,64));
            assert_eq!((r.tile(sx,sy).unwrap().water,r.tile(dx,dy).unwrap().water),(32,32));
            let mut reopened=SurfaceRegistry::from_checkpoint(&before).unwrap();
            assert_eq!(reopened.step(Weather::default()).unwrap(),result);
            assert_eq!(reopened.checkpoint(),r.checkpoint());
            let mut saved=SurfaceRegistry::from_checkpoint(&r.checkpoint()).unwrap();
            for _ in 0..12 {
                assert_eq!(saved.step(Weather::default()),r.step(Weather::default()));
            }
            assert_eq!(saved,r);
        }
    }

    #[test]
    fn read_only_sampler_preserves_baseline_and_frozen_page_across_real_seam() {
        let (mut registry, (sx, sy), (dx, dy)) = (0..32)
            .find_map(|seed| {
                let candidate = pair(seed, false, false, true);
                slope(&candidate, false).map(|(source, dest)| (candidate, source, dest))
            })
            .expect("seeded downhill terrain seam");
        registry.inject(sx, sy, SurfaceInput::Water, 64).unwrap();
        assert!(matches!(registry.sample(dx, dy), RegionalTileSample::Active { baseline, current }
            if baseline.water == 0 && current.water == 0));
        let step = registry.step(Weather::default()).unwrap();
        assert_eq!((step.cross_region_water, step.total.water_after), (32, 64));
        let live_checkpoint = registry.checkpoint();
        assert!(matches!(registry.sample(dx, dy), RegionalTileSample::Active { baseline, current }
            if baseline.water == 0 && current.water == 32));
        assert_eq!(registry.sample(128, 128), RegionalTileSample::Inactive);
        assert_eq!(registry.sample(MAX_COORD + 1, 0), RegionalTileSample::OutOfWorld);
        assert_eq!(registry.checkpoint(), live_checkpoint);
        assert_eq!(registry.unload(dx, dy), Ok(true));
        let frozen_checkpoint = registry.checkpoint();
        assert_eq!(registry.sample(dx, dy), RegionalTileSample::Dormant);
        assert_eq!(registry.checkpoint(), frozen_checkpoint);
        let mut reopened = SurfaceRegistry::from_checkpoint(&frozen_checkpoint).unwrap();
        assert_eq!(reopened.reload(dx, dy), Ok(true));
        assert_eq!(reopened.checkpoint(), live_checkpoint);
        assert!(matches!(reopened.sample(dx, dy), RegionalTileSample::Active { baseline, current }
            if baseline.water == 0 && current.water == 32));
    }

    #[test]
    fn shuffled_activation_matches_one_rectangular_existing_grid() {
        for vertical in [false,true] {
            let (w,h)=if vertical {(32,64)} else {(64,32)};
            let mut a=pair(92,false,vertical,false);
            let mut b=pair(92,true,vertical,false);
            for r in [&mut a,&mut b] {
                for y in 1..h {
                    r.inject(w/2,y,SurfaceInput::Lava,75).unwrap();
                    r.inject(w/2-1,y,SurfaceInput::Water,224).unwrap();
                }
            }
            let mut tiles=Vec::new();
            for y in 0..h { for x in 0..w { tiles.push(*a.tile(x,y).unwrap()); } }
            let mut control=SurfaceGrid::new(w,h,tiles).unwrap();
            for k in 0..24 {
                let weather=Weather {rain_per_tile:k%3, evaporation_per_tile:k%4};
                let tick=a.step(weather).unwrap();
                assert_eq!(tick,b.step(weather).unwrap());
                assert_eq!(tick.total,control.step(weather));
                for y in 0..h {for x in 0..w { assert_eq!(a.tile(x,y),control.tile(x,y)); }}
            }
            assert_eq!(a,b);
        }
    }

    #[test]
    fn seam_and_internal_offers_share_one_capacity_and_row_major_tie() {
        for reverse in [false,true] {
            let mut r=pair(92,reverse,false,true);
            // A bounded configured physics fixture: uniform elevation
            // except a wet low basin and two equally wet cardinal sources.
            for region in r.active.values_mut() {
                for i in 0..REGION_TILES {
                    region.replace_tick_tile(i,SurfaceTile{elevation:10,..SurfaceTile::default()});
                }
            }
            let dst=(32,12);
            r.active.get_mut(&owner(dst.0,dst.1)).unwrap().replace_tick_tile(12*32,
                SurfaceTile{elevation:0,water:FLUID_CAPACITY-1,..SurfaceTile::default()});
            // North has the earlier row-major offer; west crosses the seam.
            r.inject(32,11,SurfaceInput::Water,32).unwrap();
            r.inject(31,12,SurfaceInput::Water,32).unwrap();
            let t=r.step(Weather::default()).unwrap();
            assert_eq!((t.total.water_moved,t.cross_region_water),(1,0));
            assert_eq!((r.tile(32,11).unwrap().water,r.tile(31,12).unwrap().water),(31,32));
            assert_eq!(r.tile(32,12).unwrap().water,FLUID_CAPACITY);
            assert_eq!(t.total.water_before,t.total.water_after);
        }
    }

    #[test]
    fn bounds_idempotence_and_missing_neighbor_never_activate_implicitly() {
        let t=TerrainEdits::new(123);
        let mut r=SurfaceRegistry::new(123);
        assert_eq!(r.activate(&TerrainEdits::new(1),0,0),Err(RegistryError::SeedMismatch));
        assert_eq!(r.activate(&t,MAX_COORD+1,0),Err(RegistryError::OutOfWorld));
        for i in 0..MAX_ACTIVE_SURFACE_REGIONS {
            assert_eq!(r.activate(&t,(i as u16)*REGION_SIDE,0),Ok(true));
        }
        r.inject(31,31,SurfaceInput::Water,12).unwrap();
        assert_eq!(r.activate(&t,31,31),Ok(false));
        assert_eq!(r.inject(31,32,SurfaceInput::Water,12),None);
        let before=r.clone();
        assert_eq!(r.activate(&t,0,32),Err(RegistryError::Capacity));
        assert_eq!(r,before);
        assert_eq!(r.step(Weather::default()).unwrap().regions_stepped,MAX_ACTIVE_SURFACE_REGIONS);
        assert_eq!(r.tile(31,32),None);
    }

    #[test]
    fn restore_rejects_duplicates_reversed_and_future_age_and_terminal_tick_is_nonmutating() {
        let r=pair(123,false,false,false);
        let good=r.checkpoint();
        let mut bad=good.clone();
        bad.regions.swap(0,1);
        assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        bad=good.clone(); bad.regions[1]=bad.regions[0].clone();
        assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        bad=good.clone(); bad.regions[0].ticks=1;
        assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        bad=good; bad.epoch=u64::MAX;
        let mut restored=SurfaceRegistry::from_checkpoint(&bad).unwrap();
        let before=restored.clone();
        assert_eq!(restored.step(Weather::default()),Err(RegistryError::TickExhausted));
        assert_eq!(restored,before);
    }

    #[test]
    fn reusable_topology_matches_cold_steps_across_brushes_freeze_and_restore() {
        for &(seed, sparse, reverse) in &[(911, false, false), (4507, true, true), (9182, true, false)] {
            let mut hot = pair(seed, reverse, false, true);
            let mut terrain = TerrainEdits::new(seed);
            for y in 80..120 {
                terrain.paint((80..120).map(|x| (x,y)), Biome::Forest).unwrap();
            }
            if sparse { hot.activate(&terrain, 96, 96).unwrap(); }
            let mut reference = SurfaceRegistry::from_checkpoint(&hot.checkpoint()).unwrap();
            let mut work = RegistryWorkspace::default();
            for tick in 0u16..18 {
                for registry in [&mut hot, &mut reference] {
                    if tick == 4 { registry.unload(32,0).unwrap(); }
                    if tick == 9 { registry.reload(32,0).unwrap(); }
                    // Exact shared fluid/fire inputs. The sparse forest
                    // continues independently when a neighbour is frozen.
                    registry.rain(31,15,3).unwrap();
                    assert!(registry.inject(28,15, SurfaceInput::Lava,8).is_some());
                    if tick.is_multiple_of(3) { registry.drain_local(29,15).unwrap(); }
                    if sparse && tick == 0 {
                        assert_eq!(registry.inject(98,98, SurfaceInput::Ignite,1).unwrap().accepted,1);
                    }
                }
                if tick == 12 {
                    // The same layout can accompany a restored authority.
                    hot = SurfaceRegistry::from_checkpoint(&hot.checkpoint()).unwrap();
                }
                let weather = Weather { rain_per_tile:0, evaporation_per_tile:u16::from(tick % 2 != 0) };
                let expected = reference.step(weather).unwrap();
                assert_eq!(hot.step_with_workspace(weather,&mut work).unwrap(), expected);
                assert_eq!(hot.checkpoint(),reference.checkpoint());
                assert_eq!(work.rebuilds, if tick < 4 {1} else if tick < 9 {2} else {3});
            }
            // Changing only the seed/values can safely reuse the same layout.
            let mut reopened = pair(seed + 1, !reverse, false, true);
            if sparse { reopened.activate(&TerrainEdits::new(seed+1), 96,96).unwrap(); }
            let mut cold = reopened.clone();
            assert_eq!(reopened.step_with_workspace(Weather::default(),&mut work),cold.step(Weather::default()));
            assert_eq!(reopened, cold);
            assert_eq!(work.rebuilds, 3);
        }
    }
}

#[cfg(test)]
mod dormant_tests {
    use super::*;
    use crate::{biome_field::Biome, terrain_edits::terrain_edit_snapshot::crc32};

    #[test]
    fn unloaded_neighbor_freezes_and_rejoins_shared_hydrology() {
        let mut t = TerrainEdits::new(1);
        // Actual seeded terrain: choose a seam point whose unique downhill
        // minimum is across the seam, never synthetic native/app state.
        for y in 0..32 { t.paint((0..64).map(|x| (x, y)), Biome::Sand).unwrap(); }
        let mut r = SurfaceRegistry::new(1);
        r.activate(&t, 0, 0).unwrap();
        r.activate(&t, 32, 0).unwrap();
        let ((sx, sy), (dx, dy)) = (1..31u16).find_map(|y| {
            [((31, y), (32, y)), ((32, y), (31, y))].into_iter().find(|&((sx,sy),(dx,dy))| {
                let dst = r.tile(dx,dy).unwrap().elevation;
                r.tile(sx,sy).unwrap().elevation > dst && [(sx-1,sy),(sx+1,sy),(sx,sy-1),(sx,sy+1)].into_iter()
                    .filter(|&p| p != (dx,dy)).all(|(x,y)|r.tile(x,y).unwrap().elevation > dst)
            })
        }).expect("fixed seeded seam");
        let frozen = *r.tile(dx, dy).unwrap();
        r.inject(sx, sy, SurfaceInput::Water, 64).unwrap();
        assert_eq!(r.unload(dx, dy), Ok(true));
        assert_eq!(r.unload(dx, dy), Ok(false));
        assert_eq!(r.inject(dx, dy, SurfaceInput::Water, 23), None);
        // Paint after freeze is not a replacement baseline.
        t.paint([(dx, dy)], Biome::Forest).unwrap();
        assert_eq!(r.activate(&t, dx, dy), Err(RegistryError::DormantRequiresReload));
        for _ in 0..4 {
            let tick = r.step(Weather::default()).unwrap();
            assert_eq!((tick.regions_stepped, tick.cross_region_water), (1, 0));
            assert_eq!(tick.total.water_before, tick.total.water_after);
            assert_eq!(r.tile(dx, dy), None);
        }
        let saved = r.checkpoint();
        assert_eq!(saved.dormant_pages.len(), 1);
        assert_eq!(saved.dormant_pages[0].len(), DORMANT_SURFACE_PAGE_BYTES);
        let mut restored=SurfaceRegistry::from_checkpoint(&saved).unwrap();
        assert_eq!(restored.checkpoint(), saved);
        for lane in [&mut r, &mut restored] {
            assert_eq!(lane.reload(dx, dy), Ok(true));
            assert_eq!(lane.reload(dx, dy), Ok(false));
            assert_eq!(lane.tile(dx, dy), Some(&frozen));
            assert_eq!(lane.active[&owner(dx, dy)].tick_count(), 0);
            lane.inject(sx, sy, SurfaceInput::Water, 32).unwrap();
        }
        let tick = r.step(Weather::default()).unwrap();
        assert_eq!((tick.regions_stepped, tick.cross_region_water), (2, 32));
        assert_eq!(tick.total.water_before, tick.total.water_after);
        assert_eq!(r.tile(dx, dy).unwrap().water, 32);
        assert_eq!(restored.step(Weather::default()), Ok(tick));
        assert_eq!(restored, r);
    }

    fn repaired_crc(bytes:&mut [u8]){
        let end = bytes.len()-4;
        let replacement = crc32(&bytes[..end]).to_le_bytes();
        bytes[end..].copy_from_slice(&replacement);
    }

    #[test]
    fn malformed_dormant_pages_and_conflicting_ownership_are_rejected() {
        let t=TerrainEdits::new(42);
        let mut r=SurfaceRegistry::new(42);
        for x in [0,32,64] { r.activate(&t,x,0).unwrap(); }
        let initial=r.checkpoint();
        r.unload(32,0).unwrap();
        r.unload(64,0).unwrap();
        let good=r.checkpoint();
        for n in [0,1,35,36,1023,DORMANT_SURFACE_PAGE_BYTES-1] {
            let mut bad=good.clone();
            bad.dormant_pages[0].truncate(n);
            assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        }
        for (off,new) in [(4,2),(6,1),(8,43),(16,31),(17,2),(20,1),(28,1),(36,255),(45,2)] {
            let mut bad=good.clone();
            bad.dormant_pages[0][off]=new;
            repaired_crc(&mut bad.dormant_pages[0]);
            assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint),"{off} {new}");
        }
        let mut bad=good.clone();
        bad.dormant_pages[0][42]^=1;
        assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        let mut bad=good.clone(); bad.dormant_pages.swap(0,1);
        assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        let mut bad=good.clone(); bad.dormant_pages[1]=bad.dormant_pages[0].clone();
        assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        let mut bad=good.clone(); bad.regions=initial.regions;
        assert_eq!(SurfaceRegistry::from_checkpoint(&bad),Err(RegistryError::InvalidCheckpoint));
        assert_eq!(r.checkpoint(),good);
    }

    #[test]
    fn allocation_caps_and_failure_preserve_the_single_owner() {
        let t=TerrainEdits::new(84);
        let mut r=SurfaceRegistry::new(84);
        for n in 0..MAX_DORMANT_SURFACE_REGIONS {
            let (x,y)=((n%16) as u16*32,(n/16) as u16*32);
            r.activate(&t,x,y).unwrap();
            assert_eq!(r.unload(x,y),Ok(true));
        }
        for x in 0..16 { r.activate(&t,x*32,64).unwrap(); }
        let old=r.checkpoint();
        assert_eq!(r.reload(0,0),Err(RegistryError::Capacity));
        assert_eq!(r.unload(0,64),Err(RegistryError::DormantCapacity));
        assert_eq!(r.reload(512,64),Err(RegistryError::OutOfWorld));
        assert_eq!(r.checkpoint(),old);
        let t=r.step(Weather::default()).unwrap();
        assert_eq!(t.regions_stepped,16);
        assert_eq!(r.checkpoint().dormant_pages,old.dormant_pages);
    }
}

#[cfg(test)]
mod rain_tests {
    use super::*;
    use crate::{biome_field::Biome, surface_dynamics::FLUID_CAPACITY};

    #[test]
    fn checks_all_unavailable_categories_and_no_runtime_side_effect() {
        let mut terrain = TerrainEdits::new(2701);
        for y in 0..64 {
            terrain.paint((0..64).map(|x|(x,y)),Biome::Sand).unwrap();
        }
        let mut r=SurfaceRegistry::new(2701);
        r.activate(&terrain,31,31).unwrap();
        r.activate(&terrain,32,31).unwrap();
        r.unload(32,31).unwrap();
        r.inject(31,31,SurfaceInput::Water,FLUID_CAPACITY-3).unwrap();
        let before=r.checkpoint();
        for (x,y,error) in [(32,31,RegistryError::InactiveCenter),(31,32,RegistryError::InactiveCenter),
                            (512,512,RegistryError::OutOfWorld)] {
            assert_eq!(r.rain(x,y,37),Err(error));
            assert_eq!(r.checkpoint(),before);
        }
        let expected=RegistryRain{requested:185,outside_world:0,accepted:77,saturated:34,
                                  inactive:37,frozen:37,cross_region_accepted:0,changed_cells:3};
        assert_eq!(r.rain(31,31,37),Ok(expected));
        assert_eq!((r.tile(31,31).unwrap().water,r.tile(31,32),r.tile(32,31)),
                   (FLUID_CAPACITY,None,None));
        assert_eq!(r.checkpoint().epoch,before.epoch);
        assert_eq!(r.checkpoint().dormant_pages,before.dormant_pages);
        assert_eq!(r.checkpoint().regions[0].ticks,before.regions[0].ticks);
        assert_eq!(r.rain(0,0,u16::MAX).unwrap().outside_world,2*u32::from(u16::MAX));
        assert_eq!(r.rain(12,12,0).unwrap(),RegistryRain::default());
    }

    #[test]
    fn corner_connected_rain_is_order_independent_conservative_and_does_not_touch_diagonal() {
        let mut terrain=TerrainEdits::new(2701);
        for y in 0..64 { terrain.paint((0..64).map(|x|(x,y)),Biome::Sand).unwrap(); }
        let mut a=SurfaceRegistry::new(2701);
        let mut b=SurfaceRegistry::new(2701);
        let tiles=[(0,0),(32,0),(0,32),(32,32)];
        for (x,y) in tiles { a.activate(&terrain,x,y).unwrap(); }
        for (x,y) in tiles.into_iter().rev() { b.activate(&terrain,x,y).unwrap(); }
        let initial=a.checkpoint();
        assert_eq!(b.checkpoint(),initial);
        let expected=RegistryRain{requested:185,outside_world:0,accepted:185,saturated:0,
                                  inactive:0,frozen:0,cross_region_accepted:74,changed_cells:5};
        assert_eq!(a.rain(31,31,37),Ok(expected));
        assert_eq!(b.rain(31,31,37),Ok(expected));
        assert_eq!(a.tile(32,32).unwrap().water,0);
        assert_eq!(a.tile(32,31).unwrap().water,37);
        assert_eq!(a.tile(31,32).unwrap().water,37);
        let reopened=SurfaceRegistry::from_checkpoint(&a.checkpoint()).unwrap();
        assert_eq!(reopened,a);
        assert_eq!(a,b);
        for _ in 0..8 {
            let t=a.step(Weather::default()).unwrap();
            assert_eq!(t.total.water_before,185);
            assert_eq!(t.total.water_after,185);
            assert_eq!(b.step(Weather::default()),Ok(t));
        }
        assert_eq!(a,b);
    }

}
