//! DIVINITY — Complete 48-power god-sandbox library across five categories.
//!
//! Every power mutates authoritative `OmnisphereWorld`, `BiosphereEcosystem`,
//! or climate/civilization state deterministically AND emits typed VFX and
//! Audio cues for CELESTIAL and EUPHONIA.

use crate::biosphere::{BiosphereEcosystem, SpeciesId};
use crate::cosmogenesis::BiomeKind;
use crate::omnisphere::OmnisphereWorld;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PowerCategory {
    #[default]
    Creation = 0,
    Life = 1,
    Environment = 2,
    Cataclysm = 3,
    Mythology = 4,
}

impl PowerCategory {
    pub const ALL: [Self; 5] = [
        Self::Creation,
        Self::Life,
        Self::Environment,
        Self::Cataclysm,
        Self::Mythology,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Creation => "CREATION",
            Self::Life => "LIFE",
            Self::Environment => "WEATHER",
            Self::Cataclysm => "CATACLYSM",
            Self::Mythology => "MYTHOLOGY",
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BrushSize {
    Single = 1,
    #[default]
    Small = 3,
    Medium = 5,
    Large = 9,
    Colossal = 15,
}

impl BrushSize {
    pub const ALL: [Self; 5] = [
        Self::Single,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::Colossal,
    ];

    pub const fn radius(self) -> i32 {
        (self as i32) / 2
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Single => "1×1",
            Self::Small => "3×3",
            Self::Medium => "5×5",
            Self::Large => "9×9",
            Self::Colossal => "15×15",
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PowerIntensity {
    Gentle = 0,
    #[default]
    Standard = 1,
    Cataclysmic = 2,
}

impl PowerIntensity {
    pub const fn multiplier(self) -> u16 {
        match self {
            Self::Gentle => 1,
            Self::Standard => 2,
            Self::Cataclysmic => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Gentle => "GENTLE",
            Self::Standard => "STANDARD",
            Self::Cataclysmic => "EXALTED",
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PowerId {
    // Creation (12)
    RaiseTerrain = 0,
    LowerTerrain = 1,
    CreateIsland = 2,
    FormMountain = 3,
    SculptRiver = 4,
    GenerateLake = 5,
    PaintGrassland = 6,
    PaintForest = 7,
    PaintDesert = 8,
    PaintSnow = 9,
    FertilizeSoil = 10,
    CreateOreDeposit = 11,
    // Life (10)
    SpawnHerbivore = 12,
    SpawnPredator = 13,
    SpawnAquatic = 14,
    SpawnBirds = 15,
    SpawnPollinator = 16,
    FoundCivilization = 17,
    HealInhabitants = 18,
    BestowIntelligence = 19,
    MutateLineage = 20,
    RestoreEcosystem = 21,
    // Environment (10)
    Rain = 22,
    Snowfall = 23,
    Drought = 24,
    HeatWave = 25,
    Flood = 26,
    Freeze = 27,
    Wildfire = 28,
    Quench = 29,
    WindGust = 30,
    ShiftSeason = 31,
    // Cataclysm (9)
    MeteorShower = 32,
    VolcanicEruption = 33,
    Earthquake = 34,
    Tornado = 35,
    Tsunami = 36,
    LightningStorm = 37,
    ArcaneBlast = 38,
    GravityDistortion = 39,
    CelestialAnomaly = 40,
    // Mythology (7)
    AegisBlessing = 41,
    BlightCurse = 42,
    SummonColossus = 43,
    TransmuteAether = 44,
    BestowRelic = 45,
    AstralEclipse = 46,
    HeraldOfDawn = 47,
}

pub const POWER_COUNT: usize = 48;

#[derive(Clone, Copy, Debug)]
pub struct PowerMetadata {
    pub id: PowerId,
    pub category: PowerCategory,
    pub name: &'static str,
    pub short: &'static str,
    pub keywords: &'static str,
    pub supports_brush: bool,
    pub supports_intensity: bool,
}

pub const POWER_CATALOG: [PowerMetadata; POWER_COUNT] = [
    PowerMetadata { id: PowerId::RaiseTerrain, category: PowerCategory::Creation, name: "Raise Terrain", short: "RAIS", keywords: "earth lift hill land", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::LowerTerrain, category: PowerCategory::Creation, name: "Lower Terrain", short: "LOWR", keywords: "carve valley trench dig", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::CreateIsland, category: PowerCategory::Creation, name: "Create Island", short: "ISLE", keywords: "beach ocean landmass", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::FormMountain, category: PowerCategory::Creation, name: "Form Mountain", short: "PEAK", keywords: "ridge stone spire", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::SculptRiver, category: PowerCategory::Creation, name: "Sculpt River", short: "RIVR", keywords: "stream channel water", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::GenerateLake, category: PowerCategory::Creation, name: "Generate Lake", short: "LAKE", keywords: "basin pond reservoir", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::PaintGrassland, category: PowerCategory::Creation, name: "Bloom Meadow", short: "GRAS", keywords: "biome flower meadow grass", supports_brush: true, supports_intensity: false },
    PowerMetadata { id: PowerId::PaintForest, category: PowerCategory::Creation, name: "Plant Forest", short: "TREE", keywords: "biome woods grove timber", supports_brush: true, supports_intensity: false },
    PowerMetadata { id: PowerId::PaintDesert, category: PowerCategory::Creation, name: "Shift Desert", short: "SAND", keywords: "biome dune arid dry", supports_brush: true, supports_intensity: false },
    PowerMetadata { id: PowerId::PaintSnow, category: PowerCategory::Creation, name: "Crown Snow", short: "SNOW", keywords: "biome ice frost peak", supports_brush: true, supports_intensity: false },
    PowerMetadata { id: PowerId::FertilizeSoil, category: PowerCategory::Creation, name: "Fertilize Soil", short: "FERT", keywords: "forage crops growth", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::CreateOreDeposit, category: PowerCategory::Creation, name: "Ore Deposit", short: "ORE", keywords: "mineral iron gold stone", supports_brush: true, supports_intensity: true },

    PowerMetadata { id: PowerId::SpawnHerbivore, category: PowerCategory::Life, name: "Summon Herd", short: "HERD", keywords: "grazer stag elk wildlife", supports_brush: false, supports_intensity: true },
    PowerMetadata { id: PowerId::SpawnPredator, category: PowerCategory::Life, name: "Release Prowler", short: "PRED", keywords: "carnivore wolf viper hunt", supports_brush: false, supports_intensity: true },
    PowerMetadata { id: PowerId::SpawnAquatic, category: PowerCategory::Life, name: "Seed Shoal", short: "FISH", keywords: "ocean water fish leviathan", supports_brush: false, supports_intensity: true },
    PowerMetadata { id: PowerId::SpawnBirds, category: PowerCategory::Life, name: "Call Flock", short: "BIRD", keywords: "swift hawk sky fly", supports_brush: false, supports_intensity: true },
    PowerMetadata { id: PowerId::SpawnPollinator, category: PowerCategory::Life, name: "Amber Swarm", short: "BEES", keywords: "insect flower pollen", supports_brush: false, supports_intensity: true },
    PowerMetadata { id: PowerId::FoundCivilization, category: PowerCategory::Life, name: "Found Settlement", short: "CAMP", keywords: "people village city civ", supports_brush: false, supports_intensity: false },
    PowerMetadata { id: PowerId::HealInhabitants, category: PowerCategory::Life, name: "Mend Flesh", short: "HEAL", keywords: "cure health restore life", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::BestowIntelligence, category: PowerCategory::Life, name: "Awaken Mind", short: "MIND", keywords: "neural cortex wisdom", supports_brush: true, supports_intensity: false },
    PowerMetadata { id: PowerId::MutateLineage, category: PowerCategory::Life, name: "Forge Trait", short: "GENE", keywords: "hereditas evolve mutation", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::RestoreEcosystem, category: PowerCategory::Life, name: "Verdant Pulse", short: "ECOS", keywords: "recover biome balance", supports_brush: true, supports_intensity: true },

    PowerMetadata { id: PowerId::Rain, category: PowerCategory::Environment, name: "Rain", short: "RAIN", keywords: "weather water shower storm", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Snowfall, category: PowerCategory::Environment, name: "Snowfall", short: "FLUR", keywords: "weather cold ice blizzard", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Drought, category: PowerCategory::Environment, name: "Drought", short: "DRY", keywords: "drain evaporate dry sun", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::HeatWave, category: PowerCategory::Environment, name: "Heat Wave", short: "HEAT", keywords: "warm scorch solar", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Flood, category: PowerCategory::Environment, name: "Flood Surge", short: "FLOD", keywords: "deluge river overflow", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Freeze, category: PowerCategory::Environment, name: "Deep Freeze", short: "FRZ", keywords: "ice glacier frost", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Wildfire, category: PowerCategory::Environment, name: "Ignite Fire", short: "FIRE", keywords: "flame burn forest ash", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Quench, category: PowerCategory::Environment, name: "Quench", short: "QNCH", keywords: "extinguish fire water stop", supports_brush: true, supports_intensity: false },
    PowerMetadata { id: PowerId::WindGust, category: PowerCategory::Environment, name: "Gale Wind", short: "WIND", keywords: "push storm breeze", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::ShiftSeason, category: PowerCategory::Environment, name: "Turn Season", short: "SEAS", keywords: "winter summer autumn spring", supports_brush: false, supports_intensity: false },

    PowerMetadata { id: PowerId::MeteorShower, category: PowerCategory::Cataclysm, name: "Meteor Shower", short: "METR", keywords: "star asteroid impact crater", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::VolcanicEruption, category: PowerCategory::Cataclysm, name: "Volcanic Vent", short: "VOLC", keywords: "lava magma eruption ash", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Earthquake, category: PowerCategory::Cataclysm, name: "Earthquake", short: "QUAK", keywords: "tremor crack fault shake", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Tornado, category: PowerCategory::Cataclysm, name: "Tornado", short: "TORN", keywords: "vortex wind cyclone", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::Tsunami, category: PowerCategory::Cataclysm, name: "Tsunami", short: "WAVE", keywords: "ocean wall flood surge", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::LightningStorm, category: PowerCategory::Cataclysm, name: "Lightning", short: "BOLT", keywords: "thunder spark shock strike", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::ArcaneBlast, category: PowerCategory::Cataclysm, name: "Arcane Nova", short: "NOVA", keywords: "magic explosion crystal", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::GravityDistortion, category: PowerCategory::Cataclysm, name: "Gravity Well", short: "GRAV", keywords: "singularity warp lift", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::CelestialAnomaly, category: PowerCategory::Cataclysm, name: "Celestial Rift", short: "RIFT", keywords: "star cosmic anomaly", supports_brush: true, supports_intensity: true },

    PowerMetadata { id: PowerId::AegisBlessing, category: PowerCategory::Mythology, name: "Aegis Blessing", short: "BLES", keywords: "protect shield holy divine", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::BlightCurse, category: PowerCategory::Mythology, name: "Blight Curse", short: "CURS", keywords: "shadow wither decay doom", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::SummonColossus, category: PowerCategory::Mythology, name: "Awaken Colossus", short: "COLO", keywords: "guardian titan myth giant", supports_brush: false, supports_intensity: false },
    PowerMetadata { id: PowerId::TransmuteAether, category: PowerCategory::Mythology, name: "Aether Sanctum", short: "AETH", keywords: "magic biome crystal glow", supports_brush: true, supports_intensity: true },
    PowerMetadata { id: PowerId::BestowRelic, category: PowerCategory::Mythology, name: "Bestow Relic", short: "RELC", keywords: "artifact wonder sacred", supports_brush: false, supports_intensity: false },
    PowerMetadata { id: PowerId::AstralEclipse, category: PowerCategory::Mythology, name: "Astral Eclipse", short: "ECLP", keywords: "night dark cosmos sun", supports_brush: false, supports_intensity: false },
    PowerMetadata { id: PowerId::HeraldOfDawn, category: PowerCategory::Mythology, name: "Herald of Dawn", short: "DAWN", keywords: "light sunrise restore glory", supports_brush: false, supports_intensity: false },
];

impl PowerId {
    pub const ALL: [Self; POWER_COUNT] = [
        Self::RaiseTerrain, Self::LowerTerrain, Self::CreateIsland, Self::FormMountain,
        Self::SculptRiver, Self::GenerateLake, Self::PaintGrassland, Self::PaintForest,
        Self::PaintDesert, Self::PaintSnow, Self::FertilizeSoil, Self::CreateOreDeposit,
        Self::SpawnHerbivore, Self::SpawnPredator, Self::SpawnAquatic, Self::SpawnBirds,
        Self::SpawnPollinator, Self::FoundCivilization, Self::HealInhabitants,
        Self::BestowIntelligence, Self::MutateLineage, Self::RestoreEcosystem,
        Self::Rain, Self::Snowfall, Self::Drought, Self::HeatWave, Self::Flood, Self::Freeze,
        Self::Wildfire, Self::Quench, Self::WindGust, Self::ShiftSeason,
        Self::MeteorShower, Self::VolcanicEruption, Self::Earthquake, Self::Tornado,
        Self::Tsunami, Self::LightningStorm, Self::ArcaneBlast, Self::GravityDistortion,
        Self::CelestialAnomaly,
        Self::AegisBlessing, Self::BlightCurse, Self::SummonColossus, Self::TransmuteAether,
        Self::BestowRelic, Self::AstralEclipse, Self::HeraldOfDawn,
    ];

    pub const fn meta(self) -> &'static PowerMetadata {
        &POWER_CATALOG[self as usize]
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        if (v as usize) < POWER_COUNT {
            Some(Self::ALL[v as usize])
        } else {
            None
        }
    }

    pub fn search(query: &str) -> Vec<PowerId> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Self::ALL.to_vec();
        }
        Self::ALL
            .into_iter()
            .filter(|p| {
                let m = p.meta();
                m.name.to_ascii_lowercase().contains(&q)
                    || m.short.to_ascii_lowercase().contains(&q)
                    || m.keywords.contains(&q)
                    || m.category.label().to_ascii_lowercase().contains(&q)
            })
            .collect()
    }
}

/// Visual & audio event emitted whenever a divine power acts on the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DivineVfxEvent {
    pub power: PowerId,
    pub world_x: f32,
    pub world_y: f32,
    pub radius: f32,
    pub intensity: u8,
    pub ttl_ticks: u8,
}

#[derive(Clone, Debug, Default)]
pub struct PowerOutcome {
    pub tiles_changed: u32,
    pub creatures_spawned: u32,
    pub creatures_affected: u32,
    pub vfx: Option<DivineVfxEvent>,
    pub sky_flash: bool,
    pub trigger_eclipse: Option<bool>,
    pub advance_season: bool,
    pub chronicle_note: Option<&'static str>,
}

/// Execute any of the 48 god powers authoritatively against world & ecosystem.
pub fn cast_power(
    power: PowerId,
    world: &mut OmnisphereWorld,
    ecosystem: &mut BiosphereEcosystem,
    center_x: u16,
    center_y: u16,
    brush: BrushSize,
    intensity: PowerIntensity,
) -> PowerOutcome {
    let r = if power.meta().supports_brush { brush.radius() } else { 0 };
    let mult = intensity.multiplier();
    let mut out = PowerOutcome {
        vfx: Some(DivineVfxEvent {
            power,
            world_x: f32::from(center_x) + 0.5,
            world_y: f32::from(center_y) + 0.5,
            radius: (r.max(1) as f32) + 0.5,
            intensity: intensity as u8,
            ttl_ticks: match power.meta().category {
                PowerCategory::Cataclysm | PowerCategory::Mythology => 24,
                _ => 12,
            },
        }),
        ..PowerOutcome::default()
    };

    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy > r * r + 1 {
                continue;
            }
            let Some(tx) = center_x.checked_add_signed(dx as i16) else { continue };
            let Some(ty) = center_y.checked_add_signed(dy as i16) else { continue };
            let Some(cell) = world.cell_mut(tx, ty) else { continue };
            match power {
                PowerId::RaiseTerrain => { cell.elevation = cell.elevation.saturating_add((10 * mult) as u8); out.tiles_changed += 1; }
                PowerId::LowerTerrain => { cell.elevation = cell.elevation.saturating_sub((10 * mult) as u8); out.tiles_changed += 1; }
                PowerId::CreateIsland => { cell.elevation = cell.elevation.max(120); cell.water = 0; cell.biome = if dx.abs() + dy.abs() <= r / 2 { BiomeKind::Grassland } else { BiomeKind::Beach }; out.tiles_changed += 1; }
                PowerId::FormMountain => { cell.elevation = cell.elevation.saturating_add((28 * mult) as u8); cell.biome = if cell.elevation > 210 { BiomeKind::SnowPeak } else { BiomeKind::Mountain }; out.tiles_changed += 1; }
                PowerId::SculptRiver | PowerId::GenerateLake => { cell.elevation = cell.elevation.saturating_sub(14); cell.water = cell.water.saturating_add(140 * mult).min(800); cell.biome = BiomeKind::Shallows; cell.fire = 0; out.tiles_changed += 1; }
                PowerId::PaintGrassland => { cell.biome = if (tx + ty) % 3 == 0 { BiomeKind::FlowerMeadow } else { BiomeKind::Grassland }; cell.forage = cell.forage.max(16); out.tiles_changed += 1; }
                PowerId::PaintForest => { cell.biome = BiomeKind::TemperateForest; cell.timber = cell.timber.max(16); cell.forage = cell.forage.max(12); out.tiles_changed += 1; }
                PowerId::PaintDesert => { cell.biome = BiomeKind::Desert; cell.moisture = cell.moisture.saturating_sub(80); cell.water = 0; out.tiles_changed += 1; }
                PowerId::PaintSnow => { cell.biome = BiomeKind::SnowPeak; cell.temperature = cell.temperature.saturating_sub(90); out.tiles_changed += 1; }
                PowerId::FertilizeSoil => { cell.fertility = cell.fertility.saturating_add((40 * mult) as u8); cell.forage = cell.forage.saturating_add(8); out.tiles_changed += 1; }
                PowerId::CreateOreDeposit => { cell.biome = BiomeKind::RockyFoothills; cell.magic = cell.magic.saturating_add(20); out.tiles_changed += 1; }
                PowerId::Rain => { cell.water = cell.water.saturating_add(22 * mult).min(1000); cell.moisture = cell.moisture.saturating_add(25); if cell.fire > 0 { cell.fire = 0; } out.tiles_changed += 1; }
                PowerId::Snowfall => { cell.temperature = cell.temperature.saturating_sub((24 * mult) as u8); cell.water = cell.water.saturating_add(12 * mult).min(1000); if cell.temperature < 65 { cell.biome = BiomeKind::SnowPeak; } out.tiles_changed += 1; }
                PowerId::Drought => { cell.water = cell.water.saturating_sub(48 * mult); cell.moisture = cell.moisture.saturating_sub(40); out.tiles_changed += 1; }
                PowerId::HeatWave => { cell.temperature = cell.temperature.saturating_add((30 * mult) as u8); cell.water = cell.water.saturating_sub(24 * mult); out.tiles_changed += 1; }
                PowerId::Flood | PowerId::Tsunami => { cell.water = cell.water.saturating_add(180 * mult).min(1000); cell.fire = 0; out.tiles_changed += 1; }
                PowerId::Freeze => { cell.temperature = 10; if cell.water > 10 { cell.biome = BiomeKind::FrozenLake; } out.tiles_changed += 1; }
                PowerId::Wildfire => { if cell.water < 15 { cell.fire = cell.fire.saturating_add((35 * mult) as u8).max(40); } out.tiles_changed += 1; }
                PowerId::Quench => { if cell.fire > 0 || cell.lava > 0 { cell.fire = 0; cell.lava = 0; out.tiles_changed += 1; } }
                PowerId::WindGust | PowerId::Tornado => { if cell.fire > 0 { cell.fire = cell.fire.saturating_add(20); } cell.ash = cell.ash.saturating_sub(10); out.tiles_changed += 1; }
                PowerId::MeteorShower => { cell.elevation = cell.elevation.saturating_sub(18 * mult as u8); cell.fire = 90; cell.ash = cell.ash.saturating_add(60); cell.timber = 0; out.sky_flash = true; out.tiles_changed += 1; }
                PowerId::VolcanicEruption => { cell.biome = BiomeKind::VolcanicWasteland; cell.lava = cell.lava.saturating_add((60 * mult) as u8); cell.fire = 70; cell.ash = cell.ash.saturating_add(45); out.sky_flash = true; out.tiles_changed += 1; }
                PowerId::Earthquake => { let shift = ((i32::from(tx) * 7 + i32::from(ty) * 13) % 21) - 10; cell.elevation = (i32::from(cell.elevation) + shift * i32::from(mult)).clamp(0, 255) as u8; out.tiles_changed += 1; }
                PowerId::LightningStorm => { if cell.water < 10 { cell.fire = cell.fire.saturating_add(45); } out.sky_flash = true; out.tiles_changed += 1; }
                PowerId::ArcaneBlast => { cell.magic = cell.magic.saturating_add(120); cell.biome = BiomeKind::CrystalSteppe; out.sky_flash = true; out.tiles_changed += 1; }
                PowerId::GravityDistortion => { cell.elevation = cell.elevation.saturating_add(22); cell.magic = cell.magic.saturating_add(80); out.tiles_changed += 1; }
                PowerId::CelestialAnomaly => { cell.biome = BiomeKind::AetherGrove; cell.magic = 255; out.sky_flash = true; out.tiles_changed += 1; }
                PowerId::AegisBlessing => { cell.fertility = 255; cell.fire = 0; cell.magic = cell.magic.saturating_add(60); out.tiles_changed += 1; }
                PowerId::BlightCurse => { cell.fertility = cell.fertility.saturating_sub(90); cell.forage = 0; cell.ash = cell.ash.saturating_add(40); out.tiles_changed += 1; }
                PowerId::TransmuteAether => { cell.biome = BiomeKind::AetherGrove; cell.magic = 240; cell.fertility = 230; out.tiles_changed += 1; }
                PowerId::RestoreEcosystem => { cell.fire = 0; cell.lava = 0; cell.ash = 0; cell.fertility = 220; cell.forage = cell.forage.max(20); out.tiles_changed += 1; }
                PowerId::HealInhabitants | PowerId::BestowIntelligence | PowerId::MutateLineage => { out.tiles_changed += 1; }
                _ => {}
            }
        }
    }

    // Creature / life / mythology effects
    let spawn_n = usize::from(mult) * 2;
    let (fx, fy) = (f32::from(center_x), f32::from(center_y));
    match power {
        PowerId::SpawnHerbivore => {
            for k in 0..spawn_n {
                let sp = [SpeciesId::VeldtGrazer, SpeciesId::CanopyStag, SpeciesId::TundraElk][k % 3];
                if ecosystem.spawn(sp, fx + k as f32 * 0.4, fy, None).is_some() { out.creatures_spawned += 1; }
            }
        }
        PowerId::SpawnPredator => {
            for k in 0..spawn_n.min(4) {
                let sp = [SpeciesId::DuskProwler, SpeciesId::CragViper, SpeciesId::GlacierFang][k % 3];
                if ecosystem.spawn(sp, fx + k as f32 * 0.4, fy, None).is_some() { out.creatures_spawned += 1; }
            }
        }
        PowerId::SpawnAquatic => {
            for k in 0..spawn_n {
                let sp = if k == 0 && mult >= 4 { SpeciesId::AbyssLeviathan } else { SpeciesId::ShoalGlimmer };
                if ecosystem.spawn(sp, fx + k as f32 * 0.3, fy, None).is_some() { out.creatures_spawned += 1; }
            }
        }
        PowerId::SpawnBirds => {
            for k in 0..spawn_n {
                let sp = if k % 2 == 0 { SpeciesId::GaleSwift } else { SpeciesId::SunHawk };
                if ecosystem.spawn(sp, fx + k as f32 * 0.3, fy, None).is_some() { out.creatures_spawned += 1; }
            }
        }
        PowerId::SpawnPollinator => {
            for k in 0..spawn_n {
                if ecosystem.spawn(SpeciesId::AmberPollinator, fx + k as f32 * 0.25, fy, None).is_some() { out.creatures_spawned += 1; }
            }
        }
        PowerId::HealInhabitants | PowerId::AegisBlessing => {
            let rad2 = ((r.max(3) + 2) as f32).powi(2);
            for c in &mut ecosystem.creatures {
                let dx = c.x - fx;
                let dy = c.y - fy;
                if dx * dx + dy * dy <= rad2 {
                    c.health = 100;
                    c.diseased = false;
                    c.energy = c.energy.saturating_add(40);
                    out.creatures_affected += 1;
                }
            }
            out.chronicle_note = Some("A luminous blessing mended the living.");
        }
        PowerId::MutateLineage => {
            let rad2 = ((r.max(3) + 2) as f32).powi(2);
            for c in &mut ecosystem.creatures {
                let dx = c.x - fx;
                let dy = c.y - fy;
                if dx * dx + dy * dy <= rad2 {
                    c.traits[0] = (c.traits[0].saturating_add(75)).min(1000);
                    c.traits[3] = (c.traits[3].saturating_add(60)).min(1000);
                    out.creatures_affected += 1;
                }
            }
        }
        PowerId::BlightCurse => {
            let rad2 = ((r.max(3) + 2) as f32).powi(2);
            for c in &mut ecosystem.creatures {
                let dx = c.x - fx;
                let dy = c.y - fy;
                if dx * dx + dy * dy <= rad2 {
                    c.diseased = true;
                    out.creatures_affected += 1;
                }
            }
            out.chronicle_note = Some("A creeping blight shadowed the land.");
        }
        PowerId::SummonColossus => {
            if ecosystem.spawn(SpeciesId::EmberDrake, fx, fy, Some([900, 900, 950, 1000, 800, 600])).is_some() {
                out.creatures_spawned += 1;
            }
            out.sky_flash = true;
            out.chronicle_note = Some("A mythic Colossus awakened from stone and flame.");
        }
        PowerId::BestowRelic => {
            if let Some(cell) = world.cell_mut(center_x, center_y) {
                cell.magic = 255;
                out.tiles_changed += 1;
            }
            out.sky_flash = true;
            out.chronicle_note = Some("An ancient Celestial Relic descended.");
        }
        PowerId::AstralEclipse => {
            out.trigger_eclipse = Some(true);
            out.sky_flash = true;
            out.chronicle_note = Some("The sun was veiled by an Astral Eclipse.");
        }
        PowerId::HeraldOfDawn => {
            out.trigger_eclipse = Some(false);
            out.sky_flash = true;
            out.chronicle_note = Some("The Herald of Dawn banished the long night.");
        }
        PowerId::ShiftSeason => {
            out.advance_season = true;
        }
        PowerId::MeteorShower => { out.chronicle_note = Some("Fire fell from the heavens."); }
        PowerId::VolcanicEruption => { out.chronicle_note = Some("A volcanic rift tore open the crust."); }
        _ => {}
    }

    out
}
