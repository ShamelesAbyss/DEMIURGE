//! Milestone 4 verification: IMPERIUM territory & polity ranking and CONCORDIA
//! trade agreements, peaceful caravan exchange, and causal conflict/peace cycles.

use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        concordia::TreatyKind,
        hominis::Occupation,
        polis::ResourceKind,
        surface_access::SingleRegionSurface,
    },
    surface_dynamics::Weather,
    surface_region::SurfaceRegion,
    terrain_edits::TerrainEdits,
};

#[test]
fn complementary_settlements_sign_trade_agreement_and_exchange_conserved_goods() {
    let mut terrain = TerrainEdits::new(909);
    terrain
        .paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Grass)
        .unwrap();
    terrain
        .paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Grass)
        .unwrap();
    terrain
        .paint((68..=76).flat_map(|y| (68..=76).map(move |x| (x, y))), Biome::Forest)
        .unwrap();
    terrain
        .paint((80..=90).flat_map(|y| (80..=90).map(move |x| (x, y))), Biome::Hills)
        .unwrap();
    let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
    let mut civ = CivilizationState::new(909);
    let surf = SingleRegionSurface::new(909, &region);

    let s1 = civ.found_settlement(&surf, 72, 72, 7).unwrap();
    let s2 = civ.found_settlement(&surf, 82, 82, 7).unwrap();

    // Seed complementary real surpluses for immediate trade evaluation.
    civ.polis.get_mut(s1).unwrap().inventory.set(ResourceKind::Wood, 32);
    civ.polis.get_mut(s1).unwrap().inventory.set(ResourceKind::Food, 24);
    civ.polis.get_mut(s2).unwrap().inventory.set(ResourceKind::Stone, 20);
    civ.polis.get_mut(s2).unwrap().inventory.set(ResourceKind::Food, 24);

    // Ensure both settlements have a dedicated Trader.
    for sid in [s1, s2] {
        if let Some(c) = civ.inhabitants.iter_mut().find(|c| c.settlement_id == sid && c.occupation == Occupation::Trader) {
            c.energy = 100;
        }
    }

    for _ in 0..80 {
        region.step(Weather::default()).unwrap();
        civ.step(&SingleRegionSurface::new(909, &region));
        assert!(civ.validate());
    }

    let pair = civ.diplomacy.get(s1, s2).expect("diplomatic pair must exist");
    assert!(
        pair.treaty.is_peaceful(),
        "expected peaceful trade treaty, got {:?}",
        pair.treaty
    );
    assert!(pair.trade_volume > 0, "physical traders should have completed exchange");
    assert!(!civ.territory.is_empty());
    assert!(civ.polities.len() >= 2);
}

#[test]
fn contested_border_with_scarcity_and_low_trust_escalates_to_conflict_and_peace() {
    let mut terrain = TerrainEdits::new(505);
    terrain
        .paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Sand)
        .unwrap();
    terrain
        .paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Sand)
        .unwrap();
    let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
    let mut civ = CivilizationState::new(505);
    let surf = SingleRegionSurface::new(505, &region);

    let s1 = civ.found_settlement(&surf, 76, 80, 4).unwrap();
    let s2 = civ.found_settlement(&surf, 81, 80, 4).unwrap();

    // Inject scarcity + negative trust to verify causal escalation through peace.
    for sid in [s1, s2] {
        let s = civ.polis.get_mut(sid).unwrap();
        s.inventory.set(ResourceKind::Food, 20);
        s.risk.scarcity_score = 80;
    }
    civ.refresh_territory(&SingleRegionSurface::new(505, &region));
    let pair = civ.diplomacy.ensure(s1, s2);
    pair.trust = -30;
    pair.border_pressure = 5;

    let mut saw_dispute = false;
    let mut saw_conflict = false;
    let mut saw_peace = false;
    for _ in 0..220 {
        region.step(Weather::default()).unwrap();
        civ.step(&SingleRegionSurface::new(505, &region));
        if let Some(p) = civ.diplomacy.get(s1, s2) {
            if p.treaty == TreatyKind::TerritorialDispute { saw_dispute = true; }
            if p.treaty == TreatyKind::Conflict { saw_conflict = true; }
            if matches!(p.treaty, TreatyKind::PeaceTreaty { .. }) { saw_peace = true; }
        }
        // Keep territory scarcity pressure active while preserving citizens through peace talks.
        for sid in [s1, s2] {
            if let Some(s) = civ.polis.get_mut(sid) {
                s.risk.scarcity_score = 80;
                if s.inventory.food < 12 {
                    s.inventory.set(ResourceKind::Food, 12);
                }
            }
        }
    }
    assert!(saw_dispute, "expected TerritorialDispute");
    assert!(saw_conflict, "expected Conflict");
    assert!(saw_peace, "expected PeaceTreaty");
}
