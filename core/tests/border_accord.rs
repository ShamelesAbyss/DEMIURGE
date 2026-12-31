//! Opt-in CONCORDIA behavior against deterministic terrain, via full native civ ticks.
use std::collections::BTreeMap;

use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        concordia::{TreatyKind, is_negotiated_accord},
        hominis::Occupation,
        ids::SettlementId,
        memoria::EventKind,
        oikonomia::{step_civilization, step_civilization_with_refuge},
        polis::ResourceKind,
        surface_access::{RegionCoord, WorldSurfaceAccess},
    },
    surface_dynamics::SurfaceTile,
};

const SEED: u64 = 4507;
const LOW: (u16, u16) = (8, 8);
const HIGH: (u16, u16) = (13, 8);
const CROSSING: u16 = 10;

#[derive(Clone)]
struct Border { tick: u64, cells: BTreeMap<(u16,u16),SurfaceTile> }

impl Border {
    fn flood_pass(&mut self, water: u16) {
        for (&(x, _), tile) in &mut self.cells {
            if x == CROSSING { tile.water = water; }
        }
    }
}

impl WorldSurfaceAccess for Border {
    fn world_seed(&self) -> u64 { SEED }
    fn tick_count(&self) -> u64 { self.tick }
    fn is_loaded(&self, x: u16, y: u16) -> bool { self.cells.contains_key(&(x,y)) }
    fn live_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> { self.cells.get(&(x,y)) }
    fn baseline_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> { self.live_tile(x,y) }
    fn baseline_biome(&self, x: u16, y: u16) -> Option<Biome> {
        self.is_loaded(x,y).then_some(Biome::Sand)
    }
    fn loaded_regions(&self) -> Vec<RegionCoord> { vec![RegionCoord::containing(8,8)] }
}

fn fixture(food: u32) -> (Border, CivilizationState, SettlementId, SettlementId) {
    let surface = Border {
        tick: 0,
        cells: (4..=17).flat_map(|x| (6..=10).map(move |y| ((x,y), SurfaceTile::default()))).collect(),
    };
    let mut civ = CivilizationState::new(SEED);
    let low = civ.found_settlement(&surface, LOW.0,LOW.1,3).unwrap();
    let high = civ.found_settlement(&surface, HIGH.0,HIGH.1,3).unwrap();
    for person in &mut civ.inhabitants {
        if person.occupation != Occupation::Leader { person.occupation = Occupation::Healer; }
    }
    for id in [low,high] { civ.polis.get_mut(id).unwrap().inventory.set(ResourceKind::Food, food); }
    (surface,civ,low,high)
}

fn step(s: &mut Border, c: &mut CivilizationState, enabled: bool) {
    s.tick += 1;
    if enabled { step_civilization_with_refuge(c,s,&|_,_| true); }
    else { step_civilization(c,s); }
}

#[test]
fn sustained_contested_famine_can_escalate_from_default_neutral_but_legacy_cannot() {
    let (mut w, mut civ, a,b)=fixture(0);
    let (mut legacy_w, mut legacy)=(w.clone(),civ.clone());
    for n in 1..=24 {
        step(&mut w,&mut civ,true);
        step(&mut legacy_w,&mut legacy,false);
        if n==8 {
            let pair=civ.diplomacy.get(a,b).unwrap();
            assert_eq!(pair.treaty,TreatyKind::Neutral);
            assert!(pair.border_pressure>=3);
        }
    }
    assert_eq!(civ.diplomacy.get(a,b).unwrap().treaty,TreatyKind::Conflict);
    assert_eq!(legacy.diplomacy.get(a,b).unwrap().treaty,TreatyKind::Neutral);
    assert!(civ.chronicle.epoch_events().iter().any(|e| e.kind==EventKind::ConflictStarted));
}

#[test]
fn drained_route_with_supplied_camps_signs_accord_after_cold_reopen() {
    let (mut w, mut civ, a,b)=fixture(16);
    civ.diplomacy.ensure(a,b).treaty=TreatyKind::Conflict;
    w.flood_pass(90);
    for _ in 0..8 { step(&mut w,&mut civ,true); }
    assert_eq!(civ.diplomacy.get(a,b).unwrap().conflict_ticks,1);
    let saved=civ.to_bytes().unwrap();
    let mut reopened=CivilizationState::from_bytes(&saved).unwrap();
    let mut closed=CivilizationState::from_bytes(&saved).unwrap();
    let mut hungry=CivilizationState::from_bytes(&saved).unwrap();
    let mut legacy=CivilizationState::from_bytes(&saved).unwrap();
    let (mut ww,mut wh,mut wl,mut wb)=(w.clone(),w.clone(),w.clone(),w.clone());
    hungry.polis.get_mut(b).unwrap().inventory.food=0;
    for w in [&mut w,&mut ww,&mut wh,&mut wl] {w.flood_pass(0);}
    for _ in 0..8 {
        step(&mut w,&mut civ,true);
        step(&mut ww,&mut reopened,true);
        step(&mut wb,&mut closed,true);
        step(&mut wh,&mut hungry,true);
        step(&mut wl,&mut legacy,false);
    }
    assert_eq!(civ.to_bytes().unwrap(),reopened.to_bytes().unwrap());
    assert_eq!(civ.diplomacy.get(a,b).unwrap().treaty,TreatyKind::PeaceTreaty{until_tick:56});
    assert!(civ.diplomacy.are_trade_partners(a,b));
    for blocked in [&closed,&hungry,&legacy] {
        assert_eq!(blocked.diplomacy.get(a,b).unwrap().treaty,TreatyKind::Conflict);
        assert!(!blocked.chronicle.epoch_events().iter().any(is_negotiated_accord));
    }
    let receipt: Vec<_> = civ.chronicle.epoch_events().iter().filter(|e|is_negotiated_accord(e)).collect();
    assert_eq!(receipt.len(),1);
    assert_eq!(receipt[0].tick,16);
    assert_eq!((receipt[0].primary_settlement,receipt[0].secondary_settlement),(Some(a),Some(b)));
    for _ in 0..40 {step(&mut w,&mut civ,true);}
    assert!(matches!(civ.diplomacy.get(a,b).unwrap().treaty,TreatyKind::TradeAgreement|TreatyKind::Neutral));
    assert_eq!(civ.chronicle.epoch_events().iter().filter(|e|is_negotiated_accord(e)).count(),1);
}
