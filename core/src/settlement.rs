//! First camp economy for the closed Surface Lab. This is a headless
//! simulation, not a settlement renderer or pathfinder for individual units.
//! Crop/wood stocks are finite economy resources derived from the lab's fuel
//! field, not physical fuel units. Harvest depletes their own ledger; terrain
//! fire loss reduces remaining economic stock. The camp never writes tiles.

use crate::{
    WADE_MAX,
    biome_field::Biome,
    surface_dynamics::SurfaceTile,
    surface_region::SurfaceRegion,
};

mod checkpoint;
pub use checkpoint::{SETTLEMENT_CHECKPOINT_BYTES, SettlementCheckpointError};

const RADIUS: u16 = 3;
const SIDE: usize = (2 * RADIUS + 1) as usize;
const CELLS: usize = SIDE * SIDE;
const CENTER: usize = CELLS / 2;
const FOUNDER_POP: u8 = 2;
const POP_PER_HOUSE: u8 = 2;
pub const MAX_HOUSES: u8 = 3;
pub const WOOD_PER_HOUSE: u16 = 12;
const SHELTER_SHALLOW_WATER: u16 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettlementError {
    OutsideLab,
    Impassable,
    WrongLab,
    NonconsecutiveTick,
    AlreadyOccupied,
    InsufficientFood,
}

/// Read-only assessment of the site and current gathering access, not the
/// outcome of the last turn or a prediction of the next turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampCondition {
    Safe,
    Flooded,
    Fire,
    Lava,
    /// The camp can gather something but currently has no stored food.
    StoresEmpty,
    Empty,
    NoStocks,
    RouteCut,
    Unavailable,
}

/// A diagnostic path to the first supplier selected by the camp's actual
/// gathering priority. Includes camp site and supplier. No unit moves
/// along it, and no claim is made about all suppliers used in a tick.
pub const MAX_CAMP_ROUTE_CELLS: usize = 1 + (2 * RADIUS * (RADIUS + 1)) as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampRoute {
    points: [(u16, u16); MAX_CAMP_ROUTE_CELLS],
    len: u8,
}

impl CampRoute {
    pub fn points(&self) -> &[(u16, u16)] { &self.points[..usize::from(self.len)] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampSupply {
    Open(CampRoute),
    NoStock,
    /// Some stock is reachable if only the water-depth constraint is removed.
    FloodCut,
    /// No path even if the water-depth constraint is removed.
    RouteCut,
    ShelterCap,
    /// Workable timber, held while known food cannot feed all residents.
    FoodFirst,
    SiteUnsafe,
    NoResidents,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampSupplyTraces {
    pub food: CampSupply,
    pub wood: CampSupply,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceLedger {
    pub initial: u16,
    pub remaining: u16,
    pub lost_to_terrain: u16,
    pub harvested: u16,
    pub stored: u16,
    pub used: u16,
}

impl ResourceLedger {
    pub fn balanced(self) -> bool {
        let n = u32::from;
        n(self.initial) == n(self.remaining) + n(self.lost_to_terrain) + n(self.harvested)
            && n(self.harvested) == n(self.stored) + n(self.used)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettlementLedger {
    pub food: ResourceLedger,
    pub wood: ResourceLedger,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettlementTick {
    pub site_safe: bool,
    pub gathered_food: u16,
    pub gathered_wood: u16,
    pub fed: u8,
    pub deaths: u8,
    pub births: u8,
    pub built_house: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stock {
    initial: u16,
    lost: u16,
    gathered: u16,
}

impl Stock {
    fn remaining(self) -> u16 {
        self.initial - self.lost - self.gathered
    }

    fn observed_loss(self, live_capacity: u16) -> u16 {
        // Fire can remove only material that has not already been taken.
        self.initial.saturating_sub(live_capacity)
            .min(self.initial - self.gathered).max(self.lost)
    }

    fn observe(&mut self, live_capacity: u16) {
        self.lost = self.observed_loss(live_capacity);
    }

    fn available_at(self, live_capacity: u16) -> u16 {
        self.initial - self.gathered - self.observed_loss(live_capacity)
    }

    fn take(&mut self, limit: u16) -> u16 {
        let n = self.remaining().min(limit);
        self.gathered += n;
        n
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SiteCell {
    x: u16,
    y: u16,
    biome: Biome,
    activation: SurfaceTile,
    food: Stock,
    wood: Stock,
}

/// One settlement at a fixed site. At most 25 cells contribute stock,
/// reached through safe four-connected tiles within the three-tile radius.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settlement {
    site: (u16, u16),
    origin: (u16, u16),
    tick: u64,
    cells: [Option<SiteCell>; CELLS],
    population: u8,
    houses: u8,
    food_used: u16,
}

fn can_feed_all(population: u8, stores: u16, accessible_food: u16) -> bool {
    stores.saturating_add(accessible_food) >= u16::from(population)
}

fn passable(tile: &SurfaceTile) -> bool {
    tile.water <= u16::from(WADE_MAX) && tile.lava == 0 && !tile.burning
}

pub(crate) fn capacity(biome: Biome, tile: &SurfaceTile) -> (u16, u16) {
    let food = match biome {
        Biome::Grass => tile.fuel / 3,
        Biome::Forest => tile.fuel / 8,
        _ => 0,
    };
    let wood = if biome == Biome::Forest { tile.fuel / 3 } else { 0 };
    (food, wood)
}

/// Read-only requirements at a safe abandoned camp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FounderMeals {
    pub missing: u16,
    pub water_cut: bool,
}

impl Settlement {
    /// Initialize stocks from the actual activation baseline, then account
    /// immediately for any fire damage between activation and founding.
    pub fn found(region: &SurfaceRegion, x: u16, y: u16) -> Result<Self, SettlementError> {
        if !passable(region.tile(x, y).ok_or(SettlementError::OutsideLab)?) {
            return Err(SettlementError::Impassable);
        }

        let mut camp = Self::from_baseline(region, x, y);
        camp.observe_terrain(region, false);
        Ok(camp)
    }

    fn from_baseline(region: &SurfaceRegion, x: u16, y: u16) -> Self {
        let cells = std::array::from_fn(|i| {
            let dx = (i % SIDE) as i16 - RADIUS as i16;
            let dy = (i / SIDE) as i16 - RADIUS as i16;
            if dx.unsigned_abs() + dy.unsigned_abs() > RADIUS {
                return None;
            }
            let px = x.checked_add_signed(dx)?;
            let py = y.checked_add_signed(dy)?;
            let biome = region.baseline_biome(px, py)?;
            let activation = *region.baseline_tile(px, py)?;
            let (food, wood) = capacity(biome, &activation);
            Some(SiteCell {
                x: px, y: py, biome, activation,
                food: Stock { initial: food, ..Stock::default() },
                wood: Stock { initial: wood, ..Stock::default() },
            })
        });
        Self {
            site: (x, y), origin: region.origin(), tick: region.tick_count(),
            cells, population: FOUNDER_POP, houses: 0, food_used: 0,
        }
    }

    /// Distinguishes a shortage reachable now from one that water alone
    /// explains. This is not a prediction of the effect of any Drain action.
    pub fn founder_meals(&self, region: &SurfaceRegion) -> Option<FounderMeals> {
        let live = self.reoccupation_tiles(region).ok()?;
        let (missing, _) = self.reoccupation_meal_plan(live, false);
        let water_cut = missing > 0 && self.reoccupation_meal_plan(live, true).0 == 0;
        Some(FounderMeals { missing, water_cut })
    }

    fn reoccupation_tiles<'a>(&self, region: &'a SurfaceRegion)
        -> Result<[Option<&'a SurfaceTile>; CELLS], SettlementError>
    {
        if !self.lab_matches(region) { return Err(SettlementError::WrongLab); }
        if self.tick != region.tick_count() { return Err(SettlementError::NonconsecutiveTick); }
        if self.population != 0 { return Err(SettlementError::AlreadyOccupied); }
        let live = self.cells.map(|cell| cell.and_then(|cell| region.tile(cell.x, cell.y)));
        if !live[CENTER].is_some_and(passable) { return Err(SettlementError::Impassable); }
        Ok(live)
    }

    fn reoccupation_meal_plan(&self, live: [Option<&SurfaceTile>; CELLS], ignore_water: bool)
        -> (u16, [u16; CELLS])
    {
        let reachable = Self::gathering_routes(live.map(|tile| tile.is_some_and(|tile| {
            let mut walkable = *tile;
            if ignore_water { walkable.water = 0; }
            passable(&walkable)
        })));
        let mut missing = u16::from(FOUNDER_POP).saturating_sub(self.ledger().food.stored);
        let mut take = [0; CELLS];
        for (i, cell) in self.cells.iter().enumerate() {
            if missing == 0 { break; }
            if !reachable[i] { continue; }
            if let (Some(cell), Some(tile)) = (cell, live[i]) {
                take[i] = missing.min(cell.food.available_at(capacity(cell.biome, tile).0));
                missing -= take[i];
            }
        }
        (missing, take)
    }

    /// Explicitly reopen the same abandoned site with two founders. Charge
    /// their first meals against real local stores and reachable finite forage;
    /// retain all previous structures and depletion. Rejection is atomic.
    pub fn reoccupy(&mut self, region: &SurfaceRegion) -> Result<(), SettlementError> {
        let (missing, take) = self.reoccupation_meal_plan(self.reoccupation_tiles(region)?, false);
        if missing != 0 { return Err(SettlementError::InsufficientFood); }
        self.observe_terrain(region, false);
        for (cell, amount) in self.cells.iter_mut().zip(take) {
            if let Some(cell) = cell {
                let taken = cell.food.take(amount);
                debug_assert_eq!(taken, amount);
            }
        }
        self.food_used += u16::from(FOUNDER_POP);
        self.population = FOUNDER_POP;
        debug_assert!(self.validate());
        Ok(())
    }

    pub fn site(&self) -> (u16, u16) { self.site }
    pub fn tick_count(&self) -> u64 { self.tick }
    pub fn population(&self) -> u8 { self.population }

    /// Stored meals needed to support one more resident at current housing.
    /// This is a threshold, not a prediction of safety, timing, or birth.
    pub fn next_resident_food_requirement(&self) -> Option<u16> {
        let beds = FOUNDER_POP + self.houses * POP_PER_HOUSE;
        (self.population > 0 && self.population < beds)
            .then(|| (u16::from(self.population) + 1) * 3)
    }
    pub fn houses(&self) -> u8 { self.houses }

    // Shelter gives a foothold in shallow water, not a bridge through
    // flooded fields or permission to work on the flooded site itself.
    fn shelter_food_access(&self, site: &SurfaceTile) -> bool {
        self.houses > 0 && site.water > u16::from(WADE_MAX)
            && site.water <= SHELTER_SHALLOW_WATER && site.lava == 0 && !site.burning
    }

    /// Inspect live tiles at the camp's current tick, including paused brush
    /// edits. Precedence: wrong lab/tick; site lava, flames, or deep water;
    /// no residents; no useful field stock; all such stock cut off; no
    /// stored food; safe. Wood only counts if another shelter can be built.
    /// A cut route is diagnosed using the same four-connected traversal as
    /// gathering. No history is advanced and no stock ledger is changed.
    pub fn condition(&self, region: &SurfaceRegion) -> CampCondition {
        use CampCondition::*;
        if !self.lab_matches(region) || self.tick != region.tick_count() {
            return Unavailable;
        }
        let Some(site) = region.tile(self.site.0, self.site.1) else { return Unavailable; };
        if site.lava > 0 { return Lava; }
        if site.burning { return Fire; }
        if site.water > u16::from(WADE_MAX) { return Flooded; }
        if self.population == 0 { return Empty; }

        let eligible = self.cells.map(|cell| cell.and_then(|cell| region.tile(cell.x, cell.y))
            .is_some_and(passable));
        let reachable = Self::gathering_routes(eligible);
        let mut any_stock = false;
        for (i, cell) in self.cells.iter().enumerate() {
            let Some(cell) = cell else { continue; };
            let Some(tile) = region.tile(cell.x, cell.y) else { return Unavailable; };
            let (food, wood) = capacity(cell.biome, tile);
            let useful = cell.food.available_at(food) > 0
                || (self.houses < MAX_HOUSES && cell.wood.available_at(wood) > 0);
            if useful && reachable[i] {
                return if self.ledger().food.stored == 0 { StoresEmpty } else { Safe };
            }
            any_stock |= useful;
        }
        if any_stock { RouteCut } else { NoStocks }
    }

    /// Describe paused/live route access without advancing the camp or
    /// mutating the economy. Uses the same traversal and gathering priority
    /// as gathering; endpoint capacities account for fire losses immediately.
    /// FoodFirst assesses present supply, not future weather or a Step outcome.
    pub fn supply_traces(&self, region: &SurfaceRegion) -> CampSupplyTraces {
        use CampSupply::*;
        let both = |state| CampSupplyTraces { food: state, wood: state };
        if !self.lab_matches(region) || self.tick != region.tick_count() {
            return both(Unavailable);
        }
        let Some(site) = region.tile(self.site.0, self.site.1) else { return both(Unavailable); };
        let sheltered = self.shelter_food_access(site);
        if !passable(site) && !sheltered { return both(SiteUnsafe); }
        if self.population == 0 { return both(NoResidents); }

        let live = self.cells.map(|cell| cell.and_then(|cell| region.tile(cell.x, cell.y)));
        let mut open = live.map(|tile| tile.is_some_and(passable));
        open[CENTER] |= sheltered;
        let routes = Self::gathering_parents(open);
        let no_water_limits = Self::gathering_parents(live.map(|tile|
            tile.is_some_and(|tile| tile.lava == 0 && !tile.burning)));
        let available = core::array::from_fn::<_, CELLS, _>(|i| {
            let (Some(cell), Some(tile)) = (self.cells[i], live[i]) else { return (0, 0); };
            let (food, wood) = capacity(cell.biome, tile);
            let field_food = if sheltered && i == CENTER { 0 } else { cell.food.available_at(food) };
            (field_food, cell.wood.available_at(wood))
        });
        let pressure = self.stocks_in_fire_path(region);
        let trace = |wood: bool| {
            if let Some(i) = (0..CELLS).find(|&i| {
                let (food, timber) = available[i];
                pressure[i] && routes[i].is_some() && (if wood { timber } else { food }) != 0
            }) {
                return Open(self.route_points(&routes, i));
            }
            let mut has_stock = false;
            let mut water_can_explain_cut = false;
            for (i, &(food, timber)) in available.iter().enumerate() {
                if (if wood { timber } else { food }) == 0 { continue; }
                has_stock = true;
                if routes[i].is_some() { return Open(self.route_points(&routes, i)); }
                water_can_explain_cut |= no_water_limits[i].is_some();
            }
            if !has_stock { NoStock } else if water_can_explain_cut { FloodCut } else { RouteCut }
        };
        let wood = if sheltered { SiteUnsafe } else if self.houses == MAX_HOUSES { ShelterCap } else { trace(true) };
        let wood = if matches!(wood, Open(_)) {
            let accessible_food = available.iter().zip(&routes)
                .filter(|(_, route)| route.is_some()).map(|(&(food, _), _)| food).sum();
            if can_feed_all(self.population, self.ledger().food.stored, accessible_food) {
                wood
            } else {
                FoodFirst
            }
        } else {
            wood
        };
        CampSupplyTraces { food: trace(false), wood }
    }

    // Order real reachable dry field stocks ahead of safe stocks when a current
    // dry burning/lava neighbor can spread fire. This is not a forecast of
    // the next weather edit. Resource loss is still owned by the Surface Lab.
    fn stocks_in_fire_path(&self, region: &SurfaceRegion) -> [bool; CELLS] {
        self.cells.map(|cell| {
            let Some(cell) = cell else { return false; };
            if cell.food.remaining() == 0 && cell.wood.remaining() == 0 { return false; }
            let Some(tile)=region.tile(cell.x,cell.y) else { return false; };
            if tile.water != 0 || tile.fuel == 0 || !passable(tile) { return false; }
            let (x,y)=(cell.x,cell.y);
            Self::direct_heat(region, x, y)
        })
    }

    /// Live occupied and otherwise passable camp whose expansion is on hold.
    /// This does not promise an immediate build or birth when heat clears.
    pub fn heat_holds_expansion(&self, region: &SurfaceRegion) -> bool {
        self.tick == region.tick_count()
            && region.tile(self.site.0,self.site.1).is_some_and(|site| self.heat_hold_at(region, site))
            && self.lab_matches(region)
    }

    fn heat_hold_at(&self, region: &SurfaceRegion, site: &SurfaceTile) -> bool {
        self.population > 0 && passable(site)
            && (self.houses < MAX_HOUSES || self.next_resident_food_requirement().is_some())
            && Self::direct_heat(region, self.site.0, self.site.1)
    }

    // Only live orthogonal heat can hold off expansion; no diagonal forecast.
    fn direct_heat(region: &SurfaceRegion, x: u16, y: u16) -> bool {
        [
            x.checked_sub(1).map(|x| (x,y)),
            x.checked_add(1).map(|x| (x,y)),
            y.checked_sub(1).map(|y| (x,y)),
            y.checked_add(1).map(|y| (x,y)),
        ].into_iter().flatten().any(|(x,y)| region.tile(x,y).is_some_and(|source|
            source.water == 0 && (source.lava != 0 || (source.burning && source.fuel != 0))))
    }

    fn route_points(&self, parents: &[Option<usize>; CELLS], mut index: usize) -> CampRoute {
        let mut points = [(0, 0); MAX_CAMP_ROUTE_CELLS];
        let mut len = 0;
        loop {
            let cell = self.cells[index].expect("reachable cells are in camp");
            points[len] = (cell.x, cell.y);
            len += 1;
            if index == CENTER { break; }
            index = parents[index].expect("route must reach camp");
        }
        points[..len].reverse();
        CampRoute { points, len: len as u8 }
    }

    fn lab_matches(&self, region: &SurfaceRegion) -> bool {
        region.origin() == self.origin && self.cells.iter().flatten().all(|cell| {
            region.baseline_biome(cell.x, cell.y) == Some(cell.biome)
                && region.baseline_tile(cell.x, cell.y) == Some(&cell.activation)
        })
    }

    /// Consume one already-completed Surface Lab tick. Rejected calls make
    /// no mutation; polling and rendering cannot advance the economy.
    pub fn step(&mut self, region: &SurfaceRegion) -> Result<SettlementTick, SettlementError> {
        if !self.lab_matches(region) {
            return Err(SettlementError::WrongLab);
        }
        if self.tick.checked_add(1) != Some(region.tick_count()) {
            return Err(SettlementError::NonconsecutiveTick);
        }
        self.tick = region.tick_count();
        let site = region.tile(self.site.0,self.site.1).expect("matched settlement site");
        let sheltered = self.shelter_food_access(site);
        let reachable = self.observe_terrain(region, sheltered);
        let mut report = SettlementTick { site_safe: passable(site), ..SettlementTick::default() };
        if self.population == 0 {
            return Ok(report);
        }

        let opening = self.ledger();
        if report.site_safe || sheltered {
            let people = u16::from(self.population);
            let food_goal = if sheltered { people.saturating_sub(opening.food.stored) } else { people * 3 };
            let pressure = self.stocks_in_fire_path(region);
            // Save threatened forage first; retain stable row-major ties
            // within each group. Capacity and gathering quota are unchanged.
            for urgent in [true,false] {
                for (i, cell) in self.cells.iter_mut().enumerate() {
                    if !reachable[i] || pressure[i] != urgent || (sheltered && i == CENTER) { continue; }
                    if let Some(cell) = cell {
                        report.gathered_food += cell.food.take(food_goal - report.gathered_food);
                    }
                }
            }
            // Confirm everyone can eat before committing work to shelters.
            if report.site_safe && can_feed_all(self.population, opening.food.stored, report.gathered_food) {
                // Leave timber in the forest when already covered by stores.
                let remaining = u16::from(MAX_HOUSES - self.houses) * WOOD_PER_HOUSE;
                let goal = remaining.saturating_sub(opening.wood.stored).min(u16::from(self.population) * 2);
                // Rescue usable timber from threatened groves first, but
                // never exceed the existing work budget or shelter demand.
                for urgent in [true, false] {
                    for (i, cell) in self.cells.iter_mut().enumerate() {
                        if !reachable[i] || pressure[i] != urgent { continue; }
                        if let Some(cell) = cell {
                            report.gathered_wood += cell.wood.take(goal - report.gathered_wood);
                        }
                    }
                }
            }
        }

        let food = opening.food.stored + report.gathered_food;
        report.fed = food.min(u16::from(self.population)) as u8;
        report.deaths = self.population - report.fed;
        self.food_used += u16::from(report.fed);
        self.population = report.fed;

        // Feed and bank supplies as usual; never spend timber or add
        // residents beside a live heat source. Re-evaluate on each Step.
        if report.site_safe && self.population > 0
            && !self.heat_hold_at(region, site)
        {
            let ledger = self.ledger();
            if report.deaths == 0 && self.houses < MAX_HOUSES && ledger.wood.stored >= WOOD_PER_HOUSE {
                self.houses += 1;
                report.built_house = true;
            }
            if self.tick.is_multiple_of(4) && self.next_resident_food_requirement()
                .is_some_and(|required| ledger.food.stored >= required)
            {
                self.population += 1;
                report.births = 1;
            }
        }
        debug_assert!(self.validate());
        Ok(report)
    }

    fn observe_terrain(&mut self, region: &SurfaceRegion, sheltered: bool) -> [bool; CELLS] {
        let mut eligible = [false; CELLS];
        for (i, cell) in self.cells.iter_mut().enumerate() {
            if let Some(cell) = cell {
                let live = region.tile(cell.x, cell.y).expect("checked exact region");
                let (food, wood) = capacity(cell.biome, live);
                cell.food.observe(food);
                cell.wood.observe(wood);
                eligible[i] = passable(live);
            }
        }

        eligible[CENTER] |= sheltered;
        Self::gathering_routes(eligible)
    }

    fn gathering_routes(eligible: [bool; CELLS]) -> [bool; CELLS] {
        Self::gathering_parents(eligible).map(|parent| parent.is_some())
    }

    fn gathering_parents(eligible: [bool; CELLS]) -> [Option<usize>; CELLS] {
        let mut seen = [None; CELLS];
        if !eligible[CENTER] { return seen; }
        let mut queue = [0; CELLS];
        let (mut head, mut tail) = (0, 1);
        queue[0] = CENTER;
        seen[CENTER] = Some(CENTER);
        while head < tail {
            let i = queue[head];
            head += 1;
            let neighbors = [
                (i % SIDE > 0).then(|| i - 1),
                (i % SIDE < SIDE - 1).then(|| i + 1),
                (i >= SIDE).then(|| i - SIDE),
                (i < CELLS - SIDE).then(|| i + SIDE),
            ];
            for next in neighbors.into_iter().flatten() {
                if eligible[next] && seen[next].is_none() {
                    seen[next] = Some(i);
                    queue[tail] = next;
                    tail += 1;
                }
            }
        }
        seen
    }

    pub fn ledger(&self) -> SettlementLedger {
        fn add(dst: &mut ResourceLedger, src: Stock) {
            dst.initial += src.initial;
            dst.remaining += src.remaining();
            dst.lost_to_terrain += src.lost;
            dst.harvested += src.gathered;
        }
        let mut ledger = SettlementLedger::default();
        for cell in self.cells.iter().flatten() {
            add(&mut ledger.food, cell.food);
            add(&mut ledger.wood, cell.wood);
        }
        ledger.food.used = self.food_used;
        ledger.wood.used = u16::from(self.houses) * WOOD_PER_HOUSE;
        ledger.food.stored = ledger.food.harvested - ledger.food.used;
        ledger.wood.stored = ledger.wood.harvested - ledger.wood.used;
        ledger
    }

    pub fn validate(&self) -> bool {
        self.houses <= MAX_HOUSES
            && self.population <= FOUNDER_POP + self.houses * POP_PER_HOUSE
            && self.cells.iter().flatten().all(|cell| {
                let bounded = |stock: Stock| {
                    u32::from(stock.lost) + u32::from(stock.gathered) <= u32::from(stock.initial)
                };
                bounded(cell.food) && bounded(cell.wood)
            })
            && {
                let (food, wood) = self.cells.iter().flatten().fold((0u32, 0u32), |(food, wood), cell| {
                    (food + u32::from(cell.food.gathered), wood + u32::from(cell.wood.gathered))
                });
                u32::from(self.food_used) <= food
                    && u32::from(self.houses) * u32::from(WOOD_PER_HOUSE) <= wood
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        surface_dynamics::Weather,
        surface_region::SurfaceInput,
        terrain_edits::TerrainEdits,
    };

    const X: u16 = 80;
    const Y: u16 = 80;

    fn painted(seed: u64, center: (u16, u16), biome: Biome) -> SurfaceRegion {
        let mut terrain = TerrainEdits::new(seed);
        let (x, y) = center;
        let x0 = x.saturating_sub(5);
        let y0 = y.saturating_sub(5);
        let x1 = (x + 5).min(511);
        let y1 = (y + 5).min(511);
        terrain.paint((y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x,y))), biome).unwrap();
        SurfaceRegion::new(&terrain, x, y).unwrap()
    }

    #[test]
    fn founder_water_cut_requires_enough_meals_without_ignoring_fire_or_lava() {
        let mut terrain = TerrainEdits::new(77);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        terrain.paint([(X-1,Y),(X+1,Y)], Biome::Grass).unwrap();
        let dry = SurfaceRegion::new(&terrain,X,Y).unwrap();
        let mut camp = Settlement::found(&dry,X,Y).unwrap();
        camp.population = 0;
        camp.food_used = camp.cells.iter_mut().flatten().map(|cell| {
            let keep = u16::from(cell.y == Y && cell.x.abs_diff(X) == 1);
            cell.food.take(cell.food.remaining() - keep)
        }).sum();
        assert!(camp.validate());
        let before = camp.checkpoint_bytes();
        for blocker in [None, Some(SurfaceInput::Ignite), Some(SurfaceInput::Lava)] {
            let mut lab = dry.clone();
            assert_eq!(lab.inject(X-1,Y,SurfaceInput::Water,40).unwrap().accepted,40);
            if let Some(kind) = blocker {
                assert_eq!(lab.inject(X+1,Y,kind,1).unwrap().accepted,1);
            }
            let preview = camp.founder_meals(&lab).unwrap();
            assert_eq!(preview.water_cut, blocker.is_none());
            assert_eq!(preview.missing, if blocker.is_none() {1} else {2});
            let before_region = lab.clone();
            assert_eq!(camp.reoccupy(&lab),Err(SettlementError::InsufficientFood));
            assert_eq!(camp.checkpoint_bytes(),before);
            assert_eq!(lab,before_region);
        }
    }

    #[test]
    fn abandoned_camp_previews_and_charges_the_same_reachable_founder_meals() {
        let mut terrain = TerrainEdits::new(77);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        terrain.paint([(X+1,Y)], Biome::Grass).unwrap();
        let mut lab = SurfaceRegion::new(&terrain, X, Y).unwrap();
        for remaining in [1u16, 2] {
            let mut camp = Settlement::found(&lab, X, Y).unwrap();
            // Prepared spent camp with exactly one or two meals left on
            // the adjacent field and none in the store.
            camp.population = 0;
            let mut used = 0;
            for cell in camp.cells.iter_mut().flatten() {
                let keep = if (cell.x,cell.y) == (X+1,Y) { remaining } else { 0 };
                let prior = cell.food.remaining().checked_sub(keep).unwrap();
                used += cell.food.take(prior);
            }
            camp.food_used = used;
            assert!(camp.validate());
            let before = camp.checkpoint_bytes();
            assert_eq!(camp.ledger().food.stored, 0);
            assert_eq!(camp.founder_meals(&lab), Some(FounderMeals {missing: 2-remaining, water_cut: false}));
            assert_eq!(camp.checkpoint_bytes(), before);
            if remaining == 1 {
                assert_eq!(camp.reoccupy(&lab), Err(SettlementError::InsufficientFood));
                assert_eq!(camp.checkpoint_bytes(), before);
            } else {
                assert_eq!(camp.reoccupy(&lab), Ok(()));
                assert_eq!(camp.population(), 2);
                assert_eq!(camp.ledger().food.stored, 0);
                assert_eq!(camp.ledger().food.remaining, 0);
                assert_eq!(camp.ledger().food.used, used+2);
            }
        }
        let mut camp = Settlement::found(&lab,X,Y).unwrap();
        camp.population = 0;
        lab.inject(X,Y,SurfaceInput::Water,40).unwrap();
        assert_eq!(camp.founder_meals(&lab),None);
        assert_eq!(camp.reoccupy(&lab),Err(SettlementError::Impassable));
    }

    #[test]
    fn inspection_reads_paused_hazards_and_does_not_consume_stocks() {
        use CampCondition::*;
        let mut lab = painted(14, (X,Y), Biome::Forest);
        let mut camp = Settlement::found(&lab, X, Y).unwrap();
        assert_eq!(camp.condition(&lab), StoresEmpty);
        lab.step(Weather::default()).unwrap();
        assert_eq!(camp.condition(&lab), Unavailable);
        camp.step(&lab).unwrap();
        assert_eq!(camp.condition(&lab), Safe);
        let pristine = camp.checkpoint_bytes();
        let mut flooded = lab.clone();
        flooded.rain(X, Y, 40).unwrap();
        assert_eq!(camp.condition(&flooded), Flooded);
        let mut burning = lab.clone();
        burning.inject(X, Y, SurfaceInput::Ignite, 1).unwrap();
        assert_eq!(camp.condition(&burning), Fire);
        lab.inject(X, Y, SurfaceInput::Lava, 12).unwrap();
        assert_eq!(camp.condition(&lab), Lava);
        assert_eq!(camp.checkpoint_bytes(), pristine);
        assert_eq!(camp.condition(&painted(14, (X,Y), Biome::Grass)), Unavailable);
    }

    #[test]
    fn route_cut_requires_live_stocks_and_no_reachable_stock() {
        use CampCondition::*;
        let mut terrain = TerrainEdits::new(77);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        let lab = SurfaceRegion::new(&terrain, X, Y).unwrap();
        let mut empty = Settlement::found(&lab, X, Y).unwrap();
        assert_eq!(empty.condition(&lab), NoStocks);
        empty.population = 0;
        assert_eq!(empty.condition(&lab), Empty);

        terrain.paint([(X+1,Y+1),(X+2,Y+1)], Biome::Forest).unwrap();
        let mut lab = SurfaceRegion::new(&terrain, X, Y).unwrap();
        let camp = Settlement::found(&lab, X, Y).unwrap();
        assert_eq!(camp.condition(&lab), StoresEmpty);
        for (x,y) in [(X-1,Y),(X+1,Y),(X,Y-1)] {
            lab.inject(x, y, SurfaceInput::Water, 40).unwrap();
        }
        // The dry south approach still reaches both trees.
        assert_eq!(camp.condition(&lab), StoresEmpty);
        lab.inject(X, Y+1, SurfaceInput::Water, 40).unwrap();
        assert!(passable(lab.tile(X+1,Y+1).unwrap()));
        assert_eq!(camp.condition(&lab), RouteCut);
        assert_eq!(camp.tick_count(), 0);
        assert_eq!(camp.ledger().wood.harvested, 0);
    }

    #[test]
    fn supply_trace_follows_first_row_major_stock_even_when_nearer_food_exists() {
        use CampSupply::*;
        let mut terrain = TerrainEdits::new(77);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        terrain.paint([(X,Y-2),(X,Y)], Biome::Grass).unwrap();
        terrain.paint([(X+2,Y)], Biome::Forest).unwrap();
        let mut lab = SurfaceRegion::new(&terrain, X, Y).unwrap();
        let mut camp = Settlement::found(&lab, X, Y).unwrap();
        let pristine = camp.checkpoint_bytes();
        let traces = camp.supply_traces(&lab);
        let Open(food) = traces.food else { panic!("missing food trace"); };
        let Open(wood) = traces.wood else { panic!("missing wood trace"); };
        assert_eq!(food.points(), &[(X,Y),(X,Y-1),(X,Y-2)]);
        assert_eq!(wood.points(), &[(X,Y),(X+1,Y),(X+2,Y)]);
        assert_eq!(traces,camp.supply_traces(&lab));
        assert_eq!(camp.checkpoint_bytes(), pristine);
        lab.step(Weather::default()).unwrap();
        assert_eq!(camp.supply_traces(&lab).food, Unavailable);
        let first_food = camp.cells[CENTER-2*SIDE].unwrap().food.gathered;
        let next_food = camp.cells[CENTER].unwrap().food.gathered;
        let report = camp.step(&lab).unwrap();
        assert_eq!(camp.cells[CENTER-2*SIDE].unwrap().food.gathered - first_food, report.gathered_food);
        assert_eq!(camp.cells[CENTER].unwrap().food.gathered,next_food);
    }

    #[test]
    fn supply_trace_distinguishes_water_and_hazard_cuts_from_absent_stock() {
        use CampSupply::*;
        let mut terrain = TerrainEdits::new(77);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        let barren = SurfaceRegion::new(&terrain,X,Y).unwrap();
        let camp = Settlement::found(&barren,X,Y).unwrap();
        assert_eq!(camp.supply_traces(&barren),CampSupplyTraces {food:NoStock,wood:NoStock});
        terrain.paint([(X+2,Y)], Biome::Forest).unwrap();
        let mut wet = SurfaceRegion::new(&terrain,X,Y).unwrap();
        let mut hot = wet.clone();
        let camp = Settlement::found(&wet,X,Y).unwrap();
        for (x,y) in [(X-1,Y),(X+1,Y),(X,Y-1),(X,Y+1)] {
            wet.inject(x,y,SurfaceInput::Water,40).unwrap();
            hot.inject(x,y,SurfaceInput::Lava,40).unwrap();
        }
        assert_eq!(camp.supply_traces(&wet),CampSupplyTraces {food:FloodCut,wood:FloodCut});
        assert_eq!(camp.supply_traces(&hot),CampSupplyTraces {food:RouteCut,wood:RouteCut});
        assert_eq!(camp.ledger().wood.harvested,0);
    }

    #[test]
    fn shelters_cost_wood_and_stock_cannot_be_created_in_long_seeded_replays() {
        for seed in [0, 1, 123, 991, u64::MAX] {
            let mut a = painted(seed, (X,Y), Biome::Forest);
            let mut b = a.clone();
            let mut ca = Settlement::found(&a,X,Y).unwrap();
            let mut cb = Settlement::found(&b,X,Y).unwrap();
            let mut houses = 0;
            let mut births = 0;
            for i in 1..=320 {
                let weather = if (90..120).contains(&i) {
                    Weather { rain_per_tile: 9, evaporation_per_tile: 0 }
                } else {
                    Weather { rain_per_tile: 0, evaporation_per_tile: 3 }
                };
                a.step(weather).unwrap();
                b.step(weather).unwrap();
                let ra = ca.step(&a).unwrap();
                assert_eq!(ra, cb.step(&b).unwrap());
                assert_eq!(ca, cb);
                assert!(ca.validate());
                houses += u8::from(ra.built_house);
                births += ra.births;
                assert_eq!(ca.houses(), houses);
                assert_eq!(ca.ledger().wood.used, u16::from(houses) * WOOD_PER_HOUSE);
                assert_eq!(ca.tick_count(), i);
            }
            assert!(houses > 0);
            assert!(births > 0);
            // Population is not sustained indefinitely by invisible stock.
            assert_eq!(ca.population(), 0);
        }
    }

    #[test]
    fn camps_harvest_only_timber_they_can_build_with() {
        let dry = Weather { rain_per_tile: 0, evaporation_per_tile: 3 };
        let cap = u16::from(MAX_HOUSES) * WOOD_PER_HOUSE;
        let mut reached_cap = 0;
        for seed in [0, 1, 123, 991, u64::MAX] {
            let mut lab = painted(seed, (X, Y), Biome::Forest);
            let mut camp = Settlement::found(&lab, X, Y).unwrap();
            for _ in 0..40 {
                lab.step(dry).unwrap();
                camp.step(&lab).unwrap();
                let wood = camp.ledger().wood;
                assert!(wood.balanced());
                assert!(wood.harvested <= cap, "seed {seed} gathered unusable timber");
                if camp.houses() == MAX_HOUSES {
                    assert!(camp.population() > 0);
                    assert_eq!((wood.harvested, wood.used, wood.stored), (cap, cap, 0));
                    reached_cap += 1;
                    // Represent a legitimate pre-budget save with one excess
                    // unit already harvested under the old rule.
                    let extra = camp.cells.iter_mut().flatten()
                        .find(|cell| cell.wood.remaining() > 0).unwrap();
                    assert_eq!(extra.wood.take(1), 1);
                    let bytes = camp.checkpoint_bytes();
                    let mut reopened = SurfaceRegion::from_checkpoint(seed, &lab.checkpoint()).unwrap();
                    let mut restored = Settlement::from_checkpoint_bytes(&reopened, &bytes).unwrap();
                    assert_eq!(bytes, restored.checkpoint_bytes());
                    for _ in 0..3 {
                        lab.step(dry).unwrap();
                        reopened.step(dry).unwrap();
                        let actual = camp.step(&lab).unwrap();
                        assert_eq!(actual.gathered_wood, 0);
                        assert_eq!(actual, restored.step(&reopened).unwrap());
                        assert_eq!(camp.checkpoint_bytes(), restored.checkpoint_bytes());
                        assert!(camp.ledger().wood.balanced());
                        assert_eq!(camp.ledger().wood.stored, 1);
                    }
                    break;
                }
            }
        }
        assert!(reached_cap > 0, "test must reach the final shelter");
    }

    #[test]
    fn settlement_suspends_wood_harvest_when_a_real_food_route_is_flooded() {
        const SEED: u64 = 1;
        let mut terrain = TerrainEdits::new(SEED);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        terrain.paint([(X+1,Y)], Biome::Forest).unwrap();
        terrain.paint([(X-2,Y)], Biome::Grass).unwrap();
        let mut lab = SurfaceRegion::new(&terrain, X, Y).unwrap();
        assert_eq!(lab.inject(X+1,Y,SurfaceInput::Ignite,1).unwrap().accepted, 1);
        while lab.tile(X+1,Y).unwrap().fuel > 14 {
            lab.step(Weather::default()).unwrap();
        }
        assert_eq!(lab.inject(X+1,Y,SurfaceInput::Water,1).unwrap().accepted, 1);
        lab.step(Weather { rain_per_tile: 0, evaporation_per_tile: 64 }).unwrap();
        assert!(passable(lab.tile(X+1,Y).unwrap()));
        assert_eq!(capacity(Biome::Forest,lab.tile(X+1,Y).unwrap()).0,1);
        assert_eq!(lab.inject(X-2,Y,SurfaceInput::Water,40).unwrap().accepted, 40);

        let camp = Settlement::found(&lab, X, Y).unwrap();
        let bytes = camp.checkpoint_bytes();
        let saved = lab.checkpoint();
        assert!(matches!(camp.supply_traces(&lab).food, CampSupply::Open(_)));
        assert_eq!(camp.supply_traces(&lab).wood, CampSupply::FoodFirst);
        assert_eq!(camp.checkpoint_bytes(), bytes);
        assert_eq!(lab.checkpoint(), saved);
        let mut reopened = SurfaceRegion::from_checkpoint(SEED, &saved).unwrap();
        let mut stranded = Settlement::from_checkpoint_bytes(&reopened, &bytes).unwrap();
        assert_eq!(stranded.checkpoint_bytes(), bytes);
        let mut recovered = stranded.clone();
        assert_eq!(lab.drain(X-2,Y).unwrap().removed, 40);
        assert!(matches!(recovered.supply_traces(&lab).wood, CampSupply::Open(_)));
        assert_eq!(stranded.supply_traces(&reopened).wood, CampSupply::FoodFirst);
        assert_eq!(recovered.checkpoint_bytes(), bytes);
        lab.step(Weather::default()).unwrap();
        reopened.step(Weather::default()).unwrap();

        let dry = recovered.step(&lab).unwrap();
        let wet = stranded.step(&reopened).unwrap();
        assert!(dry.site_safe && wet.site_safe);
        assert_eq!((wet.gathered_food, wet.fed, wet.deaths), (1,1,1));
        assert_eq!(wet.gathered_wood, 0, "starving camp must leave construction timber unharvested");
        assert_eq!(stranded.ledger().wood.harvested, 0);
        assert_eq!((dry.fed, dry.deaths, dry.gathered_wood), (2,0,4));
        assert!(dry.gathered_food > wet.gathered_food);
        for current in [&stranded, &recovered] {
            let ledger = current.ledger();
            assert!(ledger.food.balanced() && ledger.wood.balanced());
        }

        let after = stranded.checkpoint_bytes();
        let mut copied_region = SurfaceRegion::from_checkpoint(SEED, &reopened.checkpoint()).unwrap();
        let mut copied = Settlement::from_checkpoint_bytes(&copied_region, &after).unwrap();
        assert_eq!(copied.checkpoint_bytes(), after);
        for _ in 0..4 {
            reopened.step(Weather::default()).unwrap();
            copied_region.step(Weather::default()).unwrap();
            assert_eq!(stranded.step(&reopened).unwrap(), copied.step(&copied_region).unwrap());
            assert_eq!(stranded.checkpoint_bytes(), copied.checkpoint_bytes());
        }
    }

    #[test]
    fn growth_waits_until_the_post_birth_camp_has_three_meals() {
        let mut terrain = TerrainEdits::new(1);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        terrain.paint([(X+1,Y)], Biome::Forest).unwrap();
        let mut lab = SurfaceRegion::new(&terrain, X, Y).unwrap();
        let mut camp = Settlement::found(&lab, X, Y).unwrap();
        let mut fourth = SettlementTick::default();
        for _ in 0..4 {
            lab.step(Weather::default()).unwrap();
            fourth = camp.step(&lab).unwrap();
        }
        assert_eq!(camp.houses(), 1);
        assert_eq!(camp.ledger().wood.used, WOOD_PER_HOUSE);
        assert_eq!(camp.ledger().food.initial, 14);
        assert_eq!(camp.ledger().food.remaining, 0);
        assert_eq!(camp.ledger().food.stored, 6);
        assert_eq!(fourth.births, 0, "six meals do not cover three residents");
        assert_eq!(camp.population(), 2);

        let bytes = camp.checkpoint_bytes();
        let mut copy_lab = SurfaceRegion::from_checkpoint(1, &lab.checkpoint()).unwrap();
        let mut copy = Settlement::from_checkpoint_bytes(&copy_lab, &bytes).unwrap();
        assert_eq!(copy.checkpoint_bytes(), bytes);
        for tick in 5..=7 {
            // Actual region weather floods the anchor and stops field work.
            let storm = Weather { rain_per_tile: 40, evaporation_per_tile: 0 };
            copy_lab.step(storm).unwrap();
            lab.step(storm).unwrap();
            let report = camp.step(&lab).unwrap();
            assert_eq!(copy.step(&copy_lab).unwrap(), report);
            assert!(!report.site_safe);
            assert_eq!(report.gathered_food + report.gathered_wood, 0);
            assert_eq!(report.fed, 2);
            assert_eq!(report.deaths, 0);
            let ledger = camp.ledger();
            assert_eq!(ledger.food.stored, 6 - 2 * (tick - 4));
            assert!(ledger.food.balanced() && ledger.wood.balanced());
            assert_eq!(copy.checkpoint_bytes(), camp.checkpoint_bytes());
        }

        // With enough actual forage, a different seeded camp still grows.
        let mut fertile = painted(1, (X,Y), Biome::Forest);
        let mut growing = Settlement::found(&fertile, X, Y).unwrap();
        for _ in 0..4 {
            fertile.step(Weather::default()).unwrap();
            growing.step(&fertile).unwrap();
        }
        assert_eq!(growing.population(), 3);
        assert!(growing.ledger().food.stored >= 9);
    }


    #[test]
    fn a_shelter_keeps_rations_reachable_only_through_a_drained_shallow_flood_exit() {
        const SEED: u64 = 1;
        let dry = Weather {rain_per_tile:0,evaporation_per_tile:120};
        let mut terrain=TerrainEdits::new(SEED);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))),Biome::Sand).unwrap();
        terrain.paint([(X+1,Y)],Biome::Forest).unwrap();
        terrain.paint([(X+2,Y)],Biome::Grass).unwrap();
        let mut lab=SurfaceRegion::new(&terrain,X,Y).unwrap();
        let mut camp=Settlement::found(&lab,X,Y).unwrap();
        for _ in 0..3 {
            lab.step(dry).unwrap();
            camp.step(&lab).unwrap();
        }
        assert_eq!((camp.population(),camp.houses()),(2,1));
        for _ in 0..20 {
            if camp.ledger().food.stored == 0 { break; }
            lab.step(dry).unwrap();
            assert_eq!(lab.inject(X,Y,SurfaceInput::Water,40).unwrap().accepted,40);
            let report=camp.step(&lab).unwrap();
            assert_eq!((report.fed,report.gathered_food),(2,0));
        }
        assert_eq!((camp.population(),camp.ledger().food.stored),(2,0));
        assert_eq!(lab.drain(X,Y).unwrap().removed,40);
        let before=camp.checkpoint_bytes();

        // A real Rain cross seals all exits. Drain two tiles east to clear
        // just one exit without draining the shallow water at the camp.
        let mut preview=lab.clone();
        preview.rain(X,Y,6).unwrap();
        preview.drain(X+2,Y).unwrap();
        assert_eq!(preview.tile(X,Y).unwrap().water,6);
        assert_eq!(camp.condition(&preview),CampCondition::Flooded);
        let preview_state=preview.checkpoint();
        let traces=camp.supply_traces(&preview);
        assert_eq!(traces.wood,CampSupply::SiteUnsafe);
        let CampSupply::Open(path)=traces.food else { panic!("sheltered food route missing"); };
        assert_eq!(path.points(),&[(X,Y),(X+1,Y),(X+2,Y)]);
        let no_shelter=Settlement::found(&lab,X,Y).unwrap();
        assert_eq!(no_shelter.supply_traces(&preview),CampSupplyTraces {
            food:CampSupply::SiteUnsafe, wood:CampSupply::SiteUnsafe,
        });
        assert_eq!(camp.checkpoint_bytes(),before);
        assert_eq!(preview.checkpoint(),preview_state);

        // Compare the same camp and stocks under a sealed shallow flood, an
        // open shallow flood, and an open too-deep flood.
        let saved_lab=lab.checkpoint();
        for (depth,open,survives) in [(6,false,false),(6,true,true),(12,true,false)] {
            let mut actual=SurfaceRegion::from_checkpoint(SEED,&saved_lab).unwrap();
            let mut restored=Settlement::from_checkpoint_bytes(&actual,&before).unwrap();
            let mut parallel=actual.clone();
            let mut oracle=camp.clone();
            for branch in [&mut actual,&mut parallel] {
                branch.step(dry).unwrap();
                branch.rain(X,Y,depth).unwrap();
                if open { branch.drain(X+2,Y).unwrap(); }
                assert_eq!(branch.tile(X,Y).unwrap().water,depth);
            }
            let receipt=restored.step(&actual).unwrap();
            assert_eq!(receipt,oracle.step(&parallel).unwrap());
            assert_eq!(restored.checkpoint_bytes(),oracle.checkpoint_bytes());
            assert!(!receipt.site_safe && !receipt.built_house);
            assert_eq!((receipt.gathered_wood,receipt.births),(0,0));
            assert_eq!(receipt.gathered_food, if survives { 2 } else { 0 });
            assert_eq!((receipt.fed,receipt.deaths),if survives { (2,0) } else { (0,2) });
            assert_eq!(restored.ledger().wood,camp.ledger().wood);
            let food=restored.ledger().food;
            assert!(food.balanced());
            assert_eq!(food.harvested,camp.ledger().food.harvested+receipt.gathered_food);
            assert_eq!(food.used,camp.ledger().food.used+u16::from(receipt.fed));
            assert_eq!(Settlement::from_checkpoint_bytes(&actual,&restored.checkpoint_bytes()).unwrap(),restored);
        }
    }


    #[test]
    fn shallow_shelter_rations_survive_player_brushes_before_the_atomic_tick() {
        // This seed's tile (80,79) has no downhill cardinal outlet.
        const SEED: u64 = 1;
        const X: u16 = 80;
        const Y: u16 = 79;
        let dry=Weather{rain_per_tile:0,evaporation_per_tile:120};
        let mut terrain=TerrainEdits::new(SEED);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))),Biome::Sand).unwrap();
        terrain.paint([(X+1,Y)],Biome::Forest).unwrap();
        terrain.paint([(X+2,Y)],Biome::Grass).unwrap();
        let mut lab=SurfaceRegion::new(&terrain,X,Y).unwrap();
        let e=lab.tile(X,Y).unwrap().elevation;
        assert!([(X-1,Y),(X+1,Y),(X,Y-1),(X,Y+1)].into_iter().all(|(x,y)|lab.tile(x,y).unwrap().elevation>=e));
        let mut camp=Settlement::found(&lab,X,Y).unwrap();
        for _ in 0..3 {
            lab.step(dry).unwrap();
            camp.step(&lab).unwrap();
        }
        assert_eq!((camp.houses(),camp.population()),(1,2));
        for _ in 0..20 {
            if camp.ledger().food.stored==0 { break; }
            // Player input first, then the native lab uses default weather
            // and immediately ticks the camp against that updated surface.
            lab.inject(X,Y,SurfaceInput::Water,40).unwrap();
            lab.step(Weather::default()).unwrap();
            assert_eq!(camp.step(&lab).unwrap().fed,2);
        }
        assert_eq!(camp.ledger().food.stored,0);
        while lab.tile(X,Y).unwrap().water>0 { assert!(lab.drain(X,Y).unwrap().removed>0); }
        assert_eq!(lab.rain(X,Y,6).unwrap().accepted,30);
        for (x,y) in [(X-2,Y),(X+2,Y),(X,Y-2),(X,Y+2)] {
            assert_eq!(lab.drain(x,y).unwrap().removed,6);
        }
        let frozen=camp.checkpoint_bytes();
        let mut second=SurfaceRegion::from_checkpoint(SEED,&lab.checkpoint()).unwrap();
        let mut restored=Settlement::from_checkpoint_bytes(&second,&frozen).unwrap();
        assert_eq!(lab.tile(X,Y).unwrap().water,6);
        lab.step(Weather::default()).unwrap();
        let receipt=camp.step(&lab).unwrap();
        assert_eq!(lab.tile(X,Y).unwrap().water,6);
        assert_eq!((receipt.gathered_food,receipt.fed,receipt.deaths),(2,2,0));
        assert_eq!((receipt.site_safe,receipt.gathered_wood,receipt.built_house,receipt.births),(false,0,false,0));
        second.step(Weather::default()).unwrap();
        assert_eq!(restored.step(&second).unwrap(),receipt);
        assert_eq!(restored.checkpoint_bytes(),camp.checkpoint_bytes());
    }


    #[test]
    fn camp_salvages_reachable_food_before_a_real_deferred_fire_spread() {
        const SEED: u64 = 1;
        let mut terrain=TerrainEdits::new(SEED);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))),Biome::Sand).unwrap();
        terrain.paint([(X,Y-1),(X+2,Y)],Biome::Grass).unwrap();
        terrain.paint([(X+2,Y+1),(X+2,Y+2)],Biome::Forest).unwrap();
        let mut lab=SurfaceRegion::new(&terrain,X,Y).unwrap();
        let mut camp=Settlement::found(&lab,X,Y).unwrap();
        let CampSupply::Open(route)=camp.supply_traces(&lab).food else { panic!("missing dry route"); };
        assert_eq!(route.points(),&[(X,Y),(X,Y-1)],"without pressure the earlier field wins");
        let mut quiet_lab=lab.clone();
        let mut quiet=camp.clone();
        let (risk_x,risk_y)=(X+2,Y);
        let north=CENTER-SIDE;
        let risky=CENTER+2;
        assert_eq!(lab.inject(X+2,Y+2,SurfaceInput::Ignite,1).unwrap().accepted,1);
        lab.step(Weather::default()).unwrap();
        quiet_lab.step(Weather::default()).unwrap();
        assert!(lab.tile(X+2,Y+1).unwrap().burning);
        assert!(!lab.tile(risk_x,risk_y).unwrap().burning);
        assert!(!lab.tile(X,Y-1).unwrap().burning);
        let wet_snapshot=lab.checkpoint();
        let first=camp.step(&lab).unwrap();
        let ordinary=quiet.step(&quiet_lab).unwrap();
        assert_eq!((first.fed,first.gathered_food),(2,6));
        assert_eq!((ordinary.fed,ordinary.gathered_food),(2,6));
        assert_eq!(camp.cells[risky].unwrap().food.gathered,6,"dry reachable threatened crop gets salvaged");
        assert_eq!(camp.cells[north].unwrap().food.gathered,0);
        assert_eq!(quiet.cells[risky].unwrap().food.gathered,0);
        assert_eq!(quiet.cells[north].unwrap().food.gathered,6);
        let saved=camp.checkpoint_bytes();
        let CampSupply::Open(risk_route)=camp.supply_traces(&lab).food else { panic!("missing salvage route"); };
        assert_eq!(risk_route.points(),&[(X,Y),(X+1,Y),(risk_x,risk_y)]);
        assert_eq!(camp.checkpoint_bytes(),saved);
        assert_eq!(lab.checkpoint(),wet_snapshot);

        let mut restored_lab=SurfaceRegion::from_checkpoint(SEED,&wet_snapshot).unwrap();
        let mut restored=Settlement::from_checkpoint_bytes(&restored_lab,&saved).unwrap();
        let mut damp_lab=lab.clone();
        assert_eq!(damp_lab.inject(risk_x,risk_y,SurfaceInput::Water,1).unwrap().accepted,1);
        let CampSupply::Open(damp_route)=camp.supply_traces(&damp_lab).food else { panic!("missing damp control route"); };
        assert_eq!(damp_route.points(),&[(X,Y),(X,Y-1)]);
        for i in 0..3 {
            lab.step(Weather::default()).unwrap();
            restored_lab.step(Weather::default()).unwrap();
            if i==0 { assert!(lab.tile(risk_x,risk_y).unwrap().burning); }
            assert_eq!(camp.step(&lab).unwrap(),restored.step(&restored_lab).unwrap());
            assert_eq!(camp.checkpoint_bytes(),restored.checkpoint_bytes());
            let ledger=camp.ledger();
            assert!(ledger.food.balanced() && ledger.wood.balanced());
        }
    }

    #[test]
    fn camp_rescues_only_reachable_dry_timber_without_exceeding_the_normal_budget() {
        let seed = 1;
        let mut terrain = TerrainEdits::new(seed);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))), Biome::Sand).unwrap();
        terrain.paint([(X,Y-1),(X+2,Y),(X+2,Y+1),(X+2,Y+2)],Biome::Forest).unwrap();
        terrain.paint([(X,Y-2)],Biome::Grass).unwrap();
        let mut lab = SurfaceRegion::new(&terrain,X,Y).unwrap();
        let mut camp = Settlement::found(&lab,X,Y).unwrap();
        let mut quiet = lab.clone();
        let mut quiet_camp = camp.clone();
        lab.inject(X+2,Y+2,SurfaceInput::Ignite,1).unwrap();
        lab.step(Weather::default()).unwrap();
        quiet.step(Weather::default()).unwrap();
        assert!(lab.tile(X+2,Y+1).unwrap().burning);
        assert!(!lab.tile(X+2,Y).unwrap().burning);
        let ordinary = quiet_camp.step(&quiet).unwrap();
        let threatened = camp.step(&lab).unwrap();
        assert_eq!((threatened.fed,threatened.gathered_wood),(2,4));
        assert_eq!(threatened.gathered_wood,ordinary.gathered_wood);
        let risky = CENTER + 2;
        let safe = CENTER - SIDE;
        assert_eq!(camp.cells[risky].unwrap().wood.gathered,4);
        assert_eq!(camp.cells[safe].unwrap().wood.gathered,0);
        assert_eq!(quiet_camp.cells[risky].unwrap().wood.gathered,0);
        assert_eq!(quiet_camp.cells[safe].unwrap().wood.gathered,4);
        let CampSupply::Open(route)=camp.supply_traces(&lab).wood else { panic!("missing threatened timber route"); };
        assert_eq!(route.points(),&[(X,Y),(X+1,Y),(X+2,Y)]);
        let before = camp.checkpoint_bytes();
        let mut damp = lab.clone();
        damp.inject(X+2,Y,SurfaceInput::Water,1).unwrap();
        let CampSupply::Open(route)=camp.supply_traces(&damp).wood else { panic!("missing ordinary timber route"); };
        assert_eq!(route.points(),&[(X,Y),(X,Y-1)]);
        assert_eq!(camp.checkpoint_bytes(),before);
        let mut restored_lab = SurfaceRegion::from_checkpoint(seed,&lab.checkpoint()).unwrap();
        let mut restored = Settlement::from_checkpoint_bytes(&restored_lab,&before).unwrap();
        for _ in 0..3 {
            lab.step(Weather::default()).unwrap();
            restored_lab.step(Weather::default()).unwrap();
            assert_eq!(camp.step(&lab).unwrap(),restored.step(&restored_lab).unwrap());
            assert_eq!(camp.checkpoint_bytes(),restored.checkpoint_bytes());
            assert!(camp.ledger().wood.balanced());
        }
    }

    #[test]
    fn wet_or_burning_sites_are_rejected_and_stop_field_work() {
        let mut lab = painted(14,(X,Y),Biome::Forest);
        assert_eq!(Settlement::found(&lab,X-40,Y), Err(SettlementError::OutsideLab));
        let mut camp = Settlement::found(&lab,X,Y).unwrap();
        lab.inject(X,Y,SurfaceInput::Ignite,1).unwrap();
        assert_eq!(Settlement::found(&lab,X,Y), Err(SettlementError::Impassable));
        lab.step(Weather::default()).unwrap();
        let report = camp.step(&lab).unwrap();
        assert!(!report.site_safe);
        assert_eq!(report.gathered_food + report.gathered_wood, 0);
        assert!(camp.ledger().wood.lost_to_terrain > 0);
        assert!(camp.validate());

        let mut lab = painted(14,(X,Y),Biome::Forest);
        let mut camp = Settlement::found(&lab,X,Y).unwrap();
        lab.step(Weather { rain_per_tile: 300, evaporation_per_tile: 0 }).unwrap();
        assert_eq!(Settlement::found(&lab,X,Y), Err(SettlementError::Impassable));
        let report = camp.step(&lab).unwrap();
        assert!(!report.site_safe && !report.built_house);
        assert_eq!(report.gathered_food + report.gathered_wood, 0);
        assert_eq!(camp.ledger().wood.lost_to_terrain, 0);
    }

    #[test]
    fn flooded_cardinal_neighbors_cut_off_even_dry_diagonal_resources() {
        let mut lab = painted(7,(X,Y),Biome::Forest);
        let mut camp = Settlement::found(&lab,X,Y).unwrap();
        lab.step(Weather::default()).unwrap();
        for (x,y) in [(X-1,Y),(X+1,Y),(X,Y-1),(X,Y+1)] {
            lab.inject(x,y,SurfaceInput::Water,40).unwrap();
        }
        assert!(passable(lab.tile(X+1,Y+1).unwrap()));
        let reach = camp.observe_terrain(&lab, false);
        assert!(reach[CENTER]);
        assert_eq!(reach.into_iter().filter(|&visible| visible).count(), 1);
        assert!(camp.step(&lab).unwrap().site_safe);
        assert!(camp.validate());
    }

    #[test]
    fn checkpoint_restores_spent_stocks_and_flooded_camp_in_exact_replay() {
        for seed in [0, 14, 4507, u64::MAX] {
            let mut lab = painted(seed, (X, Y), Biome::Forest);
            let mut camp = Settlement::found(&lab, X, Y).unwrap();
            for i in 0..12 {
                if i == 10 {
                    lab.inject(X + 1, Y, SurfaceInput::Ignite, 1).unwrap();
                }
                lab.step(Weather::default()).unwrap();
                camp.step(&lab).unwrap();
            }
            assert!(camp.houses() > 0);
            assert!(camp.ledger().food.used > 0);
            assert!(camp.ledger().wood.lost_to_terrain > 0);
            lab.rain(X,Y,40).unwrap();
            assert!(!passable(lab.tile(X,Y).unwrap()));
            let mut reopened = SurfaceRegion::from_checkpoint(seed, &lab.checkpoint()).unwrap();
            let bytes = camp.checkpoint_bytes();
            let mut restored = Settlement::from_checkpoint_bytes(&reopened, &bytes).unwrap();
            assert_eq!(camp, restored);
            assert_eq!(bytes, restored.checkpoint_bytes());
            for _ in 0..30 {
                let dry = Weather { rain_per_tile: 0, evaporation_per_tile: 4 };
                lab.step(dry).unwrap();
                reopened.step(dry).unwrap();
                assert_eq!(camp.step(&lab).unwrap(), restored.step(&reopened).unwrap());
                assert_eq!(camp, restored);
            }
        }
    }

    #[test]
    fn checkpoint_rejects_noncanonical_lengths_labs_and_impossible_ledgers() {
        use SettlementCheckpointError::{InvalidFormat, InvalidStocks, WrongLab};
        let lab = painted(42, (0, 0), Biome::Forest);
        let camp = Settlement::found(&lab, 0, 0).unwrap();
        let bytes = camp.checkpoint_bytes();
        assert_eq!(Settlement::from_checkpoint_bytes(&lab, &bytes).unwrap(), camp);
        for i in 0..bytes.len() {
            assert_eq!(Settlement::from_checkpoint_bytes(&lab, &bytes[..i]), Err(InvalidFormat));
        }
        let mut extra = bytes.to_vec();
        extra.push(0);
        assert_eq!(Settlement::from_checkpoint_bytes(&lab, &extra), Err(InvalidFormat));
        for (offset, replacement, expected) in [
            (0, 0, InvalidFormat), // version signature
            (8, 32, WrongLab),    // region origin
            (12, 1, WrongLab),    // region tick
            (20, 3, InvalidStocks), // too many people for current shelter count
            (21, 4, InvalidStocks), // more shelters than allowed
            (21, 1, InvalidStocks), // shelter not paid by harvested wood
            (22, 1, InvalidStocks), // food used but none harvested
            (24, 1, InvalidFormat), // slot missing at clipped edge
            (24 + 20 * CENTER, 1, WrongLab), // mismatched biome baseline
            (24 + 20 * CENTER + 12, 1, InvalidStocks), // fictitious lost food
            (24 + 20 * CENTER + 15, 255, InvalidStocks), // harvest beyond stock
        ] {
            let mut bad = bytes;
            bad[offset] = replacement;
            assert_eq!(Settlement::from_checkpoint_bytes(&lab, &bad), Err(expected), "offset {offset}");
        }
        let other = painted(42, (0, 0), Biome::Grass);
        assert_eq!(Settlement::from_checkpoint_bytes(&other, &bytes), Err(WrongLab));
    }

    #[test]
    fn edge_clips_stock_and_invalid_updates_are_atomic() {
        let mut edge = painted(10,(0,0),Biome::Forest);
        let mut camp = Settlement::found(&edge,0,0).unwrap();
        assert_eq!(camp.cells.iter().flatten().count(),10);
        let snapshot = camp.clone();
        assert_eq!(camp.step(&edge),Err(SettlementError::NonconsecutiveTick));
        let mut wrong = painted(11,(0,0),Biome::Forest);
        wrong.step(Weather::default()).unwrap();
        assert_eq!(camp.step(&wrong),Err(SettlementError::WrongLab));
        assert_eq!(camp,snapshot);
        edge.step(Weather::default()).unwrap();
        camp.step(&edge).unwrap();
        edge.step(Weather::default()).unwrap();
        edge.step(Weather::default()).unwrap();
        let snapshot = camp.clone();
        assert_eq!(camp.step(&edge),Err(SettlementError::NonconsecutiveTick));
        assert_eq!(camp,snapshot);
    }
}
