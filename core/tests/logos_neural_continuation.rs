//! Milestone 3 verification: LOGOS compact Q8 neural minds coordinated with
//! ANTHROPOS, mandatory conventional fallback, and BIT-EXACT continuation across
//! DME4 save + cold restore (closing PR #113's GNS2 continuation discrepancy).

use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        logos::{LOGOS_OUTPUTS, LogosController, LogosIntent, OutputAlleles, conventional_decide},
        surface_access::SingleRegionSurface,
    },
    civilization_snapshot,
    surface_dynamics::Weather,
    surface_region::{REGION_SIDE, SurfaceRegion},
    terrain_edits::TerrainEdits,
    wildlife_grid::WildlifeGrid,
};

#[test]
fn logos_neural_and_conventional_both_continue_bit_exact_across_dme4_restore() {
    for neural_enabled in [false, true] {
        let mut terrain = TerrainEdits::new(4507);
        terrain
            .paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest)
            .unwrap();
        terrain
            .paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest)
            .unwrap();
        let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
        let mut wildlife = WildlifeGrid::new(
            4507,
            REGION_SIDE,
            REGION_SIDE,
            vec![20; usize::from(REGION_SIDE).pow(2)],
        )
        .unwrap();

        let mut live = CivilizationState::new(4507);
        live.neural_enabled = neural_enabled;
        live.found_settlement(&SingleRegionSurface::new(4507, &region), 80, 80, 6)
            .unwrap();

        for _ in 0..40 {
            region.step(Weather::default()).unwrap();
            wildlife.step(|_, _| true).unwrap();
            live.step(&SingleRegionSurface::new(4507, &region));
            assert!(live.validate());
        }

        // Verify neural mode actually activated and updated hidden/delta state.
        if neural_enabled {
            assert!(
                live.inhabitants.iter().any(|c| c.logos.decisions > 0 && c.logos.hidden != [0; 6]),
                "neural controllers should have accumulated recurrent state"
            );
        }

        // Snapshot into DME4 and cold-restore into an independent world.
        let bytes = civilization_snapshot::snapshot(&terrain, &region, &wildlife, &live).unwrap();
        let restored_world = civilization_snapshot::restore_any(&bytes).unwrap();
        let (mut r_region, mut r_wild) = restored_world.experiment.unwrap();
        let mut restored = restored_world.civilization.unwrap();
        assert_eq!(live.state_hash(), restored.state_hash());

        // Advance BOTH worlds 120 more ticks and assert EXACT bit-for-bit equality every 20 ticks.
        for t in 1..=120 {
            region.step(Weather::default()).unwrap();
            r_region.step(Weather::default()).unwrap();
            wildlife.step(|_, _| true).unwrap();
            r_wild.step(|_, _| true).unwrap();
            let rep_a = live.step(&SingleRegionSurface::new(4507, &region));
            let rep_b = restored.step(&SingleRegionSurface::new(4507, &r_region));
            assert_eq!(rep_a, rep_b, "tick {t} neural={neural_enabled} report diverged");
            if t % 20 == 0 {
                assert_eq!(
                    live.state_hash(),
                    restored.state_hash(),
                    "tick {t} neural={neural_enabled} hash diverged after DME4 restore!"
                );
            }
        }
    }
}

#[test]
fn logos_controller_never_returns_illegal_intent_and_falls_back_cleanly() {
    let alleles = OutputAlleles::default();
    let mut ctrl = LogosController::new(demiurge_core::civilization::ids::InhabitantId(9), alleles, true);
    let mut legal = [false; LOGOS_OUTPUTS];
    legal[LogosIntent::Flee as usize] = true;
    let (intent, used_neural) = ctrl.decide([0, 0, 0, 0, 256, 0, 0, 0], legal);
    assert!(used_neural);
    assert_eq!(intent, LogosIntent::Flee);

    // Out-of-range sensor automatically triggers mandatory conventional fallback.
    let (fb_intent, fb_neural) = ctrl.decide([999, 0, 0, 0, 0, 0, 0, 0], [true; LOGOS_OUTPUTS]);
    assert!(!fb_neural);
    assert_eq!(
        fb_intent,
        conventional_decide([999, 0, 0, 0, 0, 0, 0, 0], [true; LOGOS_OUTPUTS], alleles)
    );
}
