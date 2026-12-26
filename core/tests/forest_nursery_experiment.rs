//! Test-only prototype. No host calls this regrowth policy.
use demiurge_core::{
    biome_field::Biome,
    lab_snapshot,
    surface_dynamics::Weather,
    surface_region::{REGION_SIDE, REGION_TILES, SurfaceRegion},
    terrain_edits::TerrainEdits,
    wildlife_grid::{Species, WildlifeGrid, WildlifeTick},
};

const SITE: (u16, u16) = (80, 80);
const SEED: u64 = 4507;
const WADING_WATER_LIMIT: u16 = 4;
const DRY: Weather = Weather { rain_per_tile: 0, evaporation_per_tile: 64 };

fn finish_nursery_tick(
    surface: &SurfaceRegion,
    wildlife: &mut WildlifeGrid,
    site: (u16, u16),
) -> (u16, WildlifeTick) {
    assert_eq!(wildlife.dimensions(), (REGION_SIDE, REGION_SIDE));
    assert_eq!(wildlife.tick_count().checked_add(1), Some(surface.tick_count()));
    let (ox, oy) = surface.origin();
    let passable = |x, y| {
        let tile = surface.tile(ox + x, oy + y).unwrap();
        tile.water <= WADING_WATER_LIMIT && tile.lava == 0 && !tile.burning
    };
    let mut grown = 0;
    if surface.tick_count().is_multiple_of(4) && surface.baseline_biome(site.0, site.1) == Some(Biome::Forest) {
        let tile = surface.tile(site.0, site.1).unwrap();
        let (x, y) = (site.0 - ox, site.1 - oy);
        let i = usize::from(y) * usize::from(REGION_SIDE) + usize::from(x);
        let before = wildlife.forage()[i];
        // The timed window is moisture, not biological maturity. A forest
        // with no surviving forage cannot reseed itself under this policy.
        if passable(x, y) && tile.water != 0 && before > 0 && before < tile.fuel / 8 {
            assert!(wildlife.set_forage(x, y, before + 1));
            grown = 1;
        }
    }
    (grown, wildlife.step(passable).unwrap())
}

fn seeded_forest() -> (TerrainEdits, SurfaceRegion, WildlifeGrid, usize) {
    let mut terrain = TerrainEdits::new(SEED);
    terrain.paint([SITE], Biome::Forest).unwrap();
    let surface = SurfaceRegion::new(&terrain, SITE.0, SITE.1).unwrap();
    let (ox, oy) = surface.origin();
    let i = usize::from(SITE.1 - oy) * usize::from(REGION_SIDE) + usize::from(SITE.0 - ox);
    let mut forage = vec![0; REGION_TILES];
    forage[i] = 1;
    let wildlife = WildlifeGrid::new(SEED, REGION_SIDE, REGION_SIDE, forage).unwrap();
    (terrain, surface, wildlife, i)
}

#[test]
fn moist_seeded_forest_recovers_by_window_and_exactly_replays_a_legacy_save() {
    let (terrain, mut surface, mut wildlife, i) = seeded_forest();
    for tick in 1..=4 {
        surface.step(DRY).unwrap();
        surface.rain(SITE.0, SITE.1, 3).unwrap();
        assert_eq!(surface.tile(SITE.0, SITE.1).unwrap().water, 3);
        let (grown, report) = finish_nursery_tick(&surface, &mut wildlife, SITE);
        assert_eq!(grown, u16::from(tick == 4));
        assert_eq!(report.forage_before, u64::from(1 + grown));
        assert_eq!(report.forage_after, report.forage_before);
    }
    assert_eq!(wildlife.forage()[i], 2);
    let bytes = lab_snapshot::snapshot(&terrain, &surface, &wildlife).unwrap();
    let reopened = lab_snapshot::restore(&bytes).unwrap();
    let (mut restored_surface, mut restored_wildlife) = reopened.experiment.unwrap();
    assert_eq!(
        lab_snapshot::snapshot(&reopened.terrain, &restored_surface, &restored_wildlife).unwrap(),
        bytes,
    );

    let (ox, oy) = surface.origin();
    for candidate in [&mut wildlife, &mut restored_wildlife] {
        candidate.spawn(Species::Grazer, SITE.0 - ox, SITE.1 - oy, 32, |_, _| true).unwrap();
    }
    for tick in 5..=12 {
        for candidate in [&mut surface, &mut restored_surface] {
            candidate.step(DRY).unwrap();
            candidate.rain(SITE.0, SITE.1, 3).unwrap();
        }
        let (grown, report) = finish_nursery_tick(&surface, &mut wildlife, SITE);
        assert_eq!((grown, report), finish_nursery_tick(&restored_surface, &mut restored_wildlife, SITE));
        assert_eq!(grown, 0); // The grazer depletes the seed stock before the next window.
        assert_eq!(report.forage_eaten, if tick == 5 { 2 } else { 0 });
        assert_eq!(report.forage_after + report.forage_eaten, report.forage_before);
        assert_eq!(wildlife.checkpoint(), restored_wildlife.checkpoint());
        assert_eq!(
            lab_snapshot::snapshot(&terrain, &surface, &wildlife).unwrap(),
            lab_snapshot::snapshot(&reopened.terrain, &restored_surface, &restored_wildlife).unwrap(),
        );
    }
}

#[test]
fn dry_or_flooded_nursery_cannot_regrow() {
    for rain in [0, 24] {
        let (_, mut surface, mut wildlife, i) = seeded_forest();
        for _ in 0..4 {
            surface.step(DRY).unwrap();
            surface.rain(SITE.0, SITE.1, rain).unwrap();
            assert_eq!(surface.tile(SITE.0, SITE.1).unwrap().water, rain);
            assert_eq!(finish_nursery_tick(&surface, &mut wildlife, SITE).0, 0);
        }
        assert_eq!(wildlife.forage()[i], 1);
    }
}
