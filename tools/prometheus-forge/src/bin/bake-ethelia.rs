use eidolith_ethelia::{
    blueprint::{
        CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism,
        RegionalEnvironment,
    },
    foundry::{BakeTier, bake_portable_creature_package},
    taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId},
};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("pass a bake output directory")?,
    );
    for (name, plan, kingdom, moisture, crystal) in [
        (
            "aether_wisp",
            BodyPlan::AerostatMedusa,
            KingdomId::CelestialFloating,
            0.82,
            0.55,
        ),
        (
            "canopy_stag",
            BodyPlan::CervidQuadruped,
            KingdomId::VerdantWoodlands,
            0.65,
            0.10,
        ),
    ] {
        let blueprint = CreatureBlueprint::generate(
            EtheliaSeedKey::for_species(4507, 3, -2, plan as u32),
            kingdom,
            plan,
            DevelopmentalStage::MatureAdult,
            RegionalEnvironment {
                moisture,
                crystal_density: crystal,
                ..RegionalEnvironment::default()
            },
            DiscoveryTuning::default(),
            None,
        );
        let organism = ExpressedOrganism::from_blueprint(blueprint);
        let summary =
            bake_portable_creature_package(&organism, &out.join(name), BakeTier::MobileCompact)?;
        println!(
            "{name}: {} frames, species {}, atlas {:?}",
            summary.frame_count, summary.species_code, summary.atlas_size
        );
    }
    Ok(())
}
