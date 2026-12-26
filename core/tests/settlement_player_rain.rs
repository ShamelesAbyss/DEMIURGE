//! Witness using the default world and the same Rain and Step operations as
//! WorldView's native host. This test does not drive Android's touch UI.
use demiurge_core::{
    WADE_MAX, settlement::Settlement, surface_dynamics::Weather, surface_region::SurfaceRegion,
    terrain_edits::TerrainEdits,
};

#[test]
fn one_center_rain_brush_interrupts_gathering_on_the_next_step() {
    let seed = 4507; // DEFAULT_WORLD_SEED
    let (x, y) = (256, 256); // Center of the default camera in the 512x512 world.
    let mut lab = SurfaceRegion::new(&TerrainEdits::new(seed), x, y).unwrap();
    lab.step(Weather::default()).unwrap(); // First Step activates and advances the lab.
    let mut camp = Settlement::found(&lab, x, y).unwrap();
    for _ in 0..3 {
        lab.step(Weather::default()).unwrap();
        assert!(camp.step(&lab).unwrap().site_safe);
    }
    assert_eq!((lab.tick_count(), camp.population(), camp.houses()), (4, 3, 1));
    let stocked = camp.ledger();
    assert_eq!(stocked.food.stored, 12);
    let (mut dry_lab, mut dry_camp) = (lab.clone(), camp.clone());

    // One tap at the camp: the native Rain handler passes 32 units per cell
    // to this cross brush. Two of the five cells land outside the active lab.
    let receipt = lab.rain(x, y, 32).unwrap();
    assert_eq!((receipt.requested, receipt.accepted, receipt.changed_cells), (96, 96, 3));
    assert_eq!(lab.tick_count(), 4);
    assert_eq!(camp.tick_count(), 4);
    assert_eq!(camp.ledger(), stocked);

    // Both paths now take the exact same default-Weather Step.
    lab.step(Weather::default()).unwrap();
    dry_lab.step(Weather::default()).unwrap();
    let wet = camp.step(&lab).unwrap();
    let dry = dry_camp.step(&dry_lab).unwrap();
    assert_eq!(lab.tick_count(), 5);
    assert!(lab.tile(x, y).unwrap().water > u16::from(WADE_MAX));
    assert!(dry_lab.tile(x, y).unwrap().water <= u16::from(WADE_MAX));
    assert!(!wet.site_safe);
    assert!(dry.site_safe);
    assert_eq!((wet.gathered_food, wet.gathered_wood, wet.fed, wet.deaths), (0, 0, 3, 0));
    assert_eq!((dry.gathered_food, dry.gathered_wood, dry.fed, dry.deaths), (9, 6, 3, 0));
    assert_eq!(camp.ledger().food.stored, 9);
    assert_eq!(dry_camp.ledger().food.stored, 18);
    assert_eq!(camp.ledger().food.used, stocked.food.used + 3);
    // Flooding blocks access, but doesn't destroy or refill unharvested stock.
    assert_eq!(camp.ledger().food.remaining, stocked.food.remaining);
    assert_eq!(camp.ledger().food.lost_to_terrain, stocked.food.lost_to_terrain);
    assert_eq!(camp.ledger().wood, stocked.wood);
    assert!(camp.validate() && dry_camp.validate());
}
