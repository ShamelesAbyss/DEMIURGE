//! Crossing a loaded Lab edge never permits remote economy or unsafe births.
use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        architekton::{BuildingKind, BuildingRecord},
        hominis::Occupation,
        surface_access::{MultiRegionSurface, SingleRegionSurface},
    },
    surface_region::{SurfaceInput, SurfaceRegion},
    terrain_edits::TerrainEdits,
};

const SEED: u64 = 4507;

fn pair() -> [SurfaceRegion; 2] {
    let mut terrain = TerrainEdits::new(SEED);
    terrain.paint((27..=37).flat_map(|x| (7..=13).map(move |y| (x, y))),
        Biome::Grass).unwrap();
    [
        SurfaceRegion::new(&terrain, 31, 10).unwrap(),
        SurfaceRegion::new(&terrain, 32, 10).unwrap(),
    ]
}

#[test]
fn unloading_the_home_site_freezes_inventory_births_and_residents() {
    let regions = pair();
    let mut civ = CivilizationState::new(SEED);
    let both = MultiRegionSurface::new(SEED, 0, &regions);
    let sid = civ.found_settlement(&both, 33, 10, 2).unwrap();
    let id = civ.allocate_building_id();
    civ.buildings.push(BuildingRecord::new_complete(id, sid, BuildingKind::TimberHouse, 34, 10));
    civ.polis.get_mut(sid).unwrap().inventory.food = 40;
    // Establish normal derived capacity before unloading.
    civ.step(&MultiRegionSurface::new(SEED, 1, &regions));
    let residents_before = civ.inhabitants.clone();
    let camp_before = civ.polis.get(sid).unwrap().clone();
    let buildings_before = civ.buildings.clone();
    // A tick divisible by both the spoilage and growth intervals.
    let report = civ.step(&MultiRegionSurface::new(SEED, 40, &regions[..1]));
    assert_eq!(report.births, 0);
    assert_eq!(report.food_spoiled, 0);
    assert_eq!(&camp_before, civ.polis.get(sid).unwrap());
    assert_eq!(civ.inhabitants, residents_before);
    assert_eq!(civ.buildings, buildings_before);
    assert_eq!(civ.tick, 40);
}

#[test]
fn flooded_home_cannot_grow_then_drain_reopens_growth() {
    let [mut dry, _] = pair();
    let mut civ = CivilizationState::new(SEED);
    let sid = civ.found_settlement(&SingleRegionSurface::new(SEED, &dry), 29, 10, 2).unwrap();
    let id = civ.allocate_building_id();
    civ.buildings.push(BuildingRecord::new_complete(id, sid, BuildingKind::TimberHouse, 30, 10));
    civ.polis.get_mut(sid).unwrap().inventory.food = 40;
    assert_eq!(dry.rain(29, 10, 32).unwrap().changed_cells, 5);
    let mut control = dry.clone();
    assert_eq!(control.drain(29, 10).unwrap().removed, 160);
    let mut dry_civ = civ.clone();
    assert_eq!(civ.step(&MultiRegionSurface::new(SEED, 8, std::slice::from_ref(&dry))).births, 0);
    assert!(civ.polis.get(sid).unwrap().risk.site_flooded);
    assert_eq!(dry_civ.step(&MultiRegionSurface::new(SEED, 8, std::slice::from_ref(&control))).births, 1);
    assert!(!dry_civ.polis.get(sid).unwrap().risk.site_flooded);
}

#[test]
fn loaded_edge_worker_cannot_harvest_unloaded_farm() {
    let [west, mut east] = pair();
    let mut civ = CivilizationState::new(SEED);
    let sid = civ.found_settlement(&SingleRegionSurface::new(SEED, &west), 30, 10, 2).unwrap();
    civ.neural_enabled = false;
    for c in &mut civ.inhabitants {
        c.x = 31; c.y = 10; c.occupation = Occupation::Farmer;
        c.energy = 100; c.hunger = 0;
    }
    let id = civ.allocate_building_id();
    let mut farm = BuildingRecord::new_complete(id, sid, BuildingKind::Farm, 32, 10);
    farm.crop_growth = 3;
    civ.buildings.push(farm);
    let seeded = civ.clone();
    civ.step(&MultiRegionSurface::new(SEED, 1, std::slice::from_ref(&west)));
    assert_eq!(civ.buildings.iter().find(|b| b.id == id).unwrap().crop_growth, 3);
    let mut open = seeded.clone();
    open.step(&MultiRegionSurface::new(SEED, 1, &[west.clone(), east.clone()]));
    assert_eq!(open.buildings.iter().find(|b| b.id == id).unwrap().crop_growth, 0);
    east.inject(32, 10, SurfaceInput::Water, 32).unwrap();
    let mut wet = seeded;
    wet.step(&MultiRegionSurface::new(SEED, 1, &[west, east]));
    assert_eq!(wet.buildings.iter().find(|b| b.id == id).unwrap().crop_growth, 3);
}
