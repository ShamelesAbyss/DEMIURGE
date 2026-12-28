use demiurge_core::biosphere::{BiosphereEcosystem, SPECIES_COUNT, SpeciesId};

#[test]
fn ecosystem_supports_all_16_species_and_evolves_deterministically() {
    let run = || {
        let mut eco = BiosphereEcosystem::new(4507, 512, 1024);
        eco.seed_starter_biome(256.0, 256.0, 12.0, 60);
        assert_eq!(SpeciesId::ALL.len(), SPECIES_COUNT);
        for tick in 0..80 {
            let shift = ((tick / 20) % 2) * 10 - 5;
            eco.step_tick(shift);
        }
        (
            eco.alive_total(),
            eco.pollination_events,
            eco.predation_events,
            eco.scavenged_events,
            eco.stats[0].history.len(),
        )
    };
    let a = run();
    let b = run();
    assert_eq!(a, b);
    assert!(a.0 > 0);
    assert!(a.1 > 0); // pollinators fired
    assert!(a.3 > 0); // scavengers fired
    assert!(a.4 > 0); // observatory ring buffer populated
}
