//! Bakes two original aquatic presentation profiles with the pinned EIDOLITH ETHELIA crate.
use eidolith_ethelia::{
    blueprint::{
        CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism,
        RegionalEnvironment,
    },
    foundry::{BakeTier, bake_portable_creature_package, validate_portable_package},
    taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId},
};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args_os().nth(1).ok_or("pass a new bake output directory")?);
    for (name, plan, moisture, crystal) in [
        ("shoal_glimmer", BodyPlan::AquaticPelagic, 0.82, 0.55),
        ("abyss_leviathan", BodyPlan::SerpentineSegmented, 0.65, 0.10),
    ] {
        let blueprint = CreatureBlueprint::generate(
            EtheliaSeedKey::for_species(4507, 3, -2, plan as u32),
            KingdomId::OceanicAbyssal,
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
        let dir = output.join(name);
        let summary = bake_portable_creature_package(&organism, &dir, BakeTier::MobileCompact)?;
        validate_portable_package(&dir)?;
        println!("{}: {} frames, {}", name, summary.frame_count, summary.species_code);
    }
    Ok(())
}
