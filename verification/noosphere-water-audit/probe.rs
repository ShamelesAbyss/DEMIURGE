use demiurge_core::{
    biome_field::Biome,
    surface_dynamics::{FLUID_CAPACITY, SurfaceTick, Weather},
    surface_region::{REGION_TILES, SurfaceInput, SurfaceRegion},
    terrain_edits::TerrainEdits,
};
use eidolith::biosphere_v2::ConservationLedger;

/// Audit just the observed fixed tick, not an entire Lab session. No derived
/// balance is fed back into DEMIURGE and no EIDOLITH world is allocated.
fn audit_tick(tick: &SurfaceTick) -> Option<(i64, u64)> {
    let cap = REGION_TILES as u64 * u64::from(FLUID_CAPACITY);
    let amounts = [
        tick.water_before, tick.rain_added, tick.water_evaporated,
        tick.steam_generated, tick.water_after,
    ];
    if amounts.into_iter().any(|n| n > cap)
        || tick.rain_requested.checked_sub(tick.rain_rejected) != Some(tick.rain_added)
    {
        return None; // Unsupported/malformed receipt, not a proven imbalance.
    }
    let ledger = ConservationLedger {
        initial_water: tick.water_before as i64,
        rain_added: tick.rain_added as i64,
        evap_removed: tick.water_evaporated as i64,
        boundary_outflow: 0, // Fixed-size, closed Surface Lab.
        quenched_water: tick.steam_generated as i64, // One water unit per steam unit.
        steam_produced: tick.steam_generated as i64,
        lava_quenched: tick.stone_generated as i64,
        ..ConservationLedger::default()
    };
    Some((ledger.expected_water(), tick.water_after))
}

fn fixture() -> SurfaceRegion {
    let mut terrain = TerrainEdits::new(4507);
    terrain.paint([(256, 256), (257, 256)], Biome::Grass).unwrap();
    SurfaceRegion::new(&terrain, 257, 257).unwrap()
}

fn authoritative_mass(lab: &SurfaceRegion) -> u64 {
    lab.tiles().iter().map(|cell| u64::from(cell.water)).sum()
}

fn main() {}

#[test]
fn observed_weather_tick_passes_and_readout_does_not_mutate() {
    let mut lab = fixture();
    assert!(lab.inject(256, 256, SurfaceInput::Lava, 64).unwrap().accepted > 0);
    let before = authoritative_mass(&lab);
    let tick = lab.step(Weather { rain_per_tile: 7, evaporation_per_tile: 2 }).unwrap();
    assert_eq!(tick.water_before, before);
    assert!(tick.rain_added > 0);
    assert!(tick.water_evaporated > 0);
    assert!(tick.steam_generated > 0);
    let checkpoint = lab.checkpoint();
    let (expected, observed) = audit_tick(&tick).unwrap();
    assert_eq!(observed, authoritative_mass(&lab));
    assert_eq!(Some(expected), i64::try_from(observed).ok());
    assert_eq!(lab.checkpoint(), checkpoint);
    println!(
        "real tick={} before={} rain accepted={} overflow/rejected={} evaporation={} quench={} expected={} observed={}",
        lab.tick_count(), before, tick.rain_added, tick.rain_rejected, tick.water_evaporated,
        tick.steam_generated, expected, observed
    );

    let wrong = SurfaceTick { water_after: tick.water_after + 1, ..tick };
    let (expected, observed) = audit_tick(&wrong).unwrap();
    assert_ne!(Some(expected), i64::try_from(observed).ok());
    let malformed = SurfaceTick { rain_rejected: u64::MAX, ..tick };
    assert!(audit_tick(&malformed).is_none());
}

#[test]
fn cap_overflow_and_inter_tick_actions_have_distinct_accounting() {
    let mut lab = fixture();
    let pre_pour = authoritative_mass(&lab);
    let pour = lab.inject(257, 257, SurfaceInput::Water, 128).unwrap();
    assert!(pour.accepted > 0);
    let initial = authoritative_mass(&lab);
    assert_eq!(initial, pre_pour + u64::from(pour.accepted));
    let rain = lab.rain(257, 257, FLUID_CAPACITY).unwrap();
    assert!(rain.accepted > 0 && rain.rejected() > 0);
    let after_rain = authoritative_mass(&lab);
    assert_eq!(after_rain, initial + u64::from(rain.accepted));

    // First step clears the activation floor; manual Drain uses exact receipt.
    let first = lab.step(Weather::default()).unwrap();
    assert_eq!(first.water_before, after_rain);
    let before_drain = authoritative_mass(&lab);
    let drain = lab.drain(257, 257).unwrap();
    assert!(drain.removed > 0);
    let after_drain = authoritative_mass(&lab);
    assert_eq!(after_drain, before_drain - u64::from(drain.removed));

    let next = lab.step(Weather { rain_per_tile: u16::MAX, evaporation_per_tile: 0 }).unwrap();
    assert_eq!(next.water_before, after_drain);
    assert!(next.rain_rejected > 0);
    let (expected, observed) = audit_tick(&next).unwrap();
    assert_eq!(Some(expected), i64::try_from(observed).ok());
    assert_eq!(observed, authoritative_mass(&lab));
    println!(
        "manual Rain accepted={} rejected={}; Drain removed={}; next before={} accepted={} rejected={} expected={} observed={}",
        rain.accepted, rain.rejected(), drain.removed, next.water_before, next.rain_added,
        next.rain_rejected, expected, observed
    );
}
