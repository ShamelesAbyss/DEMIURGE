//! Caravan stock transfers are atomic even when either warehouse fills up.
use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        concordia::TreatyKind,
        hominis::{ActionGoal, Occupation},
        memoria::EventKind,
        polis::ResourceKind,
        surface_access::SingleRegionSurface,
    },
    surface_region::SurfaceRegion,
    terrain_edits::TerrainEdits,
};

#[test]
fn loaded_caravan_waits_at_full_warehouses_and_commits_exactly_once() {
    const SEED: u64 = 505;
    let mut terrain = TerrainEdits::new(SEED);
    terrain.paint((70..=88).flat_map(|x| (77..=83).map(move |y| (x, y))), Biome::Sand).unwrap();
    let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
    let mut civ = CivilizationState::new(SEED);
    civ.neural_enabled = false;
    let home = civ.found_settlement(&SingleRegionSurface::new(SEED, &region), 74, 80, 2).unwrap();
    let away = civ.found_settlement(&SingleRegionSurface::new(SEED, &region), 83, 80, 2).unwrap();
    // Isolate cargo transactions from other gathering or construction.
    for resident in &mut civ.inhabitants {
        resident.occupation = Occupation::Healer;
        resident.energy = 100;
        resident.hunger = 0;
    }
    let courier = civ.inhabitants.iter_mut().find(|c| c.settlement_id == home).unwrap();
    courier.occupation = Occupation::Trader;
    let id = courier.id;
    civ.diplomacy.ensure(home, away).treaty = TreatyKind::TradeAgreement;
    civ.polis.get_mut(home).unwrap().inventory.wood = 24;
    civ.polis.get_mut(away).unwrap().inventory.stone = 6;
    let step = |r: &mut SurfaceRegion, c: &mut CivilizationState| {
        r.step(Default::default()).unwrap();
        c.step(&SingleRegionSurface::new(SEED, r))
    };
    let find = |c: &CivilizationState| c.inhabitants.iter().position(|a| a.id == id).unwrap();
    let events = |c: &CivilizationState| c.chronicle.recent_events()
        .iter().filter(|e| e.kind == EventKind::TradeCompleted).count();
    let pair_volume = |c: &CivilizationState| c.diplomacy.get(home, away).unwrap().trade_volume;

    step(&mut region, &mut civ); // Normal load; no fixture-injected cargo.
    assert_eq!(civ.inhabitants[find(&civ)].goal, ActionGoal::TradeOutbound);
    assert_eq!(civ.inhabitants[find(&civ)].carry.amount, 4);
    assert_eq!(civ.polis.get(home).unwrap().inventory.wood, 20);
    let dest_cap = civ.polis.get(away).unwrap().storage_capacity;
    let home_cap = civ.polis.get(home).unwrap().storage_capacity;
    civ.polis.get_mut(away).unwrap().inventory.wood = dest_cap;
    civ.polis.get_mut(home).unwrap().inventory.stone = home_cap;

    let arrived = |c: &CivilizationState| {
        let here = &c.inhabitants[find(c)];
        here.x.abs_diff(83) + here.y.abs_diff(80) <= 1
    };
    for _ in 0..15 {
        if arrived(&civ) { break; }
        step(&mut region, &mut civ);
    }
    assert!(arrived(&civ), "the actually sent caravan reached its destination");
    step(&mut region, &mut civ);
    let here = &civ.inhabitants[find(&civ)];
    assert_eq!((here.carry.kind, here.carry.amount), (Some(ResourceKind::Wood), 4));
    assert_eq!(here.goal, ActionGoal::TradeOutbound);
    assert_eq!(civ.polis.get(away).unwrap().inventory.wood, dest_cap);
    assert_eq!(civ.polis.get(away).unwrap().inventory.stone, 6);
    assert_eq!(civ.polis.get(away).unwrap().stats.trade_in, 0);
    assert_eq!((events(&civ), pair_volume(&civ)), (0, 0));
    let blocked = civ.to_bytes().unwrap();
    civ = CivilizationState::from_bytes(&blocked).unwrap();
    assert_eq!(civ.to_bytes().unwrap(), blocked);
    assert_eq!(civ.inhabitants[find(&civ)].carry.amount, 4);

    // Insufficient room (not only completely full) must also preserve all four.
    civ.polis.get_mut(away).unwrap().inventory.wood = dest_cap - 2;
    step(&mut region, &mut civ);
    assert_eq!(civ.inhabitants[find(&civ)].carry.amount, 4);
    assert_eq!(civ.polis.get(away).unwrap().inventory.wood, dest_cap - 2);
    assert_eq!((events(&civ), pair_volume(&civ)), (0, 0));

    civ.polis.get_mut(away).unwrap().inventory.wood = dest_cap - 4;
    step(&mut region, &mut civ);
    assert_eq!(civ.polis.get(away).unwrap().inventory.wood, dest_cap);
    assert_eq!(civ.polis.get(away).unwrap().inventory.stone, 3);
    assert_eq!(civ.polis.get(away).unwrap().stats.trade_in, 4);
    assert_eq!((events(&civ), pair_volume(&civ)), (1, 7));

    for _ in 0..15 { assert_eq!(step(&mut region, &mut civ).trades_completed, 0); }
    let here = &civ.inhabitants[find(&civ)];
    assert!(here.x.abs_diff(74) + here.y.abs_diff(80) <= 1);
    assert_eq!(here.goal, ActionGoal::TradeReturn);
    assert_eq!((here.carry.kind, here.carry.amount), (Some(ResourceKind::Stone), 3));
    assert_eq!(civ.polis.get(home).unwrap().inventory.stone, home_cap);
    assert_eq!(civ.polis.get(home).unwrap().stats.trade_in, 0);
    let blocked = civ.to_bytes().unwrap();
    civ = CivilizationState::from_bytes(&blocked).unwrap();
    assert_eq!(civ.to_bytes().unwrap(), blocked);
    assert_eq!(civ.inhabitants[find(&civ)].carry.amount, 3);

    civ.polis.get_mut(home).unwrap().inventory.stone = home_cap - 3;
    assert_eq!(step(&mut region, &mut civ).trades_completed, 1);
    assert!(civ.inhabitants[find(&civ)].carry.is_empty());
    assert_eq!(civ.polis.get(home).unwrap().inventory.stone, home_cap);
    assert_eq!(civ.polis.get(home).unwrap().stats.trade_in, 3);
    assert_eq!((events(&civ), pair_volume(&civ)), (1, 7));
    assert!(civ.validate());
}
