//! COSMOGENESIS — Seeded, deterministic, allocation-free procedural world generation.
//!
//! Produces recognizable geography across six world scales (`256×256` up to
//! `8192×8192`): tectonic mountain ridges, continents, archipelagos, inland seas,
//! fjordlands, volcanic rifts, watersheds, latitude climate bands, rain shadows,
//! 16 rich biomes (backward-compatible with legacy 9 `Biome` slots), and
//! cartographic RGBA previews for the World Creation screen.

use crate::biome_field::Biome;

/// World scale presets spanning experimental sandboxes to Titanic persistent realms.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WorldSizePreset {
    Tiny = 0,
    #[default]
    Small = 1,
    Medium = 2,
    Large = 3,
    Huge = 4,
    Titanic = 5,
}

impl WorldSizePreset {
    pub const ALL: [Self; 6] = [
        Self::Tiny,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::Huge,
        Self::Titanic,
    ];

    pub const fn side(self) -> u16 {
        match self {
            Self::Tiny => 256,
            Self::Small => 512,
            Self::Medium => 1024,
            Self::Large => 2048,
            Self::Huge => 4096,
            Self::Titanic => 8192,
        }
    }

    pub const fn regions_per_side(self) -> u16 {
        self.side() / 32
    }

    pub const fn total_regions(self) -> u32 {
        let r = self.regions_per_side() as u32;
        r * r
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Tiny => "TINY 256",
            Self::Small => "SMALL 512",
            Self::Medium => "MEDIUM 1024",
            Self::Large => "LARGE 2048",
            Self::Huge => "HUGE 4096",
            Self::Titanic => "TITANIC 8192",
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Tiny),
            1 => Some(Self::Small),
            2 => Some(Self::Medium),
            3 => Some(Self::Large),
            4 => Some(Self::Huge),
            5 => Some(Self::Titanic),
            _ => None,
        }
    }
}

/// Macro geographic layout archetypes.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WorldArchetype {
    #[default]
    Continents = 0,
    Archipelago = 1,
    Supercontinent = 2,
    IslandChain = 3,
    InlandSea = 4,
    VolcanicRift = 5,
    Fjordlands = 6,
    PangeaRing = 7,
}

impl WorldArchetype {
    pub const ALL: [Self; 8] = [
        Self::Continents,
        Self::Archipelago,
        Self::Supercontinent,
        Self::IslandChain,
        Self::InlandSea,
        Self::VolcanicRift,
        Self::Fjordlands,
        Self::PangeaRing,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Continents => "CONTINENTS",
            Self::Archipelago => "ARCHIPELAGO",
            Self::Supercontinent => "SUPERCONTINENT",
            Self::IslandChain => "ISLAND CHAIN",
            Self::InlandSea => "INLAND SEA",
            Self::VolcanicRift => "VOLCANIC RIFT",
            Self::Fjordlands => "FJORDLANDS",
            Self::PangeaRing => "PANGEA RING",
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Continents),
            1 => Some(Self::Archipelago),
            2 => Some(Self::Supercontinent),
            3 => Some(Self::IslandChain),
            4 => Some(Self::InlandSea),
            5 => Some(Self::VolcanicRift),
            6 => Some(Self::Fjordlands),
            7 => Some(Self::PangeaRing),
            _ => None,
        }
    }
}

/// 16 rich DEMIURGE biomes including natural transitions and fantastical regions.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BiomeKind {
    DeepOcean = 0,
    Shallows = 1,
    Beach = 2,
    #[default]
    Grassland = 3,
    FlowerMeadow = 4,
    TemperateForest = 5,
    DenseJungle = 6,
    Marshland = 7,
    Desert = 8,
    RockyFoothills = 9,
    Mountain = 10,
    SnowPeak = 11,
    FrozenLake = 12,
    VolcanicWasteland = 13,
    AetherGrove = 14,
    CrystalSteppe = 15,
}

impl BiomeKind {
    pub const ALL: [Self; 16] = [
        Self::DeepOcean,
        Self::Shallows,
        Self::Beach,
        Self::Grassland,
        Self::FlowerMeadow,
        Self::TemperateForest,
        Self::DenseJungle,
        Self::Marshland,
        Self::Desert,
        Self::RockyFoothills,
        Self::Mountain,
        Self::SnowPeak,
        Self::FrozenLake,
        Self::VolcanicWasteland,
        Self::AetherGrove,
        Self::CrystalSteppe,
    ];

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::DeepOcean),
            1 => Some(Self::Shallows),
            2 => Some(Self::Beach),
            3 => Some(Self::Grassland),
            4 => Some(Self::FlowerMeadow),
            5 => Some(Self::TemperateForest),
            6 => Some(Self::DenseJungle),
            7 => Some(Self::Marshland),
            8 => Some(Self::Desert),
            9 => Some(Self::RockyFoothills),
            10 => Some(Self::Mountain),
            11 => Some(Self::SnowPeak),
            12 => Some(Self::FrozenLake),
            13 => Some(Self::VolcanicWasteland),
            14 => Some(Self::AetherGrove),
            15 => Some(Self::CrystalSteppe),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DeepOcean => "Deep Ocean",
            Self::Shallows => "Shallows",
            Self::Beach => "Beach",
            Self::Grassland => "Grassland",
            Self::FlowerMeadow => "Flower Meadow",
            Self::TemperateForest => "Forest",
            Self::DenseJungle => "Dense Jungle",
            Self::Marshland => "Marshland",
            Self::Desert => "Desert",
            Self::RockyFoothills => "Foothills",
            Self::Mountain => "Mountains",
            Self::SnowPeak => "Snow Peaks",
            Self::FrozenLake => "Frozen Lake",
            Self::VolcanicWasteland => "Volcanic Waste",
            Self::AetherGrove => "Aether Grove",
            Self::CrystalSteppe => "Crystal Steppe",
        }
    }

    pub const fn is_water(self) -> bool {
        matches!(self, Self::DeepOcean | Self::Shallows)
    }

    pub const fn is_walkable(self) -> bool {
        !matches!(self, Self::DeepOcean | Self::Mountain | Self::SnowPeak)
    }

    pub const fn is_magical(self) -> bool {
        matches!(self, Self::AetherGrove | Self::CrystalSteppe)
    }

    /// Map rich biome into legacy 9-biome slot for DME1..DME4 compatibility.
    pub const fn to_legacy_biome(self) -> Biome {
        match self {
            Self::DeepOcean => Biome::DeepOcean,
            Self::Shallows | Self::FrozenLake => Biome::Shallows,
            Self::Beach | Self::Desert => Biome::Sand,
            Self::Grassland | Self::FlowerMeadow | Self::CrystalSteppe => Biome::Grass,
            Self::TemperateForest | Self::DenseJungle | Self::Marshland | Self::AetherGrove => {
                Biome::Forest
            }
            Self::RockyFoothills => Biome::Hills,
            Self::Mountain => Biome::Mountain,
            Self::SnowPeak => Biome::Snow,
            Self::VolcanicWasteland => Biome::Lava,
        }
    }

    pub const fn from_legacy_biome(b: Biome) -> Self {
        match b {
            Biome::DeepOcean => Self::DeepOcean,
            Biome::Shallows => Self::Shallows,
            Biome::Sand => Self::Beach,
            Biome::Grass => Self::Grassland,
            Biome::Forest => Self::TemperateForest,
            Biome::Hills => Self::RockyFoothills,
            Biome::Mountain => Self::Mountain,
            Biome::Snow => Self::SnowPeak,
            Biome::Lava => Self::VolcanicWasteland,
        }
    }

    /// Distinctive original cartographic RGB palette color.
    pub const fn map_rgb(self) -> [u8; 3] {
        match self {
            Self::DeepOcean => [17, 45, 78],
            Self::Shallows => [42, 134, 152],
            Self::Beach => [219, 198, 146],
            Self::Grassland => [96, 156, 78],
            Self::FlowerMeadow => [130, 178, 88],
            Self::TemperateForest => [46, 108, 56],
            Self::DenseJungle => [30, 86, 48],
            Self::Marshland => [74, 110, 82],
            Self::Desert => [214, 172, 108],
            Self::RockyFoothills => [124, 114, 102],
            Self::Mountain => [94, 90, 96],
            Self::SnowPeak => [232, 239, 246],
            Self::FrozenLake => [164, 212, 230],
            Self::VolcanicWasteland => [86, 52, 46],
            Self::AetherGrove => [68, 152, 146],
            Self::CrystalSteppe => [138, 130, 196],
        }
    }

    /// Base terrain atlas slot (`0..=239`) corresponding to this biome.
    pub const fn base_atlas_id(self) -> i16 {
        match self {
            Self::DeepOcean => 32,
            Self::Shallows => 33,
            Self::Beach => 34,
            Self::Grassland => 35,
            Self::TemperateForest => 36,
            Self::RockyFoothills => 37,
            Self::Mountain => 38,
            Self::SnowPeak => 39,
            Self::VolcanicWasteland => 40,
            Self::FlowerMeadow => 128,
            Self::DenseJungle => 129,
            Self::Marshland => 130,
            Self::Desert => 131,
            Self::FrozenLake => 132,
            Self::AetherGrove => 144,   // emissive slot family
            Self::CrystalSteppe => 145, // emissive slot family
        }
    }
}

/// Complete mineral / ecological vein class generated by COSMOGENESIS.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResourceVein {
    #[default]
    None = 0,
    TimberGrove = 1,
    StoneQuarry = 2,
    IronOre = 3,
    CopperOre = 4,
    GoldVein = 5,
    AetherCrystal = 6,
    FertileLoam = 7,
    AmberSpring = 8,
}

/// Complete player-configurable world generation parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldGenSettings {
    pub name: String,
    pub seed: u64,
    pub size: WorldSizePreset,
    pub archetype: WorldArchetype,
    /// `0..=100` (50 = balanced continents/oceans; higher = more land).
    pub land_water_ratio: u8,
    /// `0..=100` tectonic ridge height.
    pub mountain_intensity: u8,
    /// `-50..=50` global climate temperature shift.
    pub temperature_offset: i8,
    /// `-50..=50` global rainfall / humidity shift.
    pub rainfall_offset: i8,
    /// `0..=100` biome variation & magical biome prevalence.
    pub biome_diversity: u8,
    /// `0..=100` initial ecosystem wildlife density.
    pub starting_wildlife: u8,
    /// `0..=100` initial founding civilization count scaling.
    pub starting_civ_density: u8,
    /// `0..=100` mineral & fertile vein frequency.
    pub resource_abundance: u8,
    /// `0..=100` natural disaster propensity.
    pub disaster_frequency: u8,
}

impl Default for WorldGenSettings {
    fn default() -> Self {
        Self {
            name: String::from("New Realm"),
            seed: 4507,
            size: WorldSizePreset::Small,
            archetype: WorldArchetype::Continents,
            land_water_ratio: 52,
            mountain_intensity: 55,
            temperature_offset: 0,
            rainfall_offset: 5,
            biome_diversity: 68,
            starting_wildlife: 60,
            starting_civ_density: 45,
            resource_abundance: 58,
            disaster_frequency: 35,
        }
    }
}

impl WorldGenSettings {
    pub fn sanitized(mut self) -> Self {
        self.land_water_ratio = self.land_water_ratio.clamp(10, 92);
        self.mountain_intensity = self.mountain_intensity.min(100);
        self.temperature_offset = self.temperature_offset.clamp(-50, 50);
        self.rainfall_offset = self.rainfall_offset.clamp(-50, 50);
        self.biome_diversity = self.biome_diversity.min(100);
        self.starting_wildlife = self.starting_wildlife.min(100);
        self.starting_civ_density = self.starting_civ_density.min(100);
        self.resource_abundance = self.resource_abundance.min(100);
        self.disaster_frequency = self.disaster_frequency.min(100);
        if self.name.trim().is_empty() {
            self.name = String::from("Untitled Realm");
        } else if self.name.len() > 48 {
            self.name.truncate(48);
        }
        self
    }

    pub fn preset_legacy_512(seed: u64) -> Self {
        Self {
            name: format!("Realm {seed}"),
            seed,
            size: WorldSizePreset::Small,
            archetype: WorldArchetype::Continents,
            ..Self::default()
        }
    }

    /// Deterministic hash uniquely identifying generator settings.
    pub fn settings_hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix(&mut h, &self.seed.to_le_bytes());
        mix(&mut h, &[self.size as u8, self.archetype as u8, self.land_water_ratio]);
        mix(&mut h, &[self.mountain_intensity, self.temperature_offset as u8, self.rainfall_offset as u8]);
        mix(&mut h, &[self.biome_diversity, self.starting_wildlife, self.starting_civ_density]);
        mix(&mut h, &[self.resource_abundance, self.disaster_frequency]);
        h
    }
}

/// Complete deterministic sample produced for any tile `(x, y)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CosmogenesisSample {
    pub elevation: u8,
    pub moisture: u8,
    pub temperature: u8,
    pub river_flow: u8,
    pub erosion: u8,
    pub resource: ResourceVein,
    pub prop_seed: u8,
    pub biome: BiomeKind,
}

#[inline]
fn hash2d(seed: u64, x: i32, y: i32) -> u64 {
    let mut z = seed
        ^ (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn value_noise(seed: u64, x: f32, y: f32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = fade(x - x0 as f32);
    let fy = fade(y - y0 as f32);
    let n = |ix: i32, iy: i32| ((hash2d(seed, ix, iy) >> 40) as f32) / ((1u32 << 24) as f32);
    let v00 = n(x0, y0);
    let v10 = n(x0 + 1, y0);
    let v01 = n(x0, y0 + 1);
    let v11 = n(x0 + 1, y0 + 1);
    let top = v00 + (v10 - v00) * fx;
    let bot = v01 + (v11 - v01) * fx;
    top + (bot - top) * fy
}

fn fbm(seed: u64, x: f32, y: f32, octaves: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    let mut freq = 1.0f32;
    for i in 0..octaves {
        sum += value_noise(
            seed.wrapping_add(u64::from(i).wrapping_mul(0x517c_c1b7_2722_0a95)),
            x * freq,
            y * freq,
        ) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.02;
    }
    sum / norm.max(1e-6)
}

fn ridged_fbm(seed: u64, x: f32, y: f32, octaves: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.55f32;
    let mut norm = 0.0f32;
    let mut freq = 1.0f32;
    for i in 0..octaves {
        let v = value_noise(
            seed.wrapping_add(u64::from(i).wrapping_mul(0x6c62_272e_07bb_0142)),
            x * freq,
            y * freq,
        );
        let ridge = 1.0 - (v * 2.0 - 1.0).abs();
        sum += ridge * ridge * amp;
        norm += amp;
        amp *= 0.48;
        freq *= 2.05;
    }
    sum / norm.max(1e-6)
}

/// Evaluate recognizable geography, climate, drainage, erosion, and resource veins.
pub fn sample_tile(settings: &WorldGenSettings, x: u16, y: u16) -> CosmogenesisSample {
    let side = settings.size.side().max(1) as f32;
    let nx = (f32::from(x) + 0.5) / side; // 0..1
    let ny = (f32::from(y) + 0.5) / side; // 0..1
    let dx = nx - 0.5;
    let dy = ny - 0.5;
    let radial = (dx * dx + dy * dy).sqrt() * 2.0; // 0 center .. ~1.41 corner

    // Domain warp for organic coastlines and sweeping tectonic arcs
    let warp_x = (fbm(settings.seed ^ 0x1111_2222, nx * 4.5, ny * 4.5, 3) - 0.5) * 0.22;
    let warp_y = (fbm(settings.seed ^ 0x3333_4444, nx * 4.5, ny * 4.5, 3) - 0.5) * 0.22;
    let wx = nx + warp_x;
    let wy = ny + warp_y;

    let base_continent = fbm(settings.seed, wx * 4.0, wy * 4.0, 5);
    let detail = fbm(settings.seed ^ 0x9999_aaaa, wx * 12.0, wy * 12.0, 3);
    let ridges = ridged_fbm(settings.seed ^ 0x5555_6666, wx * 5.8, wy * 5.8, 4);

    // Archetype macro envelope
    let arch_bias = match settings.archetype {
        WorldArchetype::Continents => 0.22 - (radial * 0.42).powf(2.0),
        WorldArchetype::Archipelago => {
            let clusters = fbm(settings.seed ^ 0x7777_8888, wx * 8.5, wy * 8.5, 3);
            (clusters - 0.48) * 0.72 - radial * 0.16
        }
        WorldArchetype::Supercontinent => 0.38 - (radial * 0.52).powf(2.6),
        WorldArchetype::IslandChain => {
            let arc = (nx * 2.4 + (ny - 0.5).sin() * 1.1).sin().abs();
            0.18 - arc * 0.38 - radial * 0.12
        }
        WorldArchetype::InlandSea => {
            let basin = (-((radial - 0.16) * 3.8).powf(2.0)).exp() * 0.46;
            let rim = 0.30 - ((radial - 0.56).abs() * 1.35).powf(1.6) * 0.38;
            rim - basin
        }
        WorldArchetype::VolcanicRift => {
            let rift = (nx - 0.5 + warp_x * 0.6).abs();
            let ridge_wall = (-((rift - 0.14) * 7.5).powf(2.0)).exp() * 0.36;
            let trench = (-(rift * 16.0).powf(2.0)).exp() * 0.25;
            0.18 + ridge_wall - trench - radial * 0.22
        }
        WorldArchetype::Fjordlands => {
            let cut = ((wx * 18.0).sin() * (wy * 9.0).cos()).abs();
            0.22 - cut * 0.26 - radial * 0.25
        }
        WorldArchetype::PangeaRing => {
            let ring = (radial - 0.58).abs();
            0.28 - (ring * 2.4).powf(1.8) * 0.52
        }
    };

    let land_shift = (f32::from(settings.land_water_ratio) - 50.0) * 0.0062;
    let mtn_scale = 0.14 + f32::from(settings.mountain_intensity) * 0.0044;
    let mut elev_f = base_continent * 0.64 + detail * 0.14 + arch_bias + land_shift;

    // Raise tectonic ridges on land masses
    if elev_f > 0.34 {
        let land_t = ((elev_f - 0.34) / 0.42).clamp(0.0, 1.0);
        elev_f += (ridges - 0.35) * mtn_scale * land_t;
    }

    // River / watershed carving along ridged zero-crossings sloping toward sea
    let river_noise = (fbm(settings.seed ^ 0xcafe_babe, wx * 6.2, wy * 6.2, 4) - 0.5).abs();
    let river_channel = (1.0 - (river_noise * 42.0).clamp(0.0, 1.0)).powf(2.0);
    let mut river_flow = 0u8;
    if elev_f > 0.34 && elev_f < 0.72 && river_channel > 0.18 {
        let rain_boost = (1.0 + f32::from(settings.rainfall_offset) * 0.01).clamp(0.3, 1.6);
        let flow_f = river_channel * rain_boost * 255.0;
        if flow_f > 55.0 {
            river_flow = flow_f.clamp(0.0, 255.0) as u8;
            elev_f -= river_channel * 0.055;
        }
    }

    // Volcanic rift heat zones
    let volcanic_field = fbm(settings.seed ^ 0xdead_beef, wx * 7.5, wy * 7.5, 3);
    let near_rift = matches!(settings.archetype, WorldArchetype::VolcanicRift)
        && (nx - 0.5 + warp_x * 0.6).abs() < 0.16;

    let elevation = (elev_f.clamp(0.0, 1.0) * 255.0) as u8;

    // Latitude thermal gradient (poles cold, equator warm) + altitude lapse rate
    let equator_dist = (ny - 0.5).abs() * 2.0; // 0 equator .. 1 poles
    let alt_lapse = ((elev_f - 0.36).max(0.0) * 0.92).clamp(0.0, 0.75);
    let temp_f = (1.0 - equator_dist.powf(1.25)) * 0.92
        + (fbm(settings.seed ^ 0x2468_ace0, wx * 5.0, wy * 5.0, 2) - 0.5) * 0.18
        - alt_lapse
        + f32::from(settings.temperature_offset) * 0.008;
    let temperature = (temp_f.clamp(0.0, 1.0) * 255.0) as u8;

    // Moisture with orographic rain-shadow approximation
    let base_moist = fbm(settings.seed ^ 0x1357_9bdf, wx * 5.2, wy * 5.2, 4);
    let ocean_fetch = (0.45 - elev_f).max(0.0) * 0.55;
    let rain_shadow = if ridges > 0.68 && wx > 0.45 { 0.18 } else { 0.0 };
    let moist_f = base_moist * 0.85
        + ocean_fetch
        + (f32::from(river_flow) / 255.0) * 0.28
        - rain_shadow
        + f32::from(settings.rainfall_offset) * 0.008;
    let moisture = (moist_f.clamp(0.0, 1.0) * 255.0) as u8;

    let erosion = ((ridges * 0.5 + river_channel * 0.5).clamp(0.0, 1.0) * 255.0) as u8;
    let magic_field = fbm(settings.seed ^ 0x9e37_79b9, wx * 8.2, wy * 8.2, 3);
    let magic_threshold = 0.86 - f32::from(settings.biome_diversity) * 0.0018;

    // Classify into 16 coherent biomes
    let biome = if elevation < 68 {
        BiomeKind::DeepOcean
    } else if elevation < 92 {
        if temperature < 62 {
            BiomeKind::FrozenLake
        } else {
            BiomeKind::Shallows
        }
    } else if elevation < 103 {
        if temperature < 58 {
            BiomeKind::FrozenLake
        } else if moisture > 175 && temperature > 96 {
            BiomeKind::Marshland
        } else {
            BiomeKind::Beach
        }
    } else if elevation > 214 {
        if near_rift || (volcanic_field > 0.78 && settings.biome_diversity > 45) {
            BiomeKind::VolcanicWasteland
        } else {
            BiomeKind::SnowPeak
        }
    } else if elevation > 178 {
        if near_rift || (volcanic_field > 0.81 && elevation > 192) {
            BiomeKind::VolcanicWasteland
        } else if temperature < 78 {
            BiomeKind::SnowPeak
        } else {
            BiomeKind::Mountain
        }
    } else if elevation > 152 {
        if near_rift && volcanic_field > 0.62 {
            BiomeKind::VolcanicWasteland
        } else if temperature < 70 {
            BiomeKind::SnowPeak
        } else if magic_field > magic_threshold + 0.03 {
            BiomeKind::CrystalSteppe
        } else {
            BiomeKind::RockyFoothills
        }
    } else if river_flow >= 145 && elevation < 150 {
        if temperature < 60 {
            BiomeKind::FrozenLake
        } else {
            BiomeKind::Shallows
        }
    } else if magic_field > magic_threshold && settings.biome_diversity >= 35 {
        if moisture > 135 {
            BiomeKind::AetherGrove
        } else {
            BiomeKind::CrystalSteppe
        }
    } else if (near_rift && volcanic_field > 0.68) || (volcanic_field > 0.86 && settings.disaster_frequency > 30) {
        BiomeKind::VolcanicWasteland
    } else if temperature < 64 {
        if moisture > 135 {
            BiomeKind::FrozenLake
        } else {
            BiomeKind::SnowPeak
        }
    } else if temperature > 168 && moisture < 94 {
        BiomeKind::Desert
    } else if moisture > 186 && elevation < 126 {
        BiomeKind::Marshland
    } else if moisture > 162 && temperature > 142 {
        BiomeKind::DenseJungle
    } else if moisture > 132 {
        BiomeKind::TemperateForest
    } else if moisture > 106 && detail > 0.56 {
        BiomeKind::FlowerMeadow
    } else {
        BiomeKind::Grassland
    };

    // Coherent mineral / ecological resource vein placement
    let prop_hash = hash2d(settings.seed ^ 0xfeed_face, i32::from(x), i32::from(y));
    let prop_seed = (prop_hash & 255) as u8;
    let res_roll = ((prop_hash >> 16) % 100) as u8;
    let abund = settings.resource_abundance / 5; // 0..=20
    let resource = if res_roll < abund.max(2) {
        match biome {
            BiomeKind::TemperateForest | BiomeKind::DenseJungle => ResourceVein::TimberGrove,
            BiomeKind::RockyFoothills | BiomeKind::Mountain => {
                if (prop_hash >> 8) & 7 == 0 {
                    ResourceVein::GoldVein
                } else if (prop_hash >> 8) & 3 == 0 {
                    ResourceVein::IronOre
                } else if (prop_hash >> 8) & 1 == 0 {
                    ResourceVein::CopperOre
                } else {
                    ResourceVein::StoneQuarry
                }
            }
            BiomeKind::AetherGrove | BiomeKind::CrystalSteppe => ResourceVein::AetherCrystal,
            BiomeKind::FlowerMeadow | BiomeKind::Grassland => ResourceVein::FertileLoam,
            BiomeKind::VolcanicWasteland => ResourceVein::IronOre,
            BiomeKind::Desert => ResourceVein::AmberSpring,
            _ => ResourceVein::None,
        }
    } else {
        ResourceVein::None
    };

    CosmogenesisSample {
        elevation,
        moisture,
        temperature,
        river_flow,
        erosion,
        resource,
        prop_seed,
        biome,
    }
}

/// Generate a crisp RGBA8888 cartographic preview image for World Creation / Gallery UI.
pub fn render_world_preview_rgba(settings: &WorldGenSettings, width: usize, height: usize) -> Vec<u8> {
    let w = width.max(1);
    let h = height.max(1);
    let side = settings.size.side().max(1) as f32;
    let mut out = vec![0u8; w * h * 4];
    for py in 0..h {
        let wy = ((py as f32 + 0.5) / h as f32 * side).min(side - 1.0) as u16;
        for px in 0..w {
            let wx = ((px as f32 + 0.5) / w as f32 * side).min(side - 1.0) as u16;
            let sample = sample_tile(settings, wx, wy);
            let mut rgb = sample.biome.map_rgb();
            // Subtle topographic hillshade from elevation
            let shade = ((i16::from(sample.elevation) - 110) / 7).clamp(-22, 26);
            rgb[0] = (i16::from(rgb[0]) + shade).clamp(0, 255) as u8;
            rgb[1] = (i16::from(rgb[1]) + shade).clamp(0, 255) as u8;
            rgb[2] = (i16::from(rgb[2]) + shade).clamp(0, 255) as u8;
            if sample.river_flow >= 110 && !sample.biome.is_water() {
                rgb = [58, 152, 186];
            }
            let idx = (py * w + px) * 4;
            out[idx] = rgb[0];
            out[idx + 1] = rgb[1];
            out[idx + 2] = rgb[2];
            out[idx + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_sizes_and_archetypes_produce_varied_biomes() {
        for &arch in &WorldArchetype::ALL {
            let s = WorldGenSettings {
                seed: 4507,
                size: WorldSizePreset::Medium,
                archetype: arch,
                ..WorldGenSettings::default()
            };
            let mut seen = [false; 16];
            for y in (0..1024).step_by(32) {
                for x in (0..1024).step_by(32) {
                    let tile = sample_tile(&s, x, y);
                    seen[tile.biome as usize] = true;
                }
            }
            let distinct = seen.iter().filter(|&&b| b).count();
            assert!(distinct >= 4, "archetype {arch:?} had only {distinct} biomes");
        }
    }

    #[test]
    fn sampling_is_deterministic_and_titanic_bounds_work() {
        let s = WorldGenSettings {
            seed: 9001,
            size: WorldSizePreset::Titanic,
            ..WorldGenSettings::default()
        };
        let a = sample_tile(&s, 8191, 8191);
        let b = sample_tile(&s, 8191, 8191);
        assert_eq!(a, b);
        assert_eq!(s.size.side(), 8192);
        assert_eq!(s.size.total_regions(), 65_536);
    }

    #[test]
    fn preview_rgba_matches_requested_dimensions() {
        let s = WorldGenSettings::default();
        let buf = render_world_preview_rgba(&s, 64, 64);
        assert_eq!(buf.len(), 64 * 64 * 4);
        assert!(buf.chunks_exact(4).all(|px| px[3] == 255));
    }
}
