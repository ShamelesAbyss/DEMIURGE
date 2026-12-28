//! An explicit, closed 32×32 surface simulation region in global world space.
//!
//! The baseline records the authoritative biome and initialized simulation
//! state at activation. An unmodified cell continues to render exactly like
//! its pre-activation biome; the UI can compare current and baseline states
//! without imposing a replacement raster. No input is silently redirected
//! outside the active region or across one of its four closed boundaries.

use crate::{
    biome_field::{self, Biome, MAX_COORD},
    brush_mask::{Brush, BrushMode, Tile},
    surface_dynamics::{SurfaceGrid, SurfaceTick, SurfaceTile, Weather},
    terrain_edits::TerrainEdits,
};

pub const REGION_SIDE: u16 = 32;
/// A Drain tap can remove at most this much from each of five cells.
pub const DRAIN_MAX_PER_CELL: u16 = 64;
pub const WATER_BRUSH_MAX_RADIUS: u8 = 2;
/// Integer circular radius 2 has row widths of 1, 3, 5, 3, and 1.
pub const WATER_BRUSH_MAX_CELLS: usize = 13;
pub const REGION_TILES: usize = REGION_SIDE as usize * REGION_SIDE as usize;
const _: () = assert!((MAX_COORD + 1).is_multiple_of(REGION_SIDE));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceInput {
    Water,
    Lava,
    /// One dry fuel cell can accept at most one ignition request. The
    /// amount is interpreted as the count of requested ignition events.
    Ignite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InjectionReceipt {
    pub requested: u16,
    pub accepted: u16,
}

impl InjectionReceipt {
    pub fn rejected(self) -> u16 {
        self.requested - self.accepted
    }
}

/// Exact accounting for rain into one active lab. Amounts exclude points
/// clipped by the world or the lab boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RainReceipt {
    pub requested: u32,
    pub accepted: u32,
    pub changed_cells: u8,
}

impl RainReceipt {
    pub fn rejected(self) -> u32 {
        self.requested - self.accepted
    }
}

/// Actual accepted material and ignitions from one bounded meteor strike.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MeteorReceipt {
    pub lava_accepted: u16,
    pub new_fires: u8,
}
impl MeteorReceipt {
    pub fn changed(self) -> bool { self.lava_accepted != 0 || self.new_fires != 0 }
}

/// Local water removal accounting. Neither the seeded biome nor time changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DrainReceipt {
    pub removed: u16,
    pub changed_cells: u8,
    pub held_by_activation: bool,
}

/// One row-major checkpoint cell. Elevation is not stored: it is pinned to
/// the world seed's climate, while the biome records the original activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceCellState {
    pub baseline_biome: Biome,
    pub water: u16,
    pub lava: u16,
    pub fuel: u16,
    pub stone: u16,
    pub burning: bool,
}

/// Typed state for a versioned world-save envelope. The enclosing world
/// supplies the climate seed. This type is not a wire format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceRegionState {
    pub origin: (u16, u16),
    pub ticks: u64,
    pub cells: Box<[SurfaceCellState; REGION_TILES]>,
}

fn activation_tile(seed: u64, x: u16, y: u16, biome: Biome) -> Option<SurfaceTile> {
    let climate = biome_field::sample(seed, x, y)?;
    let (water, lava, fuel) = match biome {
        Biome::DeepOcean => (96 + 88u16.saturating_sub(u16::from(climate.elevation)), 0, 0),
        Biome::Shallows => (32, 0, 0),
        Biome::Lava => (0, 72, 0),
        Biome::Grass => (0, 0, 18 + u16::from(climate.moisture) / 8),
        Biome::Forest => (0, 0, 64 + u16::from(climate.moisture) / 4),
        _ => (0, 0, 0),
    };
    Some(SurfaceTile {
        elevation: i16::from(climate.elevation),
        water,
        lava,
        fuel,
        stone: 0,
        burning: false,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceRegion {
    origin: (u16, u16),
    ticks: u64,
    baseline_biomes: Box<[Biome]>,
    baseline: Box<[SurfaceTile]>,
    grid: SurfaceGrid,
}

impl SurfaceRegion {
    /// Align the selected global tile to its unique 32×32 patch. The input
    /// climate seed and already painted biomes both influence initialization.
    pub fn new(state: &TerrainEdits, x: u16, y: u16) -> Option<Self> {
        if x > MAX_COORD || y > MAX_COORD {
            return None;
        }
        let origin = (x / REGION_SIDE * REGION_SIDE, y / REGION_SIDE * REGION_SIDE);
        let mut baseline_biomes = Vec::with_capacity(REGION_TILES);
        let mut tiles = Vec::with_capacity(REGION_TILES);
        for y in origin.1..origin.1 + REGION_SIDE {
            for x in origin.0..origin.0 + REGION_SIDE {
                let biome = state.biome_at(x, y)?;
                baseline_biomes.push(biome);
                tiles.push(activation_tile(state.seed(), x, y, biome)?);
            }
        }
        let baseline = tiles.clone().into_boxed_slice();
        Some(Self {
            origin,
            ticks: 0,
            baseline_biomes: baseline_biomes.into_boxed_slice(),
            baseline,
            grid: SurfaceGrid::new(REGION_SIDE, REGION_SIDE, tiles)?,
        })
    }

    /// Capture all live simulation state and its activation biome. Edits to
    /// terrain paint after activation cannot modify this recorded baseline.
    pub fn checkpoint(&self) -> SurfaceRegionState {
        let cells: Vec<_> = self.baseline_biomes.iter().zip(self.grid.tiles()).map(|(&biome, t)| {
            SurfaceCellState {
                baseline_biome: biome,
                water: t.water,
                lava: t.lava,
                fuel: t.fuel,
                stone: t.stone,
                burning: t.burning,
            }
        }).collect();
        SurfaceRegionState {
            origin: self.origin,
            ticks: self.ticks,
            cells: cells.into_boxed_slice().try_into().expect("fixed region size"),
        }
    }

    /// Validate and reconstruct a lab atomically. In particular, the activation
    /// baseline comes from the saved biome, not the world's current paint.
    /// Wet fire and co-located fluids are allowed between manual input and tick.
    pub fn from_checkpoint(seed: u64, saved: &SurfaceRegionState) -> Option<Self> {
        let (left, top) = saved.origin;
        let max_origin = MAX_COORD + 1 - REGION_SIDE;
        if left > max_origin || top > max_origin ||
            !left.is_multiple_of(REGION_SIDE) || !top.is_multiple_of(REGION_SIDE)
        {
            return None;
        }
        let mut baseline_biomes = Vec::with_capacity(REGION_TILES);
        let mut baseline = Vec::with_capacity(REGION_TILES);
        let mut tiles = Vec::with_capacity(REGION_TILES);
        for (i, cell) in saved.cells.iter().enumerate() {
            let x = left + (i % usize::from(REGION_SIDE)) as u16;
            let y = top + (i / usize::from(REGION_SIDE)) as u16;
            let original = activation_tile(seed, x, y, cell.baseline_biome)?;
            // No successful action adds fuel or has burning with no fuel.
            // Before the first tick, manual Drain only removes water above
            // the activation floor, so all existing DME readers stay compatible.
            if cell.fuel > original.fuel || (cell.burning && cell.fuel == 0) ||
                (saved.ticks == 0 && (cell.fuel != original.fuel || cell.stone != 0 ||
                    cell.water < original.water || cell.lava < original.lava))
            {
                return None;
            }
            baseline_biomes.push(cell.baseline_biome);
            baseline.push(original);
            tiles.push(SurfaceTile {
                elevation: original.elevation,
                water: cell.water,
                lava: cell.lava,
                fuel: cell.fuel,
                stone: cell.stone,
                burning: cell.burning,
            });
        }
        Some(Self {
            origin: saved.origin,
            ticks: saved.ticks,
            baseline_biomes: baseline_biomes.into_boxed_slice(),
            baseline: baseline.into_boxed_slice(),
            grid: SurfaceGrid::new(REGION_SIDE, REGION_SIDE, tiles)?,
        })
    }

    pub fn origin(&self) -> (u16, u16) {
        self.origin
    }

    fn local(&self, x: u16, y: u16) -> Option<(u16, u16)> {
        let x = x.checked_sub(self.origin.0)?;
        let y = y.checked_sub(self.origin.1)?;
        (x < REGION_SIDE && y < REGION_SIDE).then_some((x, y))
    }

    pub fn contains(&self, x: u16, y: u16) -> bool {
        self.local(x, y).is_some()
    }

    pub fn tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        let (x, y) = self.local(x, y)?;
        self.grid.tile(x, y)
    }

    /// Initialized physical tile at activation, not a live state read.
    pub fn baseline_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        let (x, y) = self.local(x, y)?;
        self.baseline.get(usize::from(y) * usize::from(REGION_SIDE) + usize::from(x))
    }

    /// Exact pre-simulation visual biome, including an existing paint.
    pub fn baseline_biome(&self, x: u16, y: u16) -> Option<Biome> {
        let (x, y) = self.local(x, y)?;
        self.baseline_biomes
            .get(usize::from(y) * usize::from(REGION_SIDE) + usize::from(x))
            .copied()
    }

    /// Live row-major simulation cells. The first element is origin().
    pub fn tiles(&self) -> &[SurfaceTile] {
        self.grid.tiles()
    }

    pub fn tick_count(&self) -> u64 {
        self.ticks
    }

    pub fn step(&mut self, weather: Weather) -> Option<SurfaceTick> {
        let next = self.ticks.checked_add(1)?;
        let tick = self.grid.step(weather);
        self.ticks = next;
        Some(tick)
    }

    /// The exact footprint shared by both immediate water tools. Lab bounds
    /// and per-cell capacity still decide which cells actually change.
    pub fn water_brush() -> Brush {
        Self::water_brush_radius(1).expect("fixed valid radius")
    }

    /// Radius 0 targets one cell, 1 a cross, and 2 a 13-cell circle.
    pub fn water_brush_radius(radius: u8) -> Option<Brush> {
        (radius <= WATER_BRUSH_MAX_RADIUS).then(|| Brush::new(BrushMode::Circle, radius)
            .expect("bounded water brush"))
    }

    /// Apply a radius-one cross of immediate water additions, without
    /// advancing the simulation. Wet fires go out in the next normal tick.
    /// An out-of-region center rejects the entire action, even if the
    /// footprint would otherwise intersect the lab.
    pub fn rain(&mut self, x: u16, y: u16, amount_per_cell: u16) -> Option<RainReceipt> {
        self.rain_with_radius(x, y, amount_per_cell, 1)
    }

    pub fn rain_with_radius(&mut self, x: u16, y: u16, amount_per_cell: u16, radius: u8) -> Option<RainReceipt> {
        self.local(x, y)?;
        let brush = Self::water_brush_radius(radius)?;
        let mut receipt = RainReceipt { requested: 0, accepted: 0, changed_cells: 0 };
        for cell in brush.tiles(Tile { x, y }).expect("lab center is within world") {
            if let Some(input) = self.inject(cell.x, cell.y, SurfaceInput::Water, amount_per_cell) {
                receipt.requested += u32::from(input.requested);
                receipt.accepted += u32::from(input.accepted);
                receipt.changed_cells += u8::from(input.accepted != 0);
            }
        }
        Some(receipt)
    }

    /// Remove up to DRAIN_MAX_PER_CELL water from each cell of a radius-one
    /// cross. No tick or reaction occurs. A center outside the region leaves
    /// every cell untouched, even if its cross would intersect this region.
    pub fn drain(&mut self, x: u16, y: u16) -> Option<DrainReceipt> {
        self.drain_with_radius(x, y, 1)
    }

    pub fn drain_with_radius(&mut self, x: u16, y: u16, radius: u8) -> Option<DrainReceipt> {
        self.local(x, y)?;
        let brush = Self::water_brush_radius(radius)?;
        let mut receipt = DrainReceipt::default();
        for cell in brush.tiles(Tile { x, y }).expect("lab center is within world") {
            let Some((lx, ly)) = self.local(cell.x, cell.y) else { continue; };
            let tile = self.grid.tile(lx, ly).expect("valid local coordinate");
            // Older DME readers require original water to remain at tick zero.
            // A Step makes the pre-tick restriction inapplicable.
            let floor = if self.ticks == 0 {
                self.baseline_tile(cell.x, cell.y).expect("valid baseline").water
            } else { 0 };
            receipt.held_by_activation |= floor > 0 && tile.water == floor;
            let limit = tile.water.saturating_sub(floor).min(DRAIN_MAX_PER_CELL);
            let removed = self.grid.remove_water(lx, ly, limit).expect("valid local coordinate");
            receipt.removed += removed;
            receipt.changed_cells += u8::from(removed != 0);
        }
        Some(receipt)
    }

    /// Extinguish burning cells in the clipped radius-one cross. No energy,
    /// fuel, fluid, or clock changes; later fire can spread back normally.
    pub fn quench(&mut self, x: u16, y: u16) -> Option<u8> {
        self.quench_with_radius(x, y, 1)
    }

    /// Precision, cross, or small circular firefighting footprint. A center
    /// outside the Lab rejects the whole cast even when the footprint overlaps.
    pub fn quench_with_radius(&mut self, x: u16, y: u16, radius: u8) -> Option<u8> {
        self.local(x, y)?;
        let mut changed = 0;
        for cell in Self::water_brush_radius(radius)?.tiles(Tile { x, y }).expect("bounded center") {
            if let Some((lx,ly)) = self.local(cell.x,cell.y) {
                changed += u8::from(self.grid.extinguish(lx,ly).expect("valid local cell"));
            }
        }
        Some(changed)
    }

    /// Impact the selected tile and attempt ignition of its four cardinal
    /// neighbors. Existing fuel, water and lava-capacity rules still apply.
    /// This changes no elevation and consumes no simulation tick.
    pub fn meteor(&mut self, x: u16, y: u16) -> Option<MeteorReceipt> {
        const LAVA: u16 = 96;
        let lava_accepted = self.inject(x, y, SurfaceInput::Lava, LAVA)?.accepted;
        let ring = [
            x.checked_sub(1).map(|v| (v,y)),
            x.checked_add(1).map(|v| (v,y)),
            y.checked_sub(1).map(|v| (x,v)),
            y.checked_add(1).map(|v| (x,v)),
        ];
        let new_fires = ring.into_iter().flatten()
            .filter_map(|(nx,ny)| self.inject(nx,ny,SurfaceInput::Ignite,1))
            .map(|r| r.accepted as u8)
            .sum();
        Some(MeteorReceipt { lava_accepted, new_fires })
    }

    /// Apply a bounded manual input independently of the next tick
    /// accounting. A valid saturated or blocked input accepts zero.
    pub fn inject(
        &mut self,
        x: u16,
        y: u16,
        kind: SurfaceInput,
        amount: u16,
    ) -> Option<InjectionReceipt> {
        let (x, y) = self.local(x, y)?;
        let accepted = match kind {
            SurfaceInput::Water => self.grid.pour_water(x, y, amount)?,
            SurfaceInput::Lava => self.grid.pour_lava(x, y, amount)?,
            SurfaceInput::Ignite if amount == 0 => 0,
            SurfaceInput::Ignite => u16::from(self.grid.ignite(x, y)?),
        };
        Some(InjectionReceipt { requested: amount, accepted })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lab_snapshot, surface_dynamics::FLUID_CAPACITY, wildlife_grid::WildlifeGrid};

    #[test]
    fn quench_changes_only_flames_and_fire_can_spread_back_next_tick() {
        let mut world = TerrainEdits::new(1);
        world.paint((78..=83).flat_map(|y|(78..=83).map(move|x|(x,y))), Biome::Forest).unwrap();
        let mut lab = SurfaceRegion::new(&world,80,80).unwrap();
        for (x,y) in [(80,80),(81,80),(82,80),(81,81)] {
            assert_eq!(lab.inject(x,y,SurfaceInput::Ignite,1).unwrap().accepted,1);
        }
        let before = lab.clone();
        assert_eq!(lab.quench(63,80),None);
        assert_eq!(lab,before);
        assert_eq!(lab.quench(80,80),Some(2));
        assert_eq!(lab.quench(80,80),Some(0));
        assert_eq!(lab.tick_count(),0);
        for y in 64..96 {
            for x in 64..96 {
                let mut expected = *before.tile(x,y).unwrap();
                if (x,y)==(80,80) || (x,y)==(81,80) { expected.burning=false; }
                assert_eq!(*lab.tile(x,y).unwrap(),expected);
            }
        }
        lab.step(Weather::default()).unwrap();
        assert!(lab.tile(81,80).unwrap().burning);
    }

    #[test]
    fn aligned_seeded_patch_keeps_exact_original_raster() {
        let mut world = TerrainEdits::new(4507);
        world.paint([(511, 511)], Biome::Forest).unwrap();
        world.paint([(480, 480)], Biome::Lava).unwrap();
        let a = SurfaceRegion::new(&world, 511, 511).unwrap();
        let b = SurfaceRegion::new(&world, 480, 480).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.origin(), (480, 480));
        assert_eq!(a.tick_count(), 0);
        assert_eq!(a.tiles().len(), REGION_TILES);
        for y in 480..512 {
            for x in 480..512 {
                assert_eq!(a.baseline_biome(x, y), world.biome_at(x, y));
                assert_eq!(a.baseline_tile(x, y), a.tile(x, y));
            }
        }
        assert!(a.tile(511, 511).unwrap().fuel >= 64);
        assert_eq!(a.tile(480, 480).unwrap().lava, 72);
        assert_ne!(a, SurfaceRegion::new(&TerrainEdits::new(18), 511, 511).unwrap());
    }

    #[test]
    fn bounds_and_rejected_inputs_leave_patch_and_world_unchanged() {
        let world = TerrainEdits::new(99);
        let mut patch = SurfaceRegion::new(&world, 33, 31).unwrap();
        assert_eq!(patch.origin(), (32, 0));
        let before = patch.clone();
        for (x, y) in [(31, 0), (64, 0), (33, 32), (512, 0), (u16::MAX, u16::MAX)] {
            assert!(!patch.contains(x, y));
            assert!(patch.tile(x, y).is_none());
            assert!(patch.baseline_tile(x, y).is_none());
            assert!(patch.baseline_biome(x, y).is_none());
            assert!(patch.inject(x, y, SurfaceInput::Water, 80).is_none());
        }
        assert!(SurfaceRegion::new(&world, 512, 0).is_none());
        assert!(SurfaceRegion::new(&world, 0, 512).is_none());
        assert_eq!(patch, before);
        assert_eq!(world.edit_count(), 0);
    }

    #[test]
    fn checkpoint_preserves_activation_inputs_and_deterministic_continuation() {
        let mut world = TerrainEdits::new(4507);
        world.paint([(511, 511)], Biome::Forest).unwrap();
        let mut a = SurfaceRegion::new(&world, 511, 511).unwrap();
        world.paint([(511, 511)], Biome::Lava).unwrap();
        a.inject(511, 511, SurfaceInput::Ignite, 1).unwrap();
        a.inject(511, 511, SurfaceInput::Water, 24).unwrap();
        a.inject(511, 511, SurfaceInput::Lava, 30).unwrap();
        let pre_tick = a.checkpoint();
        assert!(pre_tick.cells[REGION_TILES - 1].burning);
        let mut b = SurfaceRegion::from_checkpoint(world.seed(), &pre_tick).unwrap();
        assert_eq!(a, b);
        assert_eq!(b.baseline_biome(511, 511), Some(Biome::Forest));
        assert_eq!(world.biome_at(511, 511), Some(Biome::Lava));

        for i in 0..12 {
            let weather = Weather { rain_per_tile: (i % 2) * 2, evaporation_per_tile: i % 3 };
            let receipts = (a.step(weather), b.step(weather));
            assert_eq!(receipts.0, receipts.1);
            assert_eq!(a, b);
            if i == 4 {
                let advanced = b.checkpoint();
                assert_eq!(advanced.ticks, 5);
                assert!(advanced.cells.iter().any(|c| c.stone > 0));
                b = SurfaceRegion::from_checkpoint(world.seed(), &advanced).unwrap();
                assert_eq!(a, b);
            }
        }
    }

    #[test]
    fn checkpoint_validation_rejects_bad_origin_and_impossible_cell_state() {
        let world = TerrainEdits::new(42);
        let saved = SurfaceRegion::new(&world, 0, 0).unwrap().checkpoint();
        for origin in [(1, 0), (480, 31), (512, 0), (u16::MAX, 480)] {
            let mut invalid = saved.clone();
            invalid.origin = origin;
            assert!(SurfaceRegion::from_checkpoint(world.seed(), &invalid).is_none());
        }
        let tile = saved.cells[0];
        for replacement in [
            SurfaceCellState { water: FLUID_CAPACITY + 1, ..tile },
            SurfaceCellState { lava: FLUID_CAPACITY + 1, ..tile },
            SurfaceCellState { fuel: tile.fuel + 1, ..tile },
            SurfaceCellState { burning: true, fuel: 0, ..tile },
            SurfaceCellState { stone: 1, ..tile },
        ] {
            let mut invalid = saved.clone();
            invalid.cells[0] = replacement;
            assert!(SurfaceRegion::from_checkpoint(world.seed(), &invalid).is_none());
        }
        assert_eq!(SurfaceRegion::from_checkpoint(world.seed(), &saved).unwrap().checkpoint(), saved);
    }

    #[test]
    fn centered_inputs_ignite_and_conserve_liquids_during_later_weather() {
        let mut world = TerrainEdits::new(42);
        world.paint([(0, 0)], Biome::Forest).unwrap();
        let mut patch = SurfaceRegion::new(&world, 0, 0).unwrap();
        let before = patch.clone();
        assert_eq!(patch.inject(0, 0, SurfaceInput::Ignite, 0).unwrap().accepted, 0);
        assert_eq!(patch.inject(0, 0, SurfaceInput::Ignite, 2).unwrap().accepted, 1);
        assert_eq!(patch.inject(0, 0, SurfaceInput::Ignite, 1).unwrap().accepted, 0);
        let water = patch.inject(0, 0, SurfaceInput::Water, u16::MAX).unwrap();
        assert_eq!(water.accepted, FLUID_CAPACITY);
        assert_eq!(water.rejected(), u16::MAX - FLUID_CAPACITY);
        assert_eq!(patch.inject(0, 0, SurfaceInput::Water, 1).unwrap().accepted, 0);
        assert_eq!(patch.inject(0, 0, SurfaceInput::Lava, 16).unwrap().accepted, 16);
        assert_eq!(patch.tick_count(), 0);
        assert_eq!(patch.baseline_tile(0, 0), before.tile(0, 0));

        let weather = Weather { rain_per_tile: 7, evaporation_per_tile: 2 };
        let mut replay = patch.clone();
        let tick = patch.step(weather).unwrap();
        assert_eq!(replay.step(weather), Some(tick));
        assert_eq!(replay, patch);
        assert_eq!(patch.tick_count(), 1);
        assert_eq!(tick.rain_requested, 7 * REGION_TILES as u64);
        assert_eq!(tick.rain_requested, tick.rain_added + tick.rain_rejected);
        assert_eq!(tick.water_before + tick.rain_added,
            tick.water_after + tick.steam_generated + tick.water_evaporated);
        assert_eq!(tick.lava_before, tick.lava_after + tick.stone_generated);
        assert!(tick.steam_generated >= 16);
        assert!(!patch.tile(0, 0).unwrap().burning);
        assert_eq!(world.edit_count(), 1);
    }

    #[test]
    fn rain_cross_clips_at_lab_boundaries_and_reports_exact_capacity() {
        let mut world = TerrainEdits::new(42);
        world.paint([(32, 32), (32, 33), (33, 32), (33, 33)], Biome::Forest).unwrap();
        let mut lab = SurfaceRegion::new(&world, 32, 32).unwrap();
        let before = lab.clone();
        assert_eq!(lab.rain(31, 32, 32), None); // Cross would reach the lab.
        assert_eq!(lab.rain(32, 32, 0).unwrap().changed_cells, 0);
        assert_eq!(lab, before);

        let rain = lab.rain(32, 32, 32).unwrap();
        assert_eq!((rain.requested, rain.accepted, rain.changed_cells, rain.rejected()),
            (96, 96, 3, 0));
        for y in 32..64 {
            for x in 32..64 {
                let expected = u16::from(matches!((x, y), (32, 32) | (32, 33) | (33, 32))) * 32;
                assert_eq!(lab.tile(x, y).unwrap().water, before.tile(x, y).unwrap().water + expected);
            }
        }
        let rain = lab.rain(32, 32, u16::MAX).unwrap();
        assert_eq!(rain.requested, 3 * u32::from(u16::MAX));
        assert_eq!(rain.accepted, 3 * u32::from(FLUID_CAPACITY - 32));
        assert_eq!(rain.changed_cells, 3);
        let saturated = lab.clone();
        let blocked = lab.rain(32, 32, 32).unwrap();
        assert_eq!((blocked.accepted, blocked.changed_cells, blocked.rejected()), (0, 0, 96));
        assert_eq!(lab, saturated);
        assert_eq!(lab.tick_count(), 0);
    }

    #[test]
    fn drain_cross_clips_and_only_removes_bounded_water() {
        let mut world = TerrainEdits::new(42);
        let cross = [(32,32),(32,33),(33,32)];
        world.paint(cross, Biome::Forest).unwrap();
        let terrain_snapshot = world.snapshot();
        let mut lab = SurfaceRegion::new(&world, 32, 32).unwrap();
        for (x,y) in cross {
            assert_eq!(lab.inject(x,y,SurfaceInput::Ignite,1).unwrap().accepted, 1);
            lab.inject(x,y,SurfaceInput::Water,100).unwrap();
            lab.inject(x,y,SurfaceInput::Lava,20).unwrap();
        }
        let before = lab.clone();
        assert_eq!(lab.drain(31,32), None);
        assert_eq!(lab, before);
        assert_eq!(lab.drain(32,32), Some(DrainReceipt {
            removed: 192, changed_cells: 3, held_by_activation: false,
        }));
        for y in 32..64 {
            for x in 32..64 {
                let mut expected = *before.tile(x,y).unwrap();
                if cross.contains(&(x,y)) { expected.water -= DRAIN_MAX_PER_CELL; }
                assert_eq!(lab.tile(x,y), Some(&expected));
            }
        }
        assert_eq!(lab.drain(32,32).unwrap().removed, 108);
        assert_eq!(lab.drain(32,32).unwrap(), DrainReceipt::default());
        assert_eq!(lab.tick_count(), 0);
        assert_eq!(SurfaceRegion::from_checkpoint(world.seed(), &lab.checkpoint()), Some(lab));
        assert_eq!(world.snapshot(), terrain_snapshot);
    }

    #[test]
    fn drain_preserves_old_checkpoint_guard_at_zero_ticks_and_replays_after_step() {
        let mut world = TerrainEdits::new(42);
        world.paint([(32,32),(32,33),(33,32)], Biome::Shallows).unwrap();
        let mut lab = SurfaceRegion::new(&world,32,32).unwrap();
        let original = lab.clone();
        assert_eq!(lab.drain(32,32), Some(DrainReceipt {
            removed: 0, changed_cells: 0, held_by_activation: true,
        }));
        assert_eq!(lab, original);
        assert_eq!(lab.rain(32,32,20).unwrap().accepted, 60);
        assert_eq!(lab.drain(32,32).unwrap().removed, 60);
        assert_eq!(lab, original);
        let mut forged = lab.checkpoint();
        forged.cells[0].water -= 1;
        assert!(SurfaceRegion::from_checkpoint(world.seed(), &forged).is_none());
        lab.step(Weather { rain_per_tile: 64, evaporation_per_tile: 0 }).unwrap();
        let mut replay = SurfaceRegion::from_checkpoint(world.seed(), &lab.checkpoint()).unwrap();
        for _ in 0..4 {
            assert_eq!(lab.drain(32,32), replay.drain(32,32));
            assert_eq!(lab, replay);
        }
        assert_eq!(lab.tile(32,32).unwrap().water, 0);
        assert_eq!(lab.tick_count(), 1);
        assert_eq!(SurfaceRegion::from_checkpoint(world.seed(), &lab.checkpoint()), Some(lab));
    }

    #[test]
    fn rain_and_point_ignition_replay_from_a_wet_fire_checkpoint() {
        let mut world = TerrainEdits::new(42);
        world.paint([(510, 511), (511, 511)], Biome::Forest).unwrap();
        world.paint([(509, 511)], Biome::Sand).unwrap();
        let mut lab = SurfaceRegion::new(&world, 511, 511).unwrap();
        assert_eq!(lab.inject(509, 511, SurfaceInput::Ignite, 1).unwrap().accepted, 0);
        assert_eq!(lab.inject(511, 511, SurfaceInput::Ignite, 1).unwrap().accepted, 1);
        let saved_fuel = lab.tile(511, 511).unwrap().fuel;
        assert_eq!(lab.rain(511, 511, 32).unwrap().changed_cells, 3);
        assert_eq!(lab.inject(510, 511, SurfaceInput::Ignite, 1).unwrap().accepted, 0);
        assert!(lab.tile(511, 511).unwrap().burning);
        let wild = WildlifeGrid::new(world.seed(), REGION_SIDE, REGION_SIDE, vec![0; REGION_TILES]).unwrap();
        let bytes = lab_snapshot::snapshot(&world, &lab, &wild).unwrap();
        let restored = lab_snapshot::restore(&bytes).unwrap();
        let (mut reopened, reopened_wild) = restored.experiment.unwrap();
        assert_eq!(restored.terrain, world);
        assert_eq!(lab_snapshot::snapshot(&world, &reopened, &reopened_wild).unwrap(), bytes);
        assert_eq!(reopened, lab);
        for _ in 0..8 {
            assert_eq!(reopened.step(Weather::default()), lab.step(Weather::default()));
            assert_eq!(reopened, lab);
        }
        let after = lab.tile(511, 511).unwrap();
        assert!(!after.burning);
        assert_eq!(after.fuel, saved_fuel);
    }

    #[test]
    fn meteor_uses_real_capacity_wet_fuel_and_boundary_rules() {
        let mut terrain = TerrainEdits::new(4507);
        terrain.paint([(0,0),(1,0),(0,1),(1,1)],Biome::Forest).unwrap();
        let mut lab = SurfaceRegion::new(&terrain,0,0).unwrap();
        assert_eq!(lab.inject(1,0,SurfaceInput::Water,32).unwrap().accepted,32);
        let original = lab.checkpoint();
        assert_eq!(lab.meteor(32,0),None);
        assert_eq!(lab.checkpoint(),original);
        assert_eq!(lab.meteor(0,0),Some(MeteorReceipt {lava_accepted:96,new_fires:1}));
        assert_eq!(lab.tile(0,0).unwrap().lava,96);
        assert!(!lab.tile(1,0).unwrap().burning);
        assert!(lab.tile(0,1).unwrap().burning);
        assert!(!lab.tile(1,1).unwrap().burning);
        assert_eq!(lab.tick_count(),0);
        assert_eq!(lab.inject(0,0,SurfaceInput::Lava,u16::MAX).unwrap().accepted,928);
        let full = lab.checkpoint();
        assert_eq!(lab.meteor(0,0),Some(MeteorReceipt::default()));
        assert_eq!(lab.checkpoint(),full);

        let mut restored = SurfaceRegion::from_checkpoint(4507,&full).unwrap();
        for branch in [&mut lab,&mut restored] {
            assert_eq!(branch.inject(0,0,SurfaceInput::Water,48).unwrap().accepted,48);
            let step = branch.step(Weather::default()).unwrap();
            assert!(step.stone_generated>=48);
        }
        assert_eq!(lab.checkpoint(),restored.checkpoint());
    }

}
