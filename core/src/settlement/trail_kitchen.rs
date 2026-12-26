//! Opt-in Trail Kitchen, separate from the regular world save path.
use super::*;
pub mod persistence;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BuiltKitchen {
    cell: usize,
    tick: u64,
    paid_food_used: u16,
}

pub const KITCHEN_COST: u16 = 10;
pub const MAX_KITCHEN_HARVEST: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitchenError {
    UnmatchedLab,
    AlreadyBuilt,
    NoShelter,
    NoResidents,
    OutsideTerritory,
    NoGrassStock,
    RouteBlocked,
    NotEnoughFood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitchenReport {
    /// Total harvest (including food from the remote kitchen).
    pub camp: SettlementTick,
    pub extra_food: u16,
}

/// A single woodland camp upgrade: spend gathered food to organize an outlying
/// grass-stock worksite. It gathers up to two additional units per step ONLY
/// from that cell, AFTER regular gathering and before feeding. A closed route
/// or exhausted patch halts the bonus. No stock is created or regenerated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampTrailKitchen {
    camp: Settlement,
    kitchen: Option<BuiltKitchen>,
}
impl CampTrailKitchen {
    pub fn found(region: &SurfaceRegion, x: u16, y: u16) -> Result<Self, SettlementError> {
        Ok(Self { camp: Settlement::found(region, x, y)?, kitchen: None })
    }

    pub fn ledger(&self) -> SettlementLedger { self.camp.ledger() }
    pub fn houses(&self) -> u8 { self.camp.houses() }
    pub fn site(&self) -> Option<(u16, u16)> {
        self.kitchen.map(|site| {
            let cell = self.camp.cells[site.cell].expect("established worksite");
            (cell.x, cell.y)
        })
    }

    /// Unharvested, unburned stock. A live route may still prevent gathering.
    pub fn remaining_site_forage(&self) -> Option<u16> {
        self.kitchen.and_then(|site| self.camp.cells[site.cell].map(|cell| cell.food.remaining()))
    }

    /// Validate against the real current terrain and deduct the entire cost
    /// once, or leave the experiment and world unmodified.
    pub fn establish(&mut self, region: &SurfaceRegion, x: u16, y: u16) -> Result<(), KitchenError> {
        use KitchenError::*;
        if self.kitchen.is_some() { return Err(AlreadyBuilt); }
        if !self.camp.lab_matches(region) || self.camp.tick != region.tick_count() { return Err(UnmatchedLab); }
        if self.camp.population == 0 { return Err(NoResidents); }
        if self.camp.houses == 0 { return Err(NoShelter); }
        let (cx, cy) = self.camp.site();
        if x.abs_diff(cx).saturating_add(y.abs_diff(cy)) < 2 { return Err(OutsideTerritory); }
        let Some(i) = self.camp.cells.iter().position(|c| c.is_some_and(|v| (v.x, v.y) == (x, y))) else {
            return Err(OutsideTerritory);
        };
        let cell = self.camp.cells[i].expect("matching cell");
        let tile = region.tile(x, y).ok_or(OutsideTerritory)?;
        if cell.biome != Biome::Grass || cell.food.available_at(capacity(cell.biome, tile).0) == 0 {
            return Err(NoGrassStock);
        }
        let eligible = self.camp.cells.map(|c| c.and_then(|c| region.tile(c.x, c.y)).is_some_and(passable));
        if !Settlement::gathering_routes(eligible)[i] { return Err(RouteBlocked); }
        if self.ledger().food.stored < KITCHEN_COST { return Err(NotEnoughFood); }

        self.camp.food_used += KITCHEN_COST;
        self.kitchen = Some(BuiltKitchen { cell: i, tick: self.camp.tick, paid_food_used: self.camp.food_used });
        debug_assert!(self.camp.validate());
        Ok(())
    }

    pub fn step(&mut self, region: &SurfaceRegion) -> Result<KitchenReport, SettlementError> {
        let (camp, extra_food) = self.camp.step_with_kitchen(region, self.kitchen.map(|site| site.cell))?;
        Ok(KitchenReport { camp, extra_food })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{surface_dynamics::Weather, surface_region::SurfaceInput, terrain_edits::TerrainEdits};
    const X: u16 = 80;
    const Y: u16 = 80;
    fn real_patch(seed: u64) -> SurfaceRegion {
        let mut terrain = TerrainEdits::new(seed);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x, y))), Biome::Forest).unwrap();
        terrain.paint([(X+2,Y)], Biome::Grass).unwrap();
        SurfaceRegion::new(&terrain, X, Y).unwrap()
    }
    fn advance(camp: &mut CampTrailKitchen, region: &mut SurfaceRegion) -> KitchenReport {
        region.step(Weather::default()).unwrap();
        camp.step(region).unwrap()
    }

    #[test]
    fn plain_wrapper_matches_original_ticks_and_checkpoints() {
        let mut lab = real_patch(173);
        let mut plain = Settlement::found(&lab, X, Y).unwrap();
        let mut trial = CampTrailKitchen::found(&lab, X, Y).unwrap();
        for _ in 0..16 {
            let report = advance(&mut trial, &mut lab);
            assert_eq!(report.extra_food, 0);
            assert_eq!(report.camp, plain.step(&lab).unwrap());
            assert_eq!(trial.camp.checkpoint_bytes(), plain.checkpoint_bytes());
        }
    }

    #[test]
    fn remote_kitchen_spends_exactly_and_only_harvests_finite_stock_on_two_seeds() {
        for seed in [14, 871] {
            let mut lab = real_patch(seed);
            let mut camp = CampTrailKitchen::found(&lab, X, Y).unwrap();
            assert_eq!(camp.establish(&lab, X+2, Y), Err(KitchenError::NoShelter));
            for _ in 0..3 { assert_eq!(advance(&mut camp, &mut lab).extra_food, 0); }
            assert_eq!(camp.houses(), 1);
            let before = camp.clone();
            let mut flooded = lab.clone();
            flooded.inject(X+2, Y, SurfaceInput::Water, 64).unwrap();
            assert_eq!(camp.establish(&flooded, X+2, Y), Err(KitchenError::RouteBlocked));
            assert_eq!(camp, before);
            assert_eq!(camp.establish(&lab, X+4, Y), Err(KitchenError::OutsideTerritory));
            assert_eq!(camp.establish(&lab, X+2, Y+1), Err(KitchenError::NoGrassStock));
            assert_eq!(camp, before);
            let preserved = lab.clone();
            camp.establish(&lab, X+2, Y).unwrap();
            assert_eq!(lab, preserved);
            assert_eq!(camp.site(), Some((X+2,Y)));
            assert_eq!(camp.ledger().food.stored + KITCHEN_COST, before.ledger().food.stored);
            assert_eq!(camp.ledger().food.harvested, before.ledger().food.harvested);
            assert_eq!(camp.ledger().wood, before.ledger().wood);
            let paid = camp.clone();
            assert_eq!(camp.establish(&lab, X+2, Y), Err(KitchenError::AlreadyBuilt));
            assert_eq!(camp, paid);
            let mut interrupted_lab = lab.clone();
            let mut interrupted = camp.clone();
            assert_eq!(interrupted.step(&interrupted_lab), Err(SettlementError::NonconsecutiveTick));
            assert_eq!(interrupted, camp);
            interrupted_lab.step(Weather::default()).unwrap();
            interrupted_lab.inject(X+2, Y, SurfaceInput::Water, 64).unwrap();
            let flooded_report = interrupted.step(&interrupted_lab).unwrap();
            assert_eq!(flooded_report.extra_food, 0);
            assert!(flooded_report.camp.gathered_food > 0); // regular gathering continues on other tiles
            assert!(interrupted.ledger().food.balanced());

            let i = camp.kitchen.unwrap().cell;
            let mut replay_lab = lab.clone();
            let mut replay = camp.clone();
            let mut extra = 0;
            for _ in 0..12 {
                let available = camp.camp.cells[i].unwrap().food.remaining();
                let report = advance(&mut camp, &mut lab);
                assert_eq!(report, advance(&mut replay, &mut replay_lab));
                assert!(report.extra_food <= available.min(MAX_KITCHEN_HARVEST));
                assert!(camp.ledger().food.balanced() && camp.ledger().wood.balanced());
                extra += report.extra_food;
            }
            assert!(extra > 0);
            assert_eq!(camp.camp.cells[i].unwrap().food.remaining(),0);
            assert_eq!(advance(&mut camp, &mut lab).extra_food,0);
        }
    }
}
