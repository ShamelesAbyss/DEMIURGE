//! Milestone 2 verification: HOMINIS physical workers, OIKONOMIA conservation,
//! Bridge passability, and ARCHITEKTON organic settlement growth.

use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        architekton::{BuildingKind, BuildingRecord, site_valid_for_building},
        hominis::Occupation,
        polis::ResourceKind,
        surface_access::SingleRegionSurface,
    },
    surface_dynamics::Weather,
    surface_region::{SurfaceInput, SurfaceRegion},
    terrain_edits::TerrainEdits,
};

#[test]
fn woodcutters_physically_harvest_and_deliver_conserved_timber_and_build_village() {
    let mut terrain = TerrainEdits::new(777);
    terrain
        .paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest)
        .unwrap();
    terrain
        .paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest)
        .unwrap();
    terrain
        .paint((76..=84).flat_map(|y| (76..=84).map(move |x| (x, y))), Biome::Grass)
        .unwrap();
    terrain
        .paint((70..=75).flat_map(|y| (82..=88).map(move |x| (x, y))), Biome::Hills)
        .unwrap();

    let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
    let mut civ = CivilizationState::new(777);
    let sid = civ
        .found_settlement(&SingleRegionSurface::new(777, &region), 80, 80, 7)
        .unwrap();

    let mut wood_delivered = 0u32;
    let mut stone_delivered = 0u32;
    let mut food_delivered = 0u32;
    let mut built = 0u32;
    for _ in 0..300 {
        region.step(Weather::default()).unwrap();
        let r = civ.step(&SingleRegionSurface::new(777, &region));
        wood_delivered += r.wood_delivered;
        stone_delivered += r.stone_delivered;
        food_delivered += r.food_delivered;
        built += r.buildings_completed;
        assert!(civ.validate(), "conservation invariant broken");
    }

    assert!(food_delivered > 0, "foragers/farmers must deliver food");
    assert!(wood_delivered > 0, "woodcutters must physically deliver timber");
    assert!(stone_delivered > 0 || civ.polis.get(sid).unwrap().stats.stone_produced > 0);
    assert!(
        built >= 2,
        "builders must complete real structures, built={built}, builder={:?}",
        civ.inhabitants.iter().find(|c| c.occupation == Occupation::Builder),
    );

    // Verify completed structures are real operational buildings.
    let completed = civ
        .buildings
        .iter()
        .filter(|b| b.settlement_id == sid && b.stage.is_operational())
        .count();
    assert!(completed >= 4, "expected >=4 completed buildings, got {completed}");
    assert!(civ.chronicle.total_len() >= 3);
}

#[test]
fn flooding_blocks_gathering_and_a_bridge_restores_shallow_passage() {
    let mut terrain = TerrainEdits::new(303);
    terrain
        .paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Sand)
        .unwrap();
    terrain
        .paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Sand)
        .unwrap();
    terrain.paint([(82, 80), (83, 80)], Biome::Forest).unwrap();
    let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
    // Create a shallow river channel at x = 81.
    for y in 76..=84 {
        region.inject(81, y, SurfaceInput::Water, 24).unwrap();
    }
    let surf = SingleRegionSurface::new(303, &region);
    let existing: Vec<BuildingRecord> = Vec::new();
    assert!(
        site_valid_for_building(&surf, &existing, BuildingKind::Bridge, 81, 80),
        "shallow channel between dry banks must accept a Bridge"
    );
    assert!(
        !site_valid_for_building(&surf, &existing, BuildingKind::TimberHouse, 81, 80),
        "houses must not be built in water"
    );

    // Without a bridge, pathfinder cannot cross x = 81.
    let no_bridges = std::collections::BTreeSet::new();
    assert!(
        demiurge_core::civilization::oikonomia::next_step_towards(
            &surf, &no_bridges, (80, 80), (82, 80), 64
        )
        .is_none()
    );

    // With a completed bridge at (81, 80), pathfinder crosses cleanly.
    let mut bridges = std::collections::BTreeSet::new();
    bridges.insert((81, 80));
    assert_eq!(
        demiurge_core::civilization::oikonomia::next_step_towards(
            &surf, &bridges, (80, 80), (82, 80), 64
        ),
        Some((81, 80))
    );
    assert!(Occupation::ALL.len() == 11);
    assert!(BuildingKind::ALL.len() == 17);
    let _ = ResourceKind::Wood;
}
