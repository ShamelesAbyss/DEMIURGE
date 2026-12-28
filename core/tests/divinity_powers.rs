use demiurge_core::biosphere::BiosphereEcosystem;
use demiurge_core::cosmogenesis::{BiomeKind, WorldGenSettings};
use demiurge_core::divinity::{
    BrushSize, POWER_COUNT, PowerCategory, PowerId, PowerIntensity, cast_power,
};
use demiurge_core::omnisphere::OmnisphereWorld;

#[test]
fn all_48_powers_execute_and_search_works() {
    let mut world = OmnisphereWorld::new(WorldGenSettings::default(), 32);
    let mut eco = BiosphereEcosystem::new(4507, 512, 512);
    assert_eq!(PowerId::ALL.len(), POWER_COUNT);
    assert_eq!(PowerCategory::ALL.len(), 5);

    for &power in &PowerId::ALL {
        let outcome = cast_power(
            power,
            &mut world,
            &mut eco,
            64,
            64,
            BrushSize::Small,
            PowerIntensity::Standard,
        );
        assert!(outcome.vfx.is_some(), "power {power:?} missing VFX event");
    }

    // Specific authoritative mutation proofs
    let o_aether = cast_power(
        PowerId::TransmuteAether,
        &mut world,
        &mut eco,
        100,
        100,
        BrushSize::Medium,
        PowerIntensity::Cataclysmic,
    );
    assert!(o_aether.tiles_changed > 5);
    assert_eq!(world.sample_or_cached(100, 100).unwrap().biome, BiomeKind::AetherGrove);

    let o_fire = cast_power(PowerId::Wildfire, &mut world, &mut eco, 110, 110, BrushSize::Small, PowerIntensity::Standard);
    assert!(o_fire.tiles_changed > 0);
    let o_quench = cast_power(PowerId::Quench, &mut world, &mut eco, 110, 110, BrushSize::Small, PowerIntensity::Standard);
    assert!(o_quench.tiles_changed > 0);
    assert_eq!(world.sample_or_cached(110, 110).unwrap().fire, 0);

    assert!(!PowerId::search("meteor").is_empty());
    assert!(!PowerId::search("aether").is_empty());
    assert_eq!(PowerId::search("").len(), POWER_COUNT);
}
