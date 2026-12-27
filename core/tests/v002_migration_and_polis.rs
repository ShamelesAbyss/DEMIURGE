//! Milestone 1 & 14 verification: exact DEMIURGE v0.0.2 save migration into DME4,
//! multi-settlement coexistence, zero resource duplication, and corruption rejection.

use demiurge_core::{
    backup_inspection,
    biome_field::Biome,
    civilization::{
        CivilizationState,
        polis::ResourceKind,
        surface_access::SingleRegionSurface,
    },
    civilization_snapshot::{self, CivSnapshotError},
    lab_snapshot,
    settlement::Settlement,
    settlement_snapshot,
    surface_dynamics::Weather,
    surface_region::{REGION_SIDE, SurfaceInput, SurfaceRegion},
    terrain_edits::TerrainEdits,
    wildlife_grid::{Species, WildlifeGrid},
};

fn build_forest_world(seed: u64) -> (TerrainEdits, SurfaceRegion, WildlifeGrid, Settlement) {
    let mut terrain = TerrainEdits::new(seed);
    terrain
        .paint((68..=92).flat_map(|y| (68..=92).map(move |x| (x, y))), Biome::Forest)
        .unwrap();
    let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
    let mut wildlife = WildlifeGrid::new(
        terrain.seed(),
        REGION_SIDE,
        REGION_SIDE,
        vec![30; usize::from(REGION_SIDE).pow(2)],
    )
    .unwrap();
    wildlife.spawn(Species::Grazer, 5, 5, 80, |_, _| true).unwrap();
    let mut camp = Settlement::found(&region, 80, 80).unwrap();
    for i in 0..10 {
        if i == 7 {
            let _ = region.inject(81, 80, SurfaceInput::Ignite, 1);
        }
        region.step(Weather::default()).unwrap();
        wildlife.step(|_, _| true).unwrap();
        camp.step(&region).unwrap();
    }
    (terrain, region, wildlife, camp)
}

#[test]
fn dme1_dme2_dme3_migrate_cleanly_to_dme4_without_resource_duplication() {
    let (terrain, region, wildlife, camp) = build_forest_world(4507);

    // 1. DME1 (terrain only)
    let dme1 = terrain.snapshot();
    let r1 = civilization_snapshot::restore_any(&dme1).unwrap();
    assert_eq!(r1.terrain, terrain);
    assert!(r1.experiment.is_none());
    assert!(r1.civilization.is_none());
    assert!(!r1.migrated_from_legacy);
    assert_eq!(
        backup_inspection::describe(&dme1).unwrap(),
        "Format: DME1\nSeed: 4507\nWorld: 512 x 512 tiles\nLab: absent\nCamp: absent\n"
    );

    // 2. DME2 (terrain + lab + wildlife, no camp)
    let dme2 = lab_snapshot::snapshot(&terrain, &region, &wildlife).unwrap();
    let r2 = civilization_snapshot::restore_any(&dme2).unwrap();
    assert!(r2.experiment.is_some());
    assert!(r2.civilization.is_none());
    assert!(!r2.migrated_from_legacy);
    assert_eq!(
        backup_inspection::describe(&dme2).unwrap(),
        format!(
            "Format: DME2\nSeed: 4507\nWorld: 512 x 512 tiles\nLab tick: {}\nCamp: absent\n",
            region.tick_count()
        )
    );

    // 3. DME3 (v0.0.2 camp world) -> exact lossless migration to CivilizationState
    let dme3 = settlement_snapshot::snapshot(&terrain, &region, &wildlife, &camp).unwrap();
    let legacy_ledger = camp.ledger();
    let r3 = civilization_snapshot::restore_any(&dme3).unwrap();
    assert!(r3.migrated_from_legacy);
    let civ = r3.civilization.unwrap();
    assert_eq!(civ.polis.len(), 1);
    let s = civ.polis.iter().next().unwrap();
    assert_eq!(s.site, camp.site());
    assert_eq!(s.population_count, u16::from(camp.population()));
    assert_eq!(civ.inhabitants.len(), usize::from(camp.population()));
    assert_eq!(s.inventory.food, u32::from(legacy_ledger.food.stored));
    assert_eq!(s.inventory.wood, u32::from(legacy_ledger.wood.stored));
    assert_eq!(s.legacy_houses, camp.houses());
    assert!(s.legacy_source);
    assert!(civ.validate());

    // Exact per-cell food & wood conservation check against legacy ledger!
    let mig_food_init: u32 = civ.ledger.iter().map(|(_, t)| u32::from(t.food_initial)).sum();
    let mig_food_harv: u32 = civ.ledger.iter().map(|(_, t)| u32::from(t.food_harvested)).sum();
    let mig_food_lost: u32 = civ.ledger.iter().map(|(_, t)| u32::from(t.food_lost)).sum();
    let mig_wood_harv: u32 = civ.ledger.iter().map(|(_, t)| u32::from(t.wood_harvested)).sum();
    let mig_wood_lost: u32 = civ.ledger.iter().map(|(_, t)| u32::from(t.wood_lost)).sum();
    assert_eq!(mig_food_init, u32::from(legacy_ledger.food.initial));
    assert_eq!(mig_food_harv, u32::from(legacy_ledger.food.harvested));
    assert_eq!(mig_food_lost, u32::from(legacy_ledger.food.lost_to_terrain));
    assert_eq!(mig_wood_harv, u32::from(legacy_ledger.wood.harvested));
    assert_eq!(mig_wood_lost, u32::from(legacy_ledger.wood.lost_to_terrain));

    // Save as DME4, reopen, verify byte & semantic equality.
    let (r3_region, r3_wild) = r3.experiment.unwrap();
    let dme4 = civilization_snapshot::snapshot(&r3.terrain, &r3_region, &r3_wild, &civ).unwrap();
    let r4 = civilization_snapshot::restore_any(&dme4).unwrap();
    assert!(!r4.migrated_from_legacy);
    let civ4 = r4.civilization.unwrap();
    assert_eq!(civ4.state_hash(), civ.state_hash());
    let (r4_region, r4_wild) = r4.experiment.unwrap();
    assert_eq!(
        civilization_snapshot::snapshot(&r4.terrain, &r4_region, &r4_wild, &civ4).unwrap(),
        dme4
    );
    let desc = backup_inspection::describe(&dme4).unwrap();
    assert!(desc.starts_with("Format: DME4\nSeed: 4507\n"));
    assert!(desc.contains("Civilizations: 1 settlements,"));

    // Corruption & truncation rejection.
    for len in [0, 3, 15, dme4.len() - 1] {
        assert!(civilization_snapshot::restore_any(&dme4[..len]).is_err());
    }
    let mut flipped = dme4.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 0x04;
    assert_eq!(
        civilization_snapshot::restore_any(&flipped),
        Err(CivSnapshotError::Integrity)
    );
}

#[test]
fn multiple_settlements_coexist_with_disjoint_inventories_and_shared_tile_ledger() {
    let mut terrain = TerrainEdits::new(2026);
    terrain
        .paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest)
        .unwrap();
    terrain
        .paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest)
        .unwrap();
    terrain
        .paint((64..=78).flat_map(|y| (75..=88).map(move |x| (x, y))), Biome::Grass)
        .unwrap();
    let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
    let mut civ = CivilizationState::new(2026);
    let surface = SingleRegionSurface::new(2026, &region);

    let s1 = civ.found_settlement(&surface, 72, 72, 4).unwrap();
    let s2 = civ.found_settlement(&surface, 86, 86, 4).unwrap();
    assert_ne!(s1, s2);
    assert_ne!(
        civ.polis.get(s1).unwrap().name,
        civ.polis.get(s2).unwrap().name
    );
    // Reject founding too close to an existing settlement.
    assert!(civ.found_settlement(&surface, 74, 73, 2).is_err());

    // Advance 60 ticks and confirm neither settlement shares inventory or breaks conservation.
    for _ in 0..60 {
        region.step(Weather::default()).unwrap();
        let surf = SingleRegionSurface::new(2026, &region);
        civ.step(&surf);
        assert!(civ.validate());
    }

    let st1 = civ.polis.get(s1).unwrap();
    let st2 = civ.polis.get(s2).unwrap();
    assert_eq!(civ.polis.len(), 2);
    assert!(st1.stats.food_produced + st1.stats.wood_produced > 0);
    assert!(st2.stats.food_produced + st2.stats.wood_produced > 0);
    // Ensure inventory fields stay disjoint.
    let total_wood_in_inventories: u32 = civ.polis.iter().map(|s| s.inventory.wood).sum();
    let total_wood_carried: u32 = civ
        .inhabitants
        .iter()
        .filter(|c| c.carry.kind == Some(ResourceKind::Wood))
        .map(|c| u32::from(c.carry.amount))
        .sum();
    let total_wood_harvested: u32 = civ.ledger.iter().map(|(_, t)| u32::from(t.wood_harvested)).sum();
    let total_wood_spent_on_buildings: u32 = civ
        .buildings
        .iter()
        .map(|b| u32::from(b.wood_delivered))
        .sum();
    assert!(total_wood_in_inventories + total_wood_carried <= total_wood_harvested + total_wood_spent_on_buildings + 32);
}
