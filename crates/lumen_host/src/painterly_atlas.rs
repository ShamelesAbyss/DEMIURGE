//! AESTHERA III — Baked 2048x2048 Painterly Studio Atlas UV Table.
//!
//! Maps directly to `assets/runtime/aesthera_painterly_2048.png`, uploaded
//! into EIDOLITH Vulkan `u_surveyor_atlas` (slot 1) with the top-left
//! 512x512 legacy Hearthwatch quadrant strictly reserved and empty.

use crate::aesthera_atlas::DioramaPiece;

pub const PAINTERLY_ATLAS_SIZE: usize = 2048;
pub const PAINTERLY_ATLAS_SELECTOR: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PainterlySprite {
    WalledCitadel = 0,
    CliffCastle = 1,
    SnowPeaks = 2,
    CliffWaterfall = 3,
    OakGrove = 4,
    AlpineSpruce = 5,
    SunSpireWonder = 6,
    AetherSanctum = 7,
    TerracottaCottage = 8,
    CobaltCottage = 9,
    StoneBridge = 10,
    MarbleRuins = 11,
    Watchtower = 12,
    Farmstead = 13,
    Watermill = 14,
    MarketSquare = 15,
    HarborPier = 16,
    Gatehouse = 17,
    Aqueduct = 18,
    Blacksmith = 19,
    MarbleObelisk = 20,
    MeadowFlowers = 21,
    AetherCrystal = 22,
    RiverWillow = 23,
    StoneColossus = 24,
    HornedTitan = 25,
    CrimsonDrake = 26,
    SapphireWyvern = 27,
    TundraMammoth = 28,
    CanopyStag = 29,
    DuskProwler = 30,
    Villagers = 31,
    AetherLanternYoung = 32,
    AetherLanternMature = 33,
    DuskProwlerDen = 34,
}

impl PainterlySprite {
    pub const COUNT: usize = 35;
    pub const ALL: [Self; Self::COUNT] = [
        Self::WalledCitadel,
        Self::CliffCastle,
        Self::SnowPeaks,
        Self::CliffWaterfall,
        Self::OakGrove,
        Self::AlpineSpruce,
        Self::SunSpireWonder,
        Self::AetherSanctum,
        Self::TerracottaCottage,
        Self::CobaltCottage,
        Self::StoneBridge,
        Self::MarbleRuins,
        Self::Watchtower,
        Self::Farmstead,
        Self::Watermill,
        Self::MarketSquare,
        Self::HarborPier,
        Self::Gatehouse,
        Self::Aqueduct,
        Self::Blacksmith,
        Self::MarbleObelisk,
        Self::MeadowFlowers,
        Self::AetherCrystal,
        Self::RiverWillow,
        Self::StoneColossus,
        Self::HornedTitan,
        Self::CrimsonDrake,
        Self::SapphireWyvern,
        Self::TundraMammoth,
        Self::CanopyStag,
        Self::DuskProwler,
        Self::Villagers,
        Self::AetherLanternYoung,
        Self::AetherLanternMature,
        Self::DuskProwlerDen,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::WalledCitadel => "walled_citadel",
            Self::CliffCastle => "cliff_castle",
            Self::SnowPeaks => "snow_peaks",
            Self::CliffWaterfall => "cliff_waterfall",
            Self::OakGrove => "oak_grove",
            Self::AlpineSpruce => "alpine_spruce",
            Self::SunSpireWonder => "sun_spire_wonder",
            Self::AetherSanctum => "aether_sanctum",
            Self::TerracottaCottage => "terracotta_cottage",
            Self::CobaltCottage => "cobalt_cottage",
            Self::StoneBridge => "stone_bridge",
            Self::MarbleRuins => "marble_ruins",
            Self::Watchtower => "watchtower",
            Self::Farmstead => "farmstead",
            Self::Watermill => "watermill",
            Self::MarketSquare => "market_square",
            Self::HarborPier => "harbor_pier",
            Self::Gatehouse => "gatehouse",
            Self::Aqueduct => "aqueduct",
            Self::Blacksmith => "blacksmith",
            Self::MarbleObelisk => "marble_obelisk",
            Self::MeadowFlowers => "meadow_flowers",
            Self::AetherCrystal => "aether_crystal",
            Self::RiverWillow => "river_willow",
            Self::StoneColossus => "stone_colossus",
            Self::HornedTitan => "horned_titan",
            Self::CrimsonDrake => "crimson_drake",
            Self::SapphireWyvern => "sapphire_wyvern",
            Self::TundraMammoth => "tundra_mammoth",
            Self::CanopyStag => "canopy_stag",
            Self::DuskProwler => "dusk_prowler",
            Self::Villagers => "villagers",
            Self::AetherLanternYoung => "aether_lantern_young",
            Self::AetherLanternMature => "aether_lantern_mature",
            Self::DuskProwlerDen => "dusk_prowler_den",
        }
    }

    /// Exact normalized UV rect `[u0, v0, u1, v1]` inside `aesthera_painterly_2048.png`.
    pub const fn uv(self) -> [f32; 4] {
        match self {
            Self::WalledCitadel => [0.260742, 0.002930, 0.489258, 0.247070],
            Self::CliffCastle => [0.519531, 0.002930, 0.729980, 0.247070],
            Self::SnowPeaks => [0.752930, 0.020020, 0.997070, 0.229980],
            Self::CliffWaterfall => [0.002930, 0.264648, 0.247070, 0.485352],
            Self::OakGrove => [0.252930, 0.260742, 0.497070, 0.488770],
            Self::AlpineSpruce => [0.505371, 0.252930, 0.744629, 0.497070],
            Self::SunSpireWonder => [0.805664, 0.252930, 0.943848, 0.497070],
            Self::AetherSanctum => [0.012207, 0.502930, 0.237793, 0.747070],
            Self::TerracottaCottage => [0.252930, 0.510742, 0.372070, 0.614258],
            Self::CobaltCottage => [0.380859, 0.502930, 0.494141, 0.622070],
            Self::StoneBridge => [0.502930, 0.519531, 0.622070, 0.605469],
            Self::MarbleRuins => [0.627930, 0.504883, 0.747070, 0.620117],
            Self::Watchtower => [0.778320, 0.502930, 0.846680, 0.622070],
            Self::Farmstead => [0.877930, 0.514160, 0.997070, 0.610352],
            Self::Watermill => [0.252930, 0.637207, 0.372070, 0.737793],
            Self::MarketSquare => [0.377930, 0.649414, 0.497070, 0.725098],
            Self::HarborPier => [0.502930, 0.641113, 0.622070, 0.733398],
            Self::Gatehouse => [0.631348, 0.627930, 0.743652, 0.747070],
            Self::Aqueduct => [0.752930, 0.631348, 0.872070, 0.743164],
            Self::Blacksmith => [0.878418, 0.627930, 0.996094, 0.747070],
            Self::MarbleObelisk => [0.002930, 0.753418, 0.122070, 0.871582],
            Self::MeadowFlowers => [0.127930, 0.771484, 0.247070, 0.853516],
            Self::AetherCrystal => [0.252930, 0.757324, 0.372070, 0.867676],
            Self::RiverWillow => [0.377930, 0.755371, 0.497070, 0.869629],
            Self::StoneColossus => [0.508301, 0.752930, 0.616699, 0.872070],
            Self::HornedTitan => [0.632324, 0.752930, 0.742676, 0.872070],
            Self::CrimsonDrake => [0.752930, 0.755859, 0.872070, 0.868652],
            Self::SapphireWyvern => [0.877930, 0.754395, 0.997070, 0.870117],
            Self::TundraMammoth => [0.002930, 0.884277, 0.122070, 0.990234],
            Self::CanopyStag => [0.129395, 0.877930, 0.245117, 0.997070],
            Self::DuskProwler => [0.252930, 0.898438, 0.372070, 0.976074],
            Self::Villagers => [0.377930, 0.892578, 0.497070, 0.981934],
            Self::AetherLanternYoung => lantern_uv(1024.0),
            Self::AetherLanternMature => lantern_uv(1152.0),
            Self::DuskProwlerDen => [1534.0/2048.0,478.0/2048.0,1618.0/2048.0,546.0/2048.0],
        }
    }

    pub const fn aspect(self) -> f32 {
        match self {
            Self::WalledCitadel => 0.9360,
            Self::CliffCastle => 0.8620,
            Self::SnowPeaks => 1.1628,
            Self::CliffWaterfall => 1.1062,
            Self::OakGrove => 1.0707,
            Self::AlpineSpruce => 0.9800,
            Self::SunSpireWonder => 0.5660,
            Self::AetherSanctum => 0.9240,
            Self::TerracottaCottage => 1.1509,
            Self::CobaltCottage => 0.9508,
            Self::StoneBridge => 1.3864,
            Self::MarbleRuins => 1.0339,
            Self::Watchtower => 0.5738,
            Self::Farmstead => 1.2386,
            Self::Watermill => 1.1845,
            Self::MarketSquare => 1.5742,
            Self::HarborPier => 1.2910,
            Self::Gatehouse => 0.9426,
            Self::Aqueduct => 1.0655,
            Self::Blacksmith => 0.9877,
            Self::MarbleObelisk => 1.0083,
            Self::MeadowFlowers => 1.4524,
            Self::AetherCrystal => 1.0796,
            Self::RiverWillow => 1.0427,
            Self::StoneColossus => 0.9098,
            Self::HornedTitan => 0.9262,
            Self::CrimsonDrake => 1.0563,
            Self::SapphireWyvern => 1.0295,
            Self::TundraMammoth => 1.1244,
            Self::CanopyStag => 0.9713,
            Self::DuskProwler => 1.5346,
            Self::Villagers => 1.3333,
            Self::AetherLanternYoung | Self::AetherLanternMature => 1.0,
            Self::DuskProwlerDen => 84.0 / 68.0,
        }
    }
}

// The host-only forge packs the 124px sprite with a 2px gutter.
const fn lantern_uv(x: f32) -> [f32; 4] {
    [(x + 2.0) / 2048.0, 1794.0 / 2048.0, (x + 126.0) / 2048.0, 1918.0 / 2048.0]
}

/// Map legacy procedural `DioramaPiece` IDs to their painterly HD equivalents.
pub const fn from_diorama_piece(piece: DioramaPiece) -> PainterlySprite {
    match piece {
        DioramaPiece::WalledCitadel => PainterlySprite::WalledCitadel,
        DioramaPiece::CliffCastle => PainterlySprite::CliffCastle,
        DioramaPiece::SunSpireWonder => PainterlySprite::SunSpireWonder,
        DioramaPiece::GrandArchiveWonder => PainterlySprite::AetherSanctum,
        DioramaPiece::CelestialGateWonder => PainterlySprite::Gatehouse,
        DioramaPiece::SeaColossusWonder => PainterlySprite::HarborPier,
        DioramaPiece::TerracottaCottage => PainterlySprite::TerracottaCottage,
        DioramaPiece::CobaltCottage => PainterlySprite::CobaltCottage,
        DioramaPiece::StoneBridgeH | DioramaPiece::StoneBridgeDiag => PainterlySprite::StoneBridge,
        DioramaPiece::MarbleRuinsRotunda | DioramaPiece::MarbleRuinsArch => PainterlySprite::MarbleRuins,
        DioramaPiece::AlpineSnowPeak => PainterlySprite::SnowPeaks,
        DioramaPiece::CliffEscarpment => PainterlySprite::CliffWaterfall,
        DioramaPiece::OakGroveCluster => PainterlySprite::OakGrove,
        DioramaPiece::SpruceStandCluster => PainterlySprite::AlpineSpruce,
        DioramaPiece::StoneColossus => PainterlySprite::StoneColossus,
        DioramaPiece::HornedEarthTitan => PainterlySprite::HornedTitan,
        DioramaPiece::CrimsonDrake => PainterlySprite::CrimsonDrake,
        DioramaPiece::SapphireWyvern => PainterlySprite::SapphireWyvern,
        DioramaPiece::ArmoredMammoth => PainterlySprite::TundraMammoth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uvs_are_bounded_disjoint_and_preserve_legacy_quadrant() {
        for i in 0..PainterlySprite::COUNT {
            let a = PainterlySprite::ALL[i];
            let [u0, v0, u1, v1] = a.uv();
            assert!((0.0..1.0).contains(&u0) && u1 > u0 && u1 <= 1.0, "invalid U for {}", a.id());
            assert!((0.0..1.0).contains(&v0) && v1 > v0 && v1 <= 1.0, "invalid V for {}", a.id());
            assert!(!(u0 < 0.25 && v0 < 0.25), "{} overlaps reserved legacy 512x512 quadrant", a.id());
            assert!(a.aspect() > 0.3 && a.aspect() < 3.0);
            for j in (i + 1)..PainterlySprite::COUNT {
                let b = PainterlySprite::ALL[j];
                let [bu0, bv0, bu1, bv1] = b.uv();
                let overlaps = u0 < bu1 && u1 > bu0 && v0 < bv1 && v1 > bv0;
                assert!(!overlaps, "{} overlaps {}", a.id(), b.id());
            }
        }
    }
}
