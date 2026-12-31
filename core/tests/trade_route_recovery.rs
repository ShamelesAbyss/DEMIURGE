//! A blocked route cannot debit the warehouse; an already loaded cart keeps custody.
use std::collections::{BTreeMap, BTreeSet};

use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        concordia::TreatyKind,
        hominis::{ActionGoal, Occupation},
        oikonomia::{TradeRouteStatus, trade_route_status},
        polis::ResourceKind,
        surface_access::{RegionCoord, WorldSurfaceAccess},
    },
    surface_dynamics::SurfaceTile,
};

const SEED: u64 = 804;
const HOME: (u16, u16) = (4, 4);
const PRIMARY: (u16, u16) = (12, 4);
const ALTERNATE: (u16, u16) = (4, 12);
const CROSSING: (u16, u16) = (8, 4);
const SWITCHBACK: (u16, u16) = (4, 8);

struct Corridor {
    tick: u64,
    tiles: BTreeMap<(u16, u16), SurfaceTile>,
}

impl WorldSurfaceAccess for Corridor {
    fn world_seed(&self) -> u64 {
        SEED
    }
    fn tick_count(&self) -> u64 {
        self.tick
    }
    fn is_loaded(&self, x: u16, y: u16) -> bool {
        self.tiles.contains_key(&(x, y))
    }
    fn live_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        self.tiles.get(&(x, y))
    }
    fn baseline_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        self.live_tile(x, y)
    }
    fn baseline_biome(&self, x: u16, y: u16) -> Option<Biome> {
        self.is_loaded(x, y).then_some(Biome::Sand)
    }
    fn loaded_regions(&self) -> Vec<RegionCoord> {
        vec![RegionCoord::containing(4, 4)]
    }
}

#[test]
fn flooded_corridor_retains_stock_and_cargo_then_recovers_without_minting() {
    let mut surface = Corridor {
        tick: 0,
        tiles: (4..=12)
            .flat_map(|n| [(n, 4), (4, n)])
            .map(|p| (p, SurfaceTile::default()))
            .collect(),
    };
    let mut civ = CivilizationState::new(SEED);
    civ.neural_enabled = false;
    let home = civ.found_settlement(&surface, HOME.0, HOME.1, 2).unwrap();
    let primary = civ
        .found_settlement(&surface, PRIMARY.0, PRIMARY.1, 2)
        .unwrap();
    let alternate = civ
        .found_settlement(&surface, ALTERNATE.0, ALTERNATE.1, 2)
        .unwrap();
    for resident in &mut civ.inhabitants {
        resident.occupation = Occupation::Healer;
    }
    let courier = civ
        .inhabitants
        .iter_mut()
        .find(|c| c.settlement_id == home)
        .unwrap();
    courier.occupation = Occupation::Trader;
    let id = courier.id;
    let find = |c: &CivilizationState| c.inhabitants.iter().position(|a| a.id == id).unwrap();
    for away in [primary, alternate] {
        civ.diplomacy.ensure(home, away).treaty = TreatyKind::TradeAgreement;
    }
    civ.polis.get_mut(home).unwrap().inventory.wood = 24;
    civ.polis.get_mut(primary).unwrap().inventory.stone = 6;

    let step = |s: &mut Corridor, c: &mut CivilizationState| {
        s.tick += 1;
        c.step(s);
    };
    let count = |c: &CivilizationState, kind| {
        let stored: u32 = c.polis.iter().map(|s| s.inventory.get(kind)).sum();
        stored
            + c.inhabitants
                .iter()
                .filter(|p| p.carry.kind == Some(kind))
                .map(|p| u32::from(p.carry.amount))
                .sum::<u32>()
    };
    let assess = |s: &Corridor, budget| trade_route_status(s, &BTreeSet::new(), HOME, PRIMARY, budget);
    assert_eq!(assess(&surface, 1), TradeRouteStatus::SearchLimit);
    assert_eq!(assess(&surface, 128), TradeRouteStatus::Reachable);

    surface.tiles.get_mut(&CROSSING).unwrap().water = 96;
    surface.tiles.get_mut(&SWITCHBACK).unwrap().water = 96;
    assert_eq!(assess(&surface, 128), TradeRouteStatus::NoLoadedRoute);
    step(&mut surface, &mut civ);
    assert!(civ.inhabitants[find(&civ)].carry.is_empty());
    assert_eq!(civ.polis.get(home).unwrap().inventory.wood, 24);
    assert_eq!(civ.polis.get(home).unwrap().stats.trade_out, 0);

    surface.tiles.get_mut(&CROSSING).unwrap().water = 0;
    step(&mut surface, &mut civ);
    assert_eq!(civ.inhabitants[find(&civ)].target_settlement, Some(primary));
    assert_eq!(civ.inhabitants[find(&civ)].carry.amount, 4);
    assert_eq!(count(&civ, ResourceKind::Wood), 24);

    // Re-flood immediately after pickup. Even when an alternate opens, cargo
    // belongs to the original trip and must not be duplicated or retargeted.
    surface.tiles.get_mut(&CROSSING).unwrap().water = 96;
    surface.tiles.get_mut(&SWITCHBACK).unwrap().water = 0;
    for _ in 0..3 {
        step(&mut surface, &mut civ);
    }
    let traveler = &civ.inhabitants[find(&civ)];
    assert_eq!((traveler.x, traveler.y), HOME);
    assert_eq!(traveler.target_settlement, Some(primary));
    assert_eq!(traveler.carry.amount, 4);
    assert_eq!(count(&civ, ResourceKind::Wood), 24);
    assert_eq!(civ.polis.get(primary).unwrap().stats.trade_in, 0);

    let checkpoint = civ.to_bytes().unwrap();
    let mut restored = CivilizationState::from_bytes(&checkpoint).unwrap();
    assert_eq!(restored.to_bytes().unwrap(), checkpoint);
    surface.tiles.get_mut(&CROSSING).unwrap().water = 0;
    step(&mut surface, &mut civ);
    restored.step(&surface);
    assert_eq!(restored.to_bytes().unwrap(), civ.to_bytes().unwrap());
    for _ in 0..25 {
        if civ.inhabitants[find(&civ)].goal == ActionGoal::Idle
            && civ.polis.get(primary).unwrap().stats.trade_in == 4
        {
            break;
        }
        step(&mut surface, &mut civ);
    }
    assert_eq!(civ.polis.get(primary).unwrap().inventory.wood, 4);
    assert_eq!(civ.polis.get(home).unwrap().inventory.stone, 3);
    assert_eq!(count(&civ, ResourceKind::Wood), 24);
    assert_eq!(count(&civ, ResourceKind::Stone), 6);
    assert!(civ.inhabitants[find(&civ)].carry.is_empty());

    surface.tiles.get_mut(&CROSSING).unwrap().water = 96;
    step(&mut surface, &mut civ);
    assert_eq!(
        civ.inhabitants[find(&civ)].target_settlement,
        Some(alternate)
    );
    assert_eq!(civ.inhabitants[find(&civ)].carry.amount, 4);
    assert_eq!(count(&civ, ResourceKind::Wood), 24);
    assert!(civ.validate());
}
