use demiurge_core::cosmogenesis::{WorldArchetype, WorldGenSettings, WorldSizePreset};
use demiurge_core::engine_bridge::{GovernorMode, TitanheartRuntime};
use demiurge_core::omnisphere::OmnisphereWorld;
use demiurge_core::omnisphere::persistence::{PersistenceError, decode_dme5_bundle};
use demiurge_core::omnisphere::region_cache::RegionCoord;

#[test]
fn titanic_world_stays_sparse_and_bounded_under_cache_limit() {
    let settings = WorldGenSettings {
        name: String::from("Atlas Prime"),
        seed: 2026,
        size: WorldSizePreset::Titanic,
        archetype: WorldArchetype::Continents,
        ..WorldGenSettings::default()
    };
    let mut world = OmnisphereWorld::new(settings, 16);
    assert_eq!(world.side(), 8192);
    assert_eq!(world.total_addressable_regions(), 65_536);

    world.stream_around_camera(4096, 4096, 2);
    assert!(world.cache.resident_len() <= 16);
    assert!(world.cache.tracked_bytes() < 512 * 1024);

    // Edit far corner and verify dirty region survives eviction
    world.cell_mut(8190, 8190).unwrap().water = 777;
    world.stream_around_camera(100, 100, 3);
    assert!(world.cache.resident_len() <= 16);
    let restored = world.cell_mut(8190, 8190).unwrap().water;
    assert_eq!(restored, 777);
}

#[test]
fn cross_region_water_and_fire_propagate_across_seams() {
    let settings = WorldGenSettings {
        seed: 4507,
        size: WorldSizePreset::Small,
        ..WorldGenSettings::default()
    };
    let mut world = OmnisphereWorld::new(settings, 32);
    world.cache.ensure_resident(&world.settings, RegionCoord { rx: 0, ry: 0 });
    world.cache.ensure_resident(&world.settings, RegionCoord { rx: 1, ry: 0 });

    // Place high-head water on east edge of region (0,0) and dry low basin on west edge of (1,0)
    {
        let c0 = world.cell_mut(31, 10).unwrap();
        c0.elevation = 140;
        c0.water = 400;
    }
    {
        let c1 = world.cell_mut(32, 10).unwrap();
        c1.elevation = 90;
        c1.water = 0;
    }
    // Place fire on east edge next to dry timber on west edge of neighbor
    {
        let c0 = world.cell_mut(31, 15).unwrap();
        c0.fire = 80;
        c0.water = 0;
    }
    {
        let c1 = world.cell_mut(32, 15).unwrap();
        c1.fire = 0;
        c1.water = 0;
        c1.timber = 10;
    }

    let mut rt = TitanheartRuntime::new(4507, 512, 512, GovernorMode::Balanced).unwrap();
    world.step_tick(Some(&mut rt));
    assert!(world.seam_transfers >= 2);
    assert!(world.sample_or_cached(32, 10).unwrap().water > 0);
    assert!(world.sample_or_cached(32, 15).unwrap().fire > 0);
}

#[test]
fn dme5_bundle_round_trips_and_rejects_corruption() {
    let settings = WorldGenSettings {
        name: String::from("Celestial Ring"),
        seed: 8888,
        size: WorldSizePreset::Large,
        archetype: WorldArchetype::PangeaRing,
        ..WorldGenSettings::default()
    };
    let mut world = OmnisphereWorld::new(settings, 24);
    world.cell_mut(500, 500).unwrap().water = 321;
    world.cell_mut(500, 500).unwrap().magic = 222;
    world.step_tick(None);

    let civ_blob = b"DME4-stub-payload".to_vec();
    let brain_blob = b"BRN1-MNM1-stub".to_vec();
    let bytes = world.export_dme5(civ_blob.clone(), brain_blob.clone()).expect("encode");

    let (restored, r_civ, r_brain) = OmnisphereWorld::import_dme5(&bytes, 24).expect("decode");
    assert_eq!(restored.settings.name, "Celestial Ring");
    assert_eq!(restored.settings.size, WorldSizePreset::Large);
    assert_eq!(restored.tick, world.tick);
    assert_eq!(r_civ, civ_blob);
    assert_eq!(r_brain, brain_blob);
    let mut restored_mut = restored;
    assert_eq!(restored_mut.cell_mut(500, 500).unwrap().water, 321);
    assert_eq!(restored_mut.cell_mut(500, 500).unwrap().magic, 222);

    // Flip a byte -> CRC must reject
    let mut bad = bytes.clone();
    bad[10] ^= 0xFF;
    assert_eq!(decode_dme5_bundle(&bad).unwrap_err(), PersistenceError::ChecksumMismatch);

    // Truncated -> must reject
    assert!(decode_dme5_bundle(&bytes[..20]).is_err());
}

#[test]
fn dme5_migrates_legacy_dme4_bytes_verbatim() {
    // Confirm existing DEMIURGE DME4 snapshot payloads embed losslessly inside DME5
    let legacy = b"DME4\x01\x02\x03\x04legacy-pantheon-world";
    let settings = WorldGenSettings::preset_legacy_512(4507);
    let world = OmnisphereWorld::new(settings, 16);
    let dme5 = world.export_dme5(legacy.to_vec(), Vec::new()).unwrap();
    let (restored, embedded, _) = OmnisphereWorld::import_dme5(&dme5, 16).unwrap();
    assert_eq!(embedded.as_slice(), legacy);
    assert_eq!(restored.side(), 512);
}
