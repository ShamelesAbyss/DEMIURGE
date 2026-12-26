//! Bounded integer surface cellular automaton for DEMIURGE.
//!
//! A tick applies uniform rain, reacts co-located water/lava, proposes
//! downhill flows from a snapshot, applies those transfers simultaneously,
//! reacts again, evaporates water, then resolves fire from a separate
//! source snapshot. Newly ignited fire cannot chain through a row in one tick.
//! Only the four cardinal neighbors of a tile participate; outside the grid
//! is a closed boundary. This is a small CPU simulation, not a renderer.

pub const MAX_SURFACE_SIDE: u16 = 64;
pub const FLUID_CAPACITY: u16 = 1_024;
pub const FUEL_CAPACITY: u16 = 1_024;
pub const WATER_FLOW_LIMIT: u16 = 32;
pub const LAVA_FLOW_LIMIT: u16 = 8;
pub const FUEL_BURN_PER_TICK: u16 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SurfaceTile {
    pub elevation: i16,
    pub water: u16,
    pub lava: u16,
    pub fuel: u16,
    pub stone: u16,
    pub burning: bool,
}

impl SurfaceTile {
    fn valid(self) -> bool {
        self.water <= FLUID_CAPACITY && self.lava <= FLUID_CAPACITY && self.fuel <= FUEL_CAPACITY
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weather {
    /// Requested water units per tile before reactions.
    pub rain_per_tile: u16,
    /// Maximum ambient water loss per tile after reactions and flow.
    pub evaporation_per_tile: u16,
}

/// All counts are amounts per tick, including mass on the closed grid before
/// and after. Water added = requested - rejected; lava has no external input.
/// One reacted pair contributes exactly one unit of steam to the atmosphere
/// and one unit of solid stone to the map. Stone remains in its tile.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SurfaceTick {
    pub water_before: u64,
    pub water_after: u64,
    pub lava_before: u64,
    pub lava_after: u64,
    pub rain_requested: u64,
    pub rain_rejected: u64,
    pub rain_added: u64,
    pub water_evaporated: u64,
    pub water_moved: u64,
    pub lava_moved: u64,
    pub steam_generated: u64,
    pub stone_generated: u64,
    pub fuel_burned: u64,
    pub ignited: u32,
    pub extinguished: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceGrid {
    width: u16,
    height: u16,
    tiles: Vec<SurfaceTile>,
}

impl SurfaceGrid {
    /// The vector is row-major and must exactly match the dimensions.
    pub fn new(width: u16, height: u16, tiles: Vec<SurfaceTile>) -> Option<Self> {
        if !(1..=MAX_SURFACE_SIDE).contains(&width)
            || !(1..=MAX_SURFACE_SIDE).contains(&height)
            || usize::from(width) * usize::from(height) != tiles.len()
            || !tiles.iter().copied().all(SurfaceTile::valid)
        {
            return None;
        }
        Some(Self {
            width,
            height,
            tiles,
        })
    }

    pub fn tiles(&self) -> &[SurfaceTile] {
        &self.tiles
    }

    pub fn tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.tiles.get(usize::from(x) + usize::from(y) * usize::from(self.width))
    }

    /// Add water to one valid cell, returning the quantity accepted.
    pub fn pour_water(&mut self, x: u16, y: u16, amount: u16) -> Option<u16> {
        self.pour(x, y, amount, Fluid::Water)
    }

    /// Remove water only from one valid cell, returning the exact quantity.
    pub(crate) fn remove_water(&mut self, x: u16, y: u16, limit: u16) -> Option<u16> {
        if x >= self.width || y >= self.height { return None; }
        let tile = &mut self.tiles[usize::from(x) + usize::from(y) * usize::from(self.width)];
        let removed = tile.water.min(limit);
        tile.water -= removed;
        Some(removed)
    }

    /// Add lava to one valid cell, returning the quantity accepted.
    pub fn pour_lava(&mut self, x: u16, y: u16, amount: u16) -> Option<u16> {
        self.pour(x, y, amount, Fluid::Lava)
    }

    fn pour(&mut self, x: u16, y: u16, amount: u16, fluid: Fluid) -> Option<u16> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let tile = &mut self.tiles[usize::from(x) + usize::from(y) * usize::from(self.width)];
        let current = fluid.amount(tile);
        let added = amount.min(FLUID_CAPACITY - current);
        fluid.set(tile, current + added);
        Some(added)
    }

    /// Ignite a dry cell with fuel. Returns whether its state changed.
    pub fn ignite(&mut self, x: u16, y: u16) -> Option<bool> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let tile = &mut self.tiles[usize::from(x) + usize::from(y) * usize::from(self.width)];
        if tile.water != 0 || tile.fuel == 0 || tile.burning {
            return Some(false);
        }
        tile.burning = true;
        Some(true)
    }

    pub fn step(&mut self, weather: Weather) -> SurfaceTick {
        let width = usize::from(self.width);
        let height = usize::from(self.height);
        step_topology(&mut self.tiles, weather, |i| neighbors(i, width, height), |_, _| false).0
    }

    #[cfg(feature = "regional-pilot")]
    pub(crate) fn tiles_mut(&mut self) -> &mut [SurfaceTile] { &mut self.tiles }
}

/// Same tick over any bounded, ascending cardinal topology. Neighbors must be
/// symmetric and sorted by the canonical index used for allocation ties.
pub(crate) fn step_topology(
    tiles: &mut [SurfaceTile],
    weather: Weather,
    neighbors_of: impl Fn(usize) -> [Option<usize>; 4],
    crosses: impl Fn(usize, usize) -> bool,
) -> (SurfaceTick, u64, u64) {
    step_topology_with_deltas(tiles, weather, neighbors_of, crosses, &mut Vec::new())
}

/// Reuse transfer accounting without changing proposal, allocation or fire
/// ordering. The per-lane accounting is always reset before use.
pub(crate) fn step_topology_with_deltas(
    tiles: &mut [SurfaceTile],
    weather: Weather,
    neighbors_of: impl Fn(usize) -> [Option<usize>; 4],
    crosses: impl Fn(usize, usize) -> bool,
    deltas: &mut Vec<i32>,
) -> (SurfaceTick, u64, u64) {
    let mut report = SurfaceTick {
        water_before: fluid_total(tiles, Fluid::Water),
        lava_before: fluid_total(tiles, Fluid::Lava),
        rain_requested: u64::from(weather.rain_per_tile) * tiles.len() as u64,
        ..SurfaceTick::default()
    };
    // A tile made wet at any stage quenches fire for this tick, even if
    // all of that water subsequently moved, reacted, or evaporated.
    let mut wet = vec![false; tiles.len()];

    for (cell, was_wet) in tiles.iter_mut().zip(&mut wet) {
        let rain = weather.rain_per_tile.min(FLUID_CAPACITY - cell.water);
        cell.water += rain;
        report.rain_added += u64::from(rain);
        *was_wet = cell.water != 0;
        react(cell, &mut report);
    }
    report.rain_rejected = report.rain_requested - report.rain_added;

    // The two independent flow channels inspect only elevations and their
    // own liquid. Applying one never changes the other's proposals.
    let (water_moved, seam_water) = flow(tiles, &neighbors_of, &crosses, Fluid::Water, deltas);
    let (lava_moved, seam_lava) = flow(tiles, &neighbors_of, &crosses, Fluid::Lava, deltas);
    report.water_moved = water_moved;
    report.lava_moved = lava_moved;

    for (cell, was_wet) in tiles.iter_mut().zip(&mut wet) {
        *was_wet |= cell.water != 0;
        react(cell, &mut report);
        let loss = weather.evaporation_per_tile.min(cell.water);
        cell.water -= loss;
        report.water_evaporated += u64::from(loss);
    }

    fire(tiles, &wet, &neighbors_of, &mut report);
    report.water_after = fluid_total(tiles, Fluid::Water);
    report.lava_after = fluid_total(tiles, Fluid::Lava);
    debug_assert_eq!(
        report.water_before + report.rain_added,
        report.water_after + report.steam_generated + report.water_evaporated
    );
    debug_assert_eq!(
        report.lava_before,
        report.lava_after + report.stone_generated
    );
    (report, seam_water, seam_lava)
}

fn react(tile: &mut SurfaceTile, report: &mut SurfaceTick) {
    // If a tile's stone counter is full, leave the liquids unreacted instead
    // of silently deleting mass. This also avoids overflow from old chunks.
    let reacted = tile.water.min(tile.lava).min(u16::MAX - tile.stone);
    tile.water -= reacted;
    tile.lava -= reacted;
    tile.stone += reacted;
    report.steam_generated += u64::from(reacted);
    report.stone_generated += u64::from(reacted);
}

#[derive(Clone, Copy)]
enum Fluid {
    Water,
    Lava,
}

impl Fluid {
    fn amount(self, tile: &SurfaceTile) -> u16 {
        match self {
            Self::Water => tile.water,
            Self::Lava => tile.lava,
        }
    }

    fn set(self, tile: &mut SurfaceTile, amount: u16) {
        match self {
            Self::Water => tile.water = amount,
            Self::Lava => tile.lava = amount,
        }
    }

    fn limit(self) -> u16 {
        match self {
            Self::Water => WATER_FLOW_LIMIT,
            Self::Lava => LAVA_FLOW_LIMIT,
        }
    }
}

fn fluid_total(cells: &[SurfaceTile], fluid: Fluid) -> u64 {
    cells.iter().map(|tile| u64::from(fluid.amount(tile))).sum()
}

/// Neighbors sorted by row-major tile index, with honest boundary clipping.
fn neighbors(i: usize, width: usize, height: usize) -> [Option<usize>; 4] {
    let x = i % width;
    let y = i / width;
    [
        (y > 0).then(|| i - width),
        (x > 0).then(|| i - 1),
        (x + 1 < width).then(|| i + 1),
        (y + 1 < height).then(|| i + width),
    ]
}

#[derive(Debug, Clone, Copy)]
struct Proposal {
    dst: usize,
    amount: u16,
}

fn flow(cells: &mut [SurfaceTile], neighbors_of: &impl Fn(usize) -> [Option<usize>; 4],
        crosses: &impl Fn(usize, usize) -> bool, fluid: Fluid, deltas: &mut Vec<i32>) -> (u64, u64) {
    let mut offers = vec![None; cells.len()];
    let mut incoming = vec![0u32; cells.len()];
    for (i, source) in cells.iter().enumerate() {
        let amount = fluid.amount(source).min(fluid.limit());
        if amount == 0 {
            continue;
        }
        let best = neighbors_of(i)
            .into_iter()
            .flatten()
            .filter(|&dst| {
                cells[dst].elevation < source.elevation && fluid.amount(&cells[dst]) < FLUID_CAPACITY
            })
            .min_by_key(|&dst| (cells[dst].elevation, dst));
        if let Some(dst) = best {
            let amount = amount.min(FLUID_CAPACITY - fluid.amount(&cells[dst]));
            offers[i] = Some(Proposal { dst, amount });
            incoming[dst] += u32::from(amount);
        }
    }
    deltas.resize(cells.len(), 0);
    deltas.fill(0);
    let mut moved = 0;
    let mut cross_moved = 0;
    for (dst, &total) in incoming.iter().enumerate() {
        if total == 0 {
            continue;
        }
        // Capacity is computed from the snapshot even if the destination is
        // also sending fluid. This intentionally disallows using space freed
        // by outgoing movement until the next tick.
        let cap = u32::from(FLUID_CAPACITY - fluid.amount(&cells[dst])).min(total);
        let sources = neighbors_of(dst)
            .into_iter()
            .flatten()
            .filter_map(|src| {
                offers[src].filter(|offer| offer.dst == dst).map(|offer| (src, u32::from(offer.amount)))
            });
        let allocated: u32 = sources.clone().map(|(_, amount)| amount * cap / total).sum();
        let mut remainder = cap - allocated;
        for (src, amount) in sources {
            let share = amount * cap / total;
            // Deterministic largest possible fill with stable row-major ties.
            // A remainder slot is assigned only to an offer with a fractional
            // share. Enough such offers exist because remainder < their count.
            let bonus = u32::from(remainder > 0 && amount * cap % total != 0);
            remainder -= bonus;
            let accepted = share + bonus;
            deltas[src] -= accepted as i32;
            deltas[dst] += accepted as i32;
            moved += u64::from(accepted);
            if crosses(src, dst) { cross_moved += u64::from(accepted); }
        }
        debug_assert_eq!(remainder, 0);
    }
    for (tile, delta) in cells.iter_mut().zip(deltas.iter().copied()) {
        let amount = i32::from(fluid.amount(tile)) + delta;
        debug_assert!((0..=i32::from(FLUID_CAPACITY)).contains(&amount));
        fluid.set(tile, amount as u16);
    }
    (moved, cross_moved)
}

fn fire(
    cells: &mut [SurfaceTile],
    wet: &[bool],
    neighbors_of: &impl Fn(usize) -> [Option<usize>; 4],
    report: &mut SurfaceTick,
) {
    let sources: Vec<bool> = cells
        .iter_mut()
        .zip(wet)
        .map(|(tile, &was_wet)| {
            if was_wet {
                return false;
            }
            let burned = if tile.burning {
                tile.fuel.min(FUEL_BURN_PER_TICK)
            } else {
                0
            };
            tile.fuel -= burned;
            report.fuel_burned += u64::from(burned);
            burned != 0 || tile.lava != 0
        })
        .collect();
    for (i, tile) in cells.iter_mut().enumerate() {
        let next = !wet[i]
            && tile.fuel != 0
            && (sources[i] || neighbors_of(i).into_iter().flatten().any(|n| sources[n]));
        report.ignited += u32::from(!tile.burning && next);
        report.extinguished += u32::from(tile.burning && !next);
        tile.burning = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(elevation: i16, water: u16, lava: u16) -> SurfaceTile {
        SurfaceTile { elevation, water, lava, ..SurfaceTile::default() }
    }

    fn check_mass(tick: SurfaceTick) {
        assert_eq!(tick.rain_requested, tick.rain_added + tick.rain_rejected);
        assert_eq!(tick.water_before + tick.rain_added,
                   tick.water_after + tick.steam_generated + tick.water_evaporated);
        assert_eq!(tick.lava_before, tick.lava_after + tick.stone_generated);
        assert_eq!(tick.steam_generated, tick.stone_generated);
    }

    #[test]
    fn deterministic_weather_and_simulation_replay_conserve_mass() {
        let inputs: Vec<_> = (0..56usize)
            .map(|i| SurfaceTile {
                elevation: ((i * 113 + i / 7) % 19) as i16 - 9,
                water: if i % 7 == 0 { 100 } else { 0 },
                lava: if i % 5 == 0 { 50 } else { 0 },
                fuel: (i * 7 % 23) as u16,
                burning: i % 9 == 1,
                stone: 0,
            })
            .collect();
        let mut one = SurfaceGrid::new(8, 7, inputs.clone()).unwrap();
        let mut two = SurfaceGrid::new(8, 7, inputs).unwrap();
        for tick in 0..36 {
            let weather = Weather {
                rain_per_tile: if tick % 5 == 0 { 3 } else { 0 },
                evaporation_per_tile: tick % 3,
            };
            let stone_before: u64 = one.tiles().iter().map(|t| u64::from(t.stone)).sum();
            let fuel_before: u64 = one.tiles().iter().map(|t| u64::from(t.fuel)).sum();
            let report = one.step(weather);
            assert_eq!(report, two.step(weather));
            assert_eq!(one, two);
            check_mass(report);
            assert_eq!(stone_before + report.stone_generated,
                       one.tiles().iter().map(|t| u64::from(t.stone)).sum());
            assert_eq!(fuel_before - report.fuel_burned,
                       one.tiles().iter().map(|t| u64::from(t.fuel)).sum());
        }
    }

    #[test]
    fn flow_collision_reacts_after_transfer_and_never_moves_uphill() {
        let mut grid = SurfaceGrid::new(3, 1, vec![at(12, 12, 0), at(1, 0, 0), at(8, 0, 7)]).unwrap();
        let r = grid.step(Weather::default());
        check_mass(r);
        assert_eq!((r.water_moved, r.lava_moved), (12, 7));
        assert_eq!((r.stone_generated, r.steam_generated), (7, 7));
        assert_eq!(grid.tiles()[1].stone, 7);
        assert_eq!((grid.tiles()[1].water, grid.tiles()[1].lava), (5, 0));
        assert_eq!(grid.step(Weather::default()).water_moved, 0);
        assert_eq!(grid.tiles()[1].water, 5);
    }

    #[test]
    fn finite_capacity_conflicts_have_stable_ties_and_no_loss() {
        let mut g = SurfaceGrid::new(3, 1, vec![
            at(11, 8, 0), at(-4, FLUID_CAPACITY - 3, 0), at(8, 8, 0),
        ]).unwrap();
        let r = g.step(Weather::default());
        assert_eq!(r.water_moved, 3);
        assert_eq!(g.tiles().iter().map(|t| t.water).collect::<Vec<_>>(),
                   [6, FLUID_CAPACITY, 7]);
        check_mass(r);
        let r = g.step(Weather { rain_per_tile: 6, evaporation_per_tile: 2 });
        check_mass(r);
        assert_eq!((r.rain_requested, r.rain_added, r.rain_rejected, r.water_evaporated),
                   (18, 12, 6, 6));
    }

    #[test]
    fn reactions_are_bounded_by_both_liquids_and_available_stone_storage() {
        let mut tile = at(0, 10, 15);
        tile.stone = u16::MAX - 3;
        let mut grid = SurfaceGrid::new(1, 1, vec![tile]).unwrap();
        let r = grid.step(Weather { rain_per_tile: 1, evaporation_per_tile: 2 });
        check_mass(r);
        assert_eq!((r.steam_generated, r.stone_generated, r.water_evaporated), (3, 3, 2));
        assert_eq!((grid.tiles()[0].stone, grid.tiles()[0].water, grid.tiles()[0].lava),
                   (u16::MAX, 6, 12));
    }

    #[test]
    fn fire_depletes_fuel_does_not_chain_and_water_extinguishes() {
        let mut grid = SurfaceGrid::new(3, 1, vec![
            SurfaceTile { burning: true, fuel: 2, ..at(0, 0, 0) },
            SurfaceTile { fuel: 9, ..at(0, 0, 0) },
            SurfaceTile { fuel: 9, ..at(0, 0, 0) },
        ]).unwrap();
        let r = grid.step(Weather::default());
        assert_eq!((r.fuel_burned, r.ignited, r.extinguished), (2, 1, 1));
        assert!(!grid.tiles()[0].burning);
        assert!(grid.tiles()[1].burning);
        assert!(!grid.tiles()[2].burning);
        assert_eq!(grid.tiles()[1].fuel, 9);
        let r = grid.step(Weather { rain_per_tile: 2, evaporation_per_tile: 2 });
        check_mass(r);
        assert_eq!((r.fuel_burned, r.ignited, r.extinguished), (0, 0, 1));
        assert!(grid.tiles().iter().all(|t| !t.burning && t.water == 0));
    }

    #[test]
    fn dry_lava_ignites_adjacent_fuel_without_row_wrapping() {
        let mut grid = SurfaceGrid::new(2, 2, vec![
            at(0, 0, 0), at(0, 0, 8),
            SurfaceTile { fuel: 5, ..at(0, 0, 0) },
            SurfaceTile { fuel: 5, ..at(0, 0, 0) },
        ]).unwrap();
        let r = grid.step(Weather::default());
        check_mass(r);
        assert_eq!((r.lava_moved, r.ignited), (0, 1));
        assert!(!grid.tile(0, 1).unwrap().burning);
        assert!(grid.tile(1, 1).unwrap().burning);
        assert!(grid.tile(2, 0).is_none());
        assert!(grid.tile(0, 2).is_none());
    }

    #[test]
    fn no_boundary_leak_or_multicell_cascade_per_tick() {
        let mut grid = SurfaceGrid::new(3, 1, vec![at(3, 90, 0), at(2, 0, 0), at(1, 0, 0)]).unwrap();
        check_mass(grid.step(Weather::default()));
        assert_eq!(grid.tiles().iter().map(|t| t.water).collect::<Vec<_>>(), [58, 32, 0]);
        check_mass(grid.step(Weather::default()));
        assert_eq!(grid.tiles().iter().map(|t| t.water).collect::<Vec<_>>(), [26, 32, 32]);
        assert!(SurfaceGrid::new(0, 0, Vec::new()).is_none());
        assert!(SurfaceGrid::new(MAX_SURFACE_SIDE + 1, 1, Vec::new()).is_none());
        assert!(SurfaceGrid::new(2, 1, vec![at(0, 0, 0)]).is_none());
        assert!(SurfaceGrid::new(1, 1, vec![at(0, FLUID_CAPACITY + 1, 0)]).is_none());
    }

    #[test]
    fn reused_flow_deltas_reset_for_each_lane_and_after_resize() {
        let mut buffer = vec![887; 6];
        let capacity = buffer.capacity();
        // Fresh versus deliberately dirty scratch, then shrink and regrow.
        for n in [6, 2, 6] {
            let tiles: Vec<_> = (0..n)
                .map(|i| SurfaceTile {
                    elevation: 30 - i as i16 * 2,
                    water: if i == 0 { 80 } else { 0 },
                    lava: if n == 6 && i == 3 { 24 } else { 0 },
                    ..SurfaceTile::default()
                })
                .collect();
            let mut cold = tiles.clone();
            let mut warm = tiles;
            buffer.fill(-49);
            let a = step_topology(&mut cold, Weather::default(), |i| neighbors(i,n,1), |_,_| false);
            let b = step_topology_with_deltas(&mut warm, Weather::default(), |i| neighbors(i,n,1), |_,_| false, &mut buffer);
            assert_eq!((a, cold), (b, warm));
            assert_eq!(buffer.capacity(),capacity);
            if n == 2 {
                // Water really moved, but the last (lava) lane must be clear.
                assert_eq!((b.0.water_moved,b.0.lava_moved),(32,0));
                assert!(buffer.iter().all(|&x| x == 0));
            }
        }
    }

}
