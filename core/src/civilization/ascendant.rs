//! PANTHEON ASCENDANT — Cultural architecture, 7 settlement eras, organic
//! neighborhood zoning, expanded infrastructure/wonders, political institutions,
//! and historical biography synthesis.
//!
//! Composes directly on top of existing `polis`, `architekton`, `hominis`,
//! `oikonomia`, `imperium`, `concordia`, and `memoria` without breaking any
//! `DME4` save format or existing Pantheon regression test.

use crate::cosmogenesis::BiomeKind;

/// Seven progressive eras from primitive camp to ascendant citadel.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettlementEra {
    #[default]
    NomadicCamp = 0,
    Hamlet = 1,
    Village = 2,
    Town = 3,
    City = 4,
    Metropolis = 5,
    AscendantCitadel = 6,
}

impl SettlementEra {
    pub const fn from_population(pop: usize, monument_count: usize) -> Self {
        if pop >= 500 && monument_count >= 1 {
            Self::AscendantCitadel
        } else if pop >= 220 {
            Self::Metropolis
        } else if pop >= 90 {
            Self::City
        } else if pop >= 35 {
            Self::Town
        } else if pop >= 16 {
            Self::Village
        } else if pop >= 7 {
            Self::Hamlet
        } else {
            Self::NomadicCamp
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::NomadicCamp => "Nomadic Camp",
            Self::Hamlet => "Hamlet",
            Self::Village => "Village",
            Self::Town => "Town",
            Self::City => "City",
            Self::Metropolis => "Metropolis",
            Self::AscendantCitadel => "Ascendant Citadel",
        }
    }
}

/// Distinct cultural & architectural palettes chosen from founding biome & seed.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CultureStyle {
    #[default]
    Solarian = 0, // warm sandstone, terracotta & burnished gold
    Boreal = 1,   // dark timber, slate roofs & silver iron
    Duneclad = 2, // ochre adobe, turquoise domes & brass
    Astral = 3,   // alabaster stone, indigo glass & aether crystal
}

impl CultureStyle {
    pub const ALL: [Self; 4] = [Self::Solarian, Self::Boreal, Self::Duneclad, Self::Astral];

    pub const fn from_biome(biome: BiomeKind) -> Self {
        match biome {
            BiomeKind::SnowPeak | BiomeKind::FrozenLake | BiomeKind::RockyFoothills => Self::Boreal,
            BiomeKind::Desert | BiomeKind::Beach | BiomeKind::VolcanicWasteland => Self::Duneclad,
            BiomeKind::AetherGrove | BiomeKind::CrystalSteppe => Self::Astral,
            _ => Self::Solarian,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Solarian => "Solarian",
            Self::Boreal => "Boreal",
            Self::Duneclad => "Duneclad",
            Self::Astral => "Astral",
        }
    }

    /// Primary `(wall_rgb, roof_rgb, accent_rgb)` palette for procedural architecture.
    pub const fn palette(self) -> ([u8; 3], [u8; 3], [u8; 3]) {
        match self {
            Self::Solarian => ([218, 200, 166], [168, 72, 48], [238, 198, 92]),
            Self::Boreal => ([116, 92, 70], [72, 90, 108], [186, 206, 224]),
            Self::Duneclad => ([224, 186, 128], [58, 146, 152], [236, 194, 102]),
            Self::Astral => ([224, 226, 238], [62, 68, 128], [122, 232, 226]),
        }
    }
}

/// Expanded architectural library spanning civic, residential, maritime, defense & wonders.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AscendantStructure {
    Campfire,
    Tent,
    TimberHut,
    Townhouse,
    Manor,
    Farmstead,
    Granary,
    LumberCamp,
    Quarry,
    Mine,
    FisheryHarbor,
    Workshop,
    MarketSquare,
    Library,
    Temple,
    CivicCenter,
    Palace,
    FortificationWall,
    Watchtower,
    Castle,
    PavedRoad,
    Bridge,
    // 4 Monumental Wonders (64×64 in AESTHERA atlas)
    WonderSunSpire,
    WonderGrandArchive,
    WonderCelestialGate,
    WonderSeaColossus,
}

impl AscendantStructure {
    pub const fn is_wonder(self) -> bool {
        matches!(
            self,
            Self::WonderSunSpire
                | Self::WonderGrandArchive
                | Self::WonderCelestialGate
                | Self::WonderSeaColossus
        )
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Campfire => "Campfire",
            Self::Tent => "Tent",
            Self::TimberHut => "Timber Hut",
            Self::Townhouse => "Townhouse",
            Self::Manor => "Manor",
            Self::Farmstead => "Farmstead",
            Self::Granary => "Granary",
            Self::LumberCamp => "Lumber Camp",
            Self::Quarry => "Quarry",
            Self::Mine => "Mine",
            Self::FisheryHarbor => "Fishery Harbor",
            Self::Workshop => "Workshop",
            Self::MarketSquare => "Market Square",
            Self::Library => "Library",
            Self::Temple => "Temple",
            Self::CivicCenter => "Civic Center",
            Self::Palace => "Palace",
            Self::FortificationWall => "Wall",
            Self::Watchtower => "Watchtower",
            Self::Castle => "Castle",
            Self::PavedRoad => "Paved Road",
            Self::Bridge => "Bridge",
            Self::WonderSunSpire => "Sun Spire",
            Self::WonderGrandArchive => "Grand Archive",
            Self::WonderCelestialGate => "Celestial Gate",
            Self::WonderSeaColossus => "Sea Colossus",
        }
    }
}

/// Functional urban district zones enabling organic neighborhoods instead of scattered icons.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DistrictZone {
    CivicCore,
    MarketDistrict,
    ResidentialQuarter,
    AgriculturalBelt,
    HarborIndustrial,
    DefensivePerimeter,
}

/// Planned parcel within an organic neighborhood layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedParcel {
    pub dx: i8,
    pub dy: i8,
    pub zone: DistrictZone,
    pub structure: AscendantStructure,
}

/// Generate a coherent organic settlement masterplan scaled to `era` & `has_coast`.
pub fn plan_organic_neighborhood(
    era: SettlementEra,
    has_coast: bool,
    culture: CultureStyle,
) -> Vec<PlannedParcel> {
    let mut plan = Vec::with_capacity(64);
    // Core civic plaza
    plan.push(PlannedParcel { dx: 0, dy: 0, zone: DistrictZone::CivicCore, structure: if matches!(era, SettlementEra::NomadicCamp) { AscendantStructure::Campfire } else { AscendantStructure::CivicCenter } });
    // Cardinal paved roads forming readable arteries
    for r in 1..=(era as i8).clamp(1, 5) {
        plan.push(PlannedParcel { dx: r, dy: 0, zone: DistrictZone::CivicCore, structure: AscendantStructure::PavedRoad });
        plan.push(PlannedParcel { dx: -r, dy: 0, zone: DistrictZone::CivicCore, structure: AscendantStructure::PavedRoad });
        plan.push(PlannedParcel { dx: 0, dy: r, zone: DistrictZone::CivicCore, structure: AscendantStructure::PavedRoad });
        plan.push(PlannedParcel { dx: 0, dy: -r, zone: DistrictZone::CivicCore, structure: AscendantStructure::PavedRoad });
    }
    // Housing ring
    let housing = match era {
        SettlementEra::NomadicCamp => AscendantStructure::Tent,
        SettlementEra::Hamlet | SettlementEra::Village => AscendantStructure::TimberHut,
        SettlementEra::Town | SettlementEra::City => AscendantStructure::Townhouse,
        _ => AscendantStructure::Manor,
    };
    for &(dx, dy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        plan.push(PlannedParcel { dx, dy, zone: DistrictZone::ResidentialQuarter, structure: housing });
    }
    if era as u8 >= SettlementEra::Village as u8 {
        plan.push(PlannedParcel { dx: 2, dy: 1, zone: DistrictZone::MarketDistrict, structure: AscendantStructure::MarketSquare });
        plan.push(PlannedParcel { dx: -2, dy: 1, zone: DistrictZone::AgriculturalBelt, structure: AscendantStructure::Farmstead });
        plan.push(PlannedParcel { dx: -2, dy: -1, zone: DistrictZone::AgriculturalBelt, structure: AscendantStructure::Granary });
        plan.push(PlannedParcel { dx: 2, dy: -1, zone: DistrictZone::HarborIndustrial, structure: AscendantStructure::Workshop });
    }
    if era as u8 >= SettlementEra::Town as u8 {
        plan.push(PlannedParcel { dx: 0, dy: -2, zone: DistrictZone::CivicCore, structure: AscendantStructure::Temple });
        plan.push(PlannedParcel { dx: -1, dy: -2, zone: DistrictZone::CivicCore, structure: AscendantStructure::Library });
        if has_coast {
            plan.push(PlannedParcel { dx: 3, dy: 1, zone: DistrictZone::HarborIndustrial, structure: AscendantStructure::FisheryHarbor });
        }
    }
    if era as u8 >= SettlementEra::City as u8 {
        plan.push(PlannedParcel { dx: 0, dy: -3, zone: DistrictZone::CivicCore, structure: AscendantStructure::Palace });
        plan.push(PlannedParcel { dx: 3, dy: -3, zone: DistrictZone::DefensivePerimeter, structure: AscendantStructure::Watchtower });
        plan.push(PlannedParcel { dx: -3, dy: -3, zone: DistrictZone::DefensivePerimeter, structure: AscendantStructure::Watchtower });
        plan.push(PlannedParcel { dx: 3, dy: 3, zone: DistrictZone::DefensivePerimeter, structure: AscendantStructure::Watchtower });
        plan.push(PlannedParcel { dx: -3, dy: 3, zone: DistrictZone::DefensivePerimeter, structure: AscendantStructure::Watchtower });
    }
    if era as u8 >= SettlementEra::Metropolis as u8 {
        plan.push(PlannedParcel { dx: -2, dy: -3, zone: DistrictZone::DefensivePerimeter, structure: AscendantStructure::Castle });
    }
    if era == SettlementEra::AscendantCitadel {
        let wonder = match culture {
            CultureStyle::Solarian => AscendantStructure::WonderSunSpire,
            CultureStyle::Boreal => AscendantStructure::WonderGrandArchive,
            CultureStyle::Duneclad => AscendantStructure::WonderSeaColossus,
            CultureStyle::Astral => AscendantStructure::WonderCelestialGate,
        };
        plan.push(PlannedParcel { dx: 2, dy: -3, zone: DistrictZone::CivicCore, structure: wonder });
    }
    plan
}

/// Governance form influencing tax, morale, expansion, and schism likelihood.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PoliticalSystem {
    #[default]
    ElderCouncil = 0,
    Monarchy = 1,
    MerchantRepublic = 2,
    Theocracy = 3,
    AetherConclave = 4,
}

/// Rich citizen narrative biography generated deterministically from citizen identity.
pub fn citizen_biography(name_id: u64, culture: CultureStyle, role: &str, deeds: u32) -> String {
    const EPITHETS: [&str; 8] = [
        "Dawn-Keeper", "Stone-Binder", "Tide-Watcher", "Ash-Walker",
        "Star-Seeker", "Hearth-Warden", "Reed-Singer", "Ridge-Strider",
    ];
    let ep = EPITHETS[(name_id as usize) % EPITHETS.len()];
    format!(
        "{} {ep} ({}, {role}) — {deeds} recorded deeds",
        culture.label(),
        match name_id % 3 {
            0 => "Veteran",
            1 => "Artisan",
            _ => "Pioneer",
        }
    )
}
