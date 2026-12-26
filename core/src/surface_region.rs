//! An explicit, closed 32×32 surface simulation region in global world space.
//!
//! The baseline records the authoritative biome and initialized simulation
//! state at activation. An unmodified cell continues to render exactly like
//! its pre-activation biome; the UI can compare current and baseline states
//! without imposing a replacement raster. No input is silently redirected
//! outside the active region or across one of its four closed boundaries.

use crate::{
    biome_field::{self, Biome, MAX_COORD},
    surface_dynamics::{SurfaceGrid, SurfaceTick, SurfaceTile, Weather},
    terrain_edits::TerrainEdits,
};

pub const REGION_SIDE: u16 = 32;
const REGION_TILES: usize = REGION_SIDE as usize * REGION_SIDE as usize;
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
                let climate = biome_field::sample(state.seed(), x, y)?;
                let biome = state.biome_at(x, y)?;
                baseline_biomes.push(biome);
                let (water, lava, fuel) = match biome {
                    Biome::DeepOcean => (96 + 88u16.saturating_sub(u16::from(climate.elevation)), 0, 0),
                    Biome::Shallows => (32, 0, 0),
                    Biome::Lava => (0, 72, 0),
                    Biome::Grass => (0, 0, 18 + u16::from(climate.moisture) / 8),
                    Biome::Forest => (0, 0, 64 + u16::from(climate.moisture) / 4),
                    _ => (0, 0, 0),
                };
                tiles.push(SurfaceTile {
                    elevation: i16::from(climate.elevation),
                    water,
                    lava,
                    fuel,
                    stone: 0,
                    burning: false,
                });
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
    use crate::surface_dynamics::FLUID_CAPACITY;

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
}
