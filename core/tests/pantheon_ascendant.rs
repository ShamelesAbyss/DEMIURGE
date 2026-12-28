use demiurge_core::civilization::ascendant::{
    AscendantStructure, CultureStyle, SettlementEra, citizen_biography, plan_organic_neighborhood,
};
use demiurge_core::cosmogenesis::BiomeKind;

#[test]
fn settlement_eras_and_organic_districts_scale_with_wonders() {
    let camp = SettlementEra::from_population(4, 0);
    let citadel = SettlementEra::from_population(620, 1);
    assert_eq!(camp, SettlementEra::NomadicCamp);
    assert_eq!(citadel, SettlementEra::AscendantCitadel);

    let camp_plan = plan_organic_neighborhood(camp, false, CultureStyle::Solarian);
    let city_plan = plan_organic_neighborhood(citadel, true, CultureStyle::Astral);
    assert!(city_plan.len() > camp_plan.len());
    assert!(city_plan.iter().any(|p| p.structure == AscendantStructure::FisheryHarbor));
    assert!(city_plan.iter().any(|p| p.structure == AscendantStructure::WonderCelestialGate));
    assert!(city_plan.iter().any(|p| p.structure == AscendantStructure::Castle));
    assert_eq!(CultureStyle::from_biome(BiomeKind::SnowPeak), CultureStyle::Boreal);
    let bio = citizen_biography(7, CultureStyle::Astral, "Builder", 14);
    assert!(bio.contains("Astral"));
}
