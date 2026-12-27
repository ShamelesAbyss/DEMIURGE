//! POLIS — Extensible multi-settlement registry and shared conserved tile stock ledger.

use std::collections::BTreeMap;

use crate::biome_field::Biome;
use crate::surface_dynamics::SurfaceTile;

use super::ids::{BuildingId, FixedName, InhabitantId, PolityId, SettlementId, splitmix64};
use super::surface_access::WorldSurfaceAccess;

/// Minimum Manhattan distance between two distinct settlement anchors.
pub const MIN_SETTLEMENT_SPACING: u16 = 5;
/// Radius of a settlement's core gathering & influence zone.
pub const SETTLEMENT_CORE_RADIUS: u16 = 5;
/// Hard cap for serialized world settlements (fits comfortably inside `DME4`).
pub const MAX_SETTLEMENTS_PER_WORLD: usize = 64;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    Food = 0,
    Wood = 1,
    Stone = 2,
    Ore = 3,
    Tools = 4,
    Goods = 5,
}

impl ResourceKind {
    pub const ALL: [Self; 6] = [
        Self::Food, Self::Wood, Self::Stone, Self::Ore, Self::Tools, Self::Goods,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Food),
            1 => Some(Self::Wood),
            2 => Some(Self::Stone),
            3 => Some(Self::Ore),
            4 => Some(Self::Tools),
            5 => Some(Self::Goods),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Food => b"FOOD",
            Self::Wood => b"WOOD",
            Self::Stone => b"STONE",
            Self::Ore => b"ORE",
            Self::Tools => b"TOOLS",
            Self::Goods => b"GOODS",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceInventory {
    pub food: u32,
    pub wood: u32,
    pub stone: u32,
    pub ore: u32,
    pub tools: u32,
    pub goods: u32,
}

impl ResourceInventory {
    pub fn get(&self, kind: ResourceKind) -> u32 {
        match kind {
            ResourceKind::Food => self.food,
            ResourceKind::Wood => self.wood,
            ResourceKind::Stone => self.stone,
            ResourceKind::Ore => self.ore,
            ResourceKind::Tools => self.tools,
            ResourceKind::Goods => self.goods,
        }
    }

    pub fn set(&mut self, kind: ResourceKind, value: u32) {
        match kind {
            ResourceKind::Food => self.food = value,
            ResourceKind::Wood => self.wood = value,
            ResourceKind::Stone => self.stone = value,
            ResourceKind::Ore => self.ore = value,
            ResourceKind::Tools => self.tools = value,
            ResourceKind::Goods => self.goods = value,
        }
    }

    pub fn add(&mut self, kind: ResourceKind, amount: u32) -> bool {
        let cur = self.get(kind);
        if let Some(next) = cur.checked_add(amount) {
            self.set(kind, next);
            true
        } else {
            false
        }
    }

    pub fn take(&mut self, kind: ResourceKind, amount: u32) -> u32 {
        let cur = self.get(kind);
        let taken = cur.min(amount);
        self.set(kind, cur - taken);
        taken
    }

    pub fn total_units(&self) -> u64 {
        u64::from(self.food) + u64::from(self.wood) + u64::from(self.stone)
            + u64::from(self.ore) + u64::from(self.tools) + u64::from(self.goods)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettlementStatus {
    #[default]
    Active,
    Shortage,
    Famine,
    Disastered,
    Abandoned { tick: u64 },
}

impl SettlementStatus {
    pub fn code(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::Shortage => 1,
            Self::Famine => 2,
            Self::Disastered => 3,
            Self::Abandoned { .. } => 4,
        }
    }

    pub fn abandoned_tick(self) -> u64 {
        match self {
            Self::Abandoned { tick } => tick,
            _ => 0,
        }
    }

    pub fn from_raw(code: u8, tick: u64) -> Option<Self> {
        match code {
            0 => Some(Self::Active),
            1 => Some(Self::Shortage),
            2 => Some(Self::Famine),
            3 => Some(Self::Disastered),
            4 => Some(Self::Abandoned { tick }),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Active => b"ACTIVE",
            Self::Shortage => b"SHORTAGE",
            Self::Famine => b"FAMINE",
            Self::Disastered => b"DISASTER",
            Self::Abandoned { .. } => b"ABANDONED",
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum SettlementTier {
    Ruins = 0,
    #[default]
    Camp = 1,
    Hamlet = 2,
    Village = 3,
    Town = 4,
    City = 5,
}

impl SettlementTier {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Ruins),
            1 => Some(Self::Camp),
            2 => Some(Self::Hamlet),
            3 => Some(Self::Village),
            4 => Some(Self::Town),
            5 => Some(Self::City),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Ruins => b"RUINS",
            Self::Camp => b"CAMP",
            Self::Hamlet => b"HAMLET",
            Self::Village => b"VILLAGE",
            Self::Town => b"TOWN",
            Self::City => b"CITY",
        }
    }
}

/// Distinct visual identity and heraldry colors for procedural banners & clothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BannerHeraldry {
    pub primary_rgb: [u8; 3],
    pub secondary_rgb: [u8; 3],
    pub emblem: u8,
    pub trim: u8,
    pub material_style: u8,
}

impl BannerHeraldry {
    pub fn generate(seed: u64, id: SettlementId) -> Self {
        const PALETTE: &[[u8; 3]] = &[
            [205, 86, 62],   // vermilion ochre
            [58, 128, 174],  // azure harbor
            [74, 152, 92],   // grove emerald
            [218, 171, 68],  // solar amber
            [146, 92, 172],  // royal dusk
            [184, 122, 68],  // bronze hearth
            [66, 158, 156],  // teal fjord
            [182, 74, 114],  // berry banner
        ];
        const TRIM: &[[u8; 3]] = &[
            [244, 224, 168],
            [228, 236, 240],
            [214, 176, 98],
            [196, 214, 172],
        ];
        let mut h = splitmix64(seed ^ u64::from(id.0).wrapping_mul(0xa24b_aed4_963e_e407) ^ 0x4241_4e4e_4552);
        let p_idx = (h as usize) % PALETTE.len();
        h = splitmix64(h);
        let s_idx = (h as usize) % TRIM.len();
        h = splitmix64(h);
        Self {
            primary_rgb: PALETTE[p_idx],
            secondary_rgb: TRIM[s_idx],
            emblem: (h & 7) as u8,
            trim: ((h >> 8) & 3) as u8,
            material_style: ((h >> 16) & 3) as u8,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnvironmentalRisk {
    pub site_flooded: bool,
    pub site_burning: bool,
    pub site_lava: bool,
    pub adjacent_heat: bool,
    pub flood_cut_routes: bool,
    pub scarcity_score: u8,
    pub predator_threat: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EconomyStats {
    pub food_produced: u32,
    pub food_consumed: u32,
    pub food_spoiled: u32,
    pub wood_produced: u32,
    pub wood_spent: u32,
    pub stone_produced: u32,
    pub stone_spent: u32,
    pub ore_produced: u32,
    pub tools_crafted: u32,
    pub goods_crafted: u32,
    pub trade_in: u32,
    pub trade_out: u32,
    pub births: u32,
    pub deaths: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettlementPriorities {
    /// 0..=100 weights steering autonomous role assignment.
    pub food_weight: u8,
    pub wood_weight: u8,
    pub stone_weight: u8,
    pub build_weight: u8,
    pub trade_weight: u8,
    pub defense_weight: u8,
}

impl SettlementPriorities {
    pub fn balanced() -> Self {
        Self {
            food_weight: 50,
            wood_weight: 30,
            stone_weight: 20,
            build_weight: 35,
            trade_weight: 20,
            defense_weight: 15,
        }
    }
}

/// Finite, conserved per-tile natural resources shared across ALL settlements.
/// Prevents two nearby settlements from double-harvesting or duplicating stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileStock {
    pub food_initial: u16,
    pub food_harvested: u16,
    pub food_lost: u16,
    pub wood_initial: u16,
    pub wood_harvested: u16,
    pub wood_lost: u16,
    pub stone_initial: u16,
    pub stone_harvested: u16,
    pub ore_initial: u16,
    pub ore_harvested: u16,
    pub traffic_wear: u16,
    /// Marks whether this tile came from a `v0.0.2` DMC1 migration cell.
    pub legacy_migrated: bool,
}

impl TileStock {
    pub fn food_remaining(self) -> u16 {
        self.food_initial.saturating_sub(self.food_harvested).saturating_sub(self.food_lost)
    }
    pub fn wood_remaining(self) -> u16 {
        self.wood_initial.saturating_sub(self.wood_harvested).saturating_sub(self.wood_lost)
    }
    pub fn stone_remaining(self) -> u16 {
        self.stone_initial.saturating_sub(self.stone_harvested)
    }
    pub fn ore_remaining(self) -> u16 {
        self.ore_initial.saturating_sub(self.ore_harvested)
    }

    pub fn from_biome_and_tile(biome: Biome, tile: &SurfaceTile) -> Self {
        // Exact v0.0.2 DMC1 formulas for Grass/Forest so migrated camps conserve identically.
        let food = match biome {
            Biome::Grass => tile.fuel / 3,
            Biome::Forest => tile.fuel / 8,
            Biome::Hills => 4,
            _ => 0,
        };
        let wood = if biome == Biome::Forest { tile.fuel / 3 } else { 0 };
        let stone = match biome {
            Biome::Mountain => 48,
            Biome::Hills => 28,
            _ => tile.stone.min(64),
        };
        let ore = match biome {
            Biome::Mountain => 16,
            Biome::Hills => 6,
            _ => 0,
        };
        Self {
            food_initial: food,
            food_harvested: 0,
            food_lost: 0,
            wood_initial: wood,
            wood_harvested: 0,
            wood_lost: 0,
            stone_initial: stone,
            stone_harvested: 0,
            ore_initial: ore,
            ore_harvested: 0,
            traffic_wear: 0,
            legacy_migrated: false,
        }
    }

    pub fn remaining(self, kind: ResourceKind) -> u16 {
        match kind {
            ResourceKind::Food => self.food_remaining(),
            ResourceKind::Wood => self.wood_remaining(),
            ResourceKind::Stone => self.stone_remaining(),
            ResourceKind::Ore => self.ore_remaining(),
            _ => 0,
        }
    }

    pub fn take(&mut self, kind: ResourceKind, limit: u16) -> u16 {
        match kind {
            ResourceKind::Food => {
                let n = self.food_remaining().min(limit);
                self.food_harvested += n;
                n
            }
            ResourceKind::Wood => {
                let n = self.wood_remaining().min(limit);
                self.wood_harvested += n;
                n
            }
            ResourceKind::Stone => {
                let n = self.stone_remaining().min(limit);
                self.stone_harvested += n;
                n
            }
            ResourceKind::Ore => {
                let n = self.ore_remaining().min(limit);
                self.ore_harvested += n;
                n
            }
            _ => 0,
        }
    }

    pub fn observe_live_fire(&mut self, biome: Biome, live: &SurfaceTile) {
        let live_food = match biome {
            Biome::Grass => live.fuel / 3,
            Biome::Forest => live.fuel / 8,
            Biome::Hills => 4,
            _ => 0,
        };
        let live_wood = if biome == Biome::Forest { live.fuel / 3 } else { 0 };
        let food_loss = self.food_initial.saturating_sub(live_food)
            .min(self.food_initial.saturating_sub(self.food_harvested));
        let wood_loss = self.wood_initial.saturating_sub(live_wood)
            .min(self.wood_initial.saturating_sub(self.wood_harvested));
        self.food_lost = self.food_lost.max(food_loss);
        self.wood_lost = self.wood_lost.max(wood_loss);
        // Cooled volcanic stone adds newly quarriable mineral supply once.
        let extra_stone = live.stone.min(64);
        if matches!(biome, Biome::Grass | Biome::Forest | Biome::Sand | Biome::Lava | Biome::Snow)
            && extra_stone > self.stone_initial
        {
            self.stone_initial = extra_stone;
        }
    }

    pub fn balanced(self) -> bool {
        u32::from(self.food_harvested) + u32::from(self.food_lost) <= u32::from(self.food_initial)
            && u32::from(self.wood_harvested) + u32::from(self.wood_lost) <= u32::from(self.wood_initial)
            && self.stone_harvested <= self.stone_initial
            && self.ore_harvested <= self.ore_initial
    }
}

/// Shared conserved world tile resource ledger across all settlements.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileResourceLedger {
    tiles: BTreeMap<(u16, u16), TileStock>,
}

impl TileResourceLedger {
    pub fn new() -> Self { Self { tiles: BTreeMap::new() } }
    pub fn len(&self) -> usize { self.tiles.len() }
    pub fn is_empty(&self) -> bool { self.tiles.is_empty() }
    pub fn iter(&self) -> impl Iterator<Item = (&(u16, u16), &TileStock)> { self.tiles.iter() }
    pub fn get(&self, x: u16, y: u16) -> Option<&TileStock> { self.tiles.get(&(x, y)) }

    pub fn insert_exact(&mut self, x: u16, y: u16, stock: TileStock) {
        self.tiles.insert((x, y), stock);
    }

    pub fn ensure(&mut self, surface: &dyn WorldSurfaceAccess, x: u16, y: u16) -> Option<&mut TileStock> {
        if !surface.is_loaded(x, y) { return None; }
        let biome = surface.baseline_biome(x, y)?;
        let baseline = surface.baseline_tile(x, y)?;
        let live = surface.live_tile(x, y)?;
        let entry = self.tiles.entry((x, y)).or_insert_with(|| TileStock::from_biome_and_tile(biome, baseline));
        entry.observe_live_fire(biome, live);
        Some(entry)
    }

    pub fn record_traffic(&mut self, surface: &dyn WorldSurfaceAccess, x: u16, y: u16) {
        if let Some(entry) = self.ensure(surface, x, y) {
            entry.traffic_wear = entry.traffic_wear.saturating_add(1);
        }
    }

    pub fn all_balanced(&self) -> bool {
        self.tiles.values().all(|t| t.balanced())
    }
}

/// Persistent state for a single autonomous settlement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementState {
    pub id: SettlementId,
    pub name: FixedName,
    pub founded_tick: u64,
    pub site: (u16, u16),
    pub polity_id: Option<PolityId>,
    pub leader: Option<InhabitantId>,
    pub status: SettlementStatus,
    pub tier: SettlementTier,
    pub heraldry: BannerHeraldry,
    pub inventory: ResourceInventory,
    pub housing_capacity: u16,
    pub storage_capacity: u32,
    pub granary_capacity: u32,
    pub population_count: u16,
    pub influence_radius: u16,
    pub risk: EnvironmentalRisk,
    pub stats: EconomyStats,
    pub priorities: SettlementPriorities,
    pub famine_ticks: u16,
    pub prosperity_ticks: u16,
    pub growth_cooldown: u8,
    pub road_center: Option<BuildingId>,
    pub legacy_source: bool,
    pub legacy_houses: u8,
}

impl SettlementState {
    pub fn storage_room(&self, kind: ResourceKind) -> u32 {
        let cap = if kind == ResourceKind::Food {
            self.storage_capacity.saturating_add(self.granary_capacity)
        } else {
            self.storage_capacity
        };
        cap.saturating_sub(self.inventory.get(kind))
    }

    pub fn deposit(&mut self, kind: ResourceKind, amount: u32) -> u32 {
        let room = self.storage_room(kind);
        let accepted = amount.min(room);
        let _ = self.inventory.add(kind, accepted);
        accepted
    }

    pub fn deposit_exact_unchecked_cap(&mut self, kind: ResourceKind, amount: u32) {
        let _ = self.inventory.add(kind, amount);
    }

    pub fn refresh_tier(&mut self, completed_buildings: usize) {
        if self.population_count == 0 {
            self.tier = SettlementTier::Ruins;
            return;
        }
        self.tier = match (self.population_count, completed_buildings) {
            (p, b) if p >= 36 && b >= 14 => SettlementTier::City,
            (p, b) if p >= 18 && b >= 9 => SettlementTier::Town,
            (p, b) if p >= 9 && b >= 5 => SettlementTier::Village,
            (p, b) if p >= 5 && b >= 2 => SettlementTier::Hamlet,
            _ => SettlementTier::Camp,
        };
    }

    pub fn base_influence(&self) -> u16 {
        let tier_bonus = match self.tier {
            SettlementTier::Ruins => 1,
            SettlementTier::Camp => 3,
            SettlementTier::Hamlet => 4,
            SettlementTier::Village => 6,
            SettlementTier::Town => 8,
            SettlementTier::City => 11,
        };
        tier_bonus
    }

    pub fn is_abandoned(&self) -> bool {
        matches!(self.status, SettlementStatus::Abandoned { .. })
    }
}

/// Multi-settlement registry holding disjoint, stably-identified communities.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolisRegistry {
    next_id: u32,
    settlements: BTreeMap<SettlementId, SettlementState>,
}

impl PolisRegistry {
    pub fn new() -> Self {
        Self { next_id: 1, settlements: BTreeMap::new() }
    }

    pub fn next_id(&self) -> u32 { self.next_id }
    pub fn len(&self) -> usize { self.settlements.len() }
    pub fn is_empty(&self) -> bool { self.settlements.is_empty() }
    pub fn get(&self, id: SettlementId) -> Option<&SettlementState> { self.settlements.get(&id) }
    pub fn get_mut(&mut self, id: SettlementId) -> Option<&mut SettlementState> { self.settlements.get_mut(&id) }
    pub fn iter(&self) -> impl Iterator<Item = &SettlementState> { self.settlements.values() }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut SettlementState> { self.settlements.values_mut() }
    pub fn ids(&self) -> Vec<SettlementId> { self.settlements.keys().copied().collect() }

    pub fn settlement_at_tile(&self, x: u16, y: u16) -> Option<&SettlementState> {
        self.settlements.values().find(|s| s.site == (x, y))
    }

    pub fn can_found_at(&self, x: u16, y: u16, surface: &dyn WorldSurfaceAccess) -> bool {
        if self.settlements.len() >= MAX_SETTLEMENTS_PER_WORLD { return false; }
        if !surface.is_terrain_walkable(x, y) { return false; }
        self.settlements.values().all(|s| {
            s.site.0.abs_diff(x) + s.site.1.abs_diff(y) >= MIN_SETTLEMENT_SPACING
        })
    }

    pub fn insert_exact(&mut self, state: SettlementState) -> bool {
        if self.settlements.contains_key(&state.id) || state.id.0 == 0 {
            return false;
        }
        if state.id.0 >= self.next_id {
            self.next_id = state.id.0.saturating_add(1);
        }
        self.settlements.insert(state.id, state);
        true
    }

    pub fn set_next_id(&mut self, next_id: u32) {
        self.next_id = next_id;
    }

    pub fn allocate_id(&mut self) -> Option<SettlementId> {
        let id = SettlementId(self.next_id);
        self.next_id = self.next_id.checked_add(1)?;
        Some(id)
    }

    pub fn remove_empty(&mut self, id: SettlementId) -> Option<SettlementState> {
        self.settlements.remove(&id)
    }
}
