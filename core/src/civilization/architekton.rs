//! ARCHITEKTON — Extensible organic building library with functional simulation
//! roles, construction material costs, stages, damage, and terrain placement rules.

use crate::biome_field::Biome;

use super::ids::{BuildingId, SettlementId};
use super::surface_access::WorldSurfaceAccess;

pub const MAX_BUILDINGS_PER_WORLD: usize = 512;

/// All seventeen architectural building types in Operation Pantheon.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuildingKind {
    Tent = 0,
    Campfire = 1,
    PrimitiveHut = 2,
    TimberHouse = 3,
    StoneHouse = 4,
    Farm = 5,
    Granary = 6,
    Warehouse = 7,
    Workshop = 8,
    Market = 9,
    Road = 10,
    Bridge = 11,
    Dock = 12,
    GuardTower = 13,
    DefensiveWall = 14,
    CivicHall = 15,
    Fortress = 16,
}

impl BuildingKind {
    pub const ALL: [Self; 17] = [
        Self::Tent, Self::Campfire, Self::PrimitiveHut, Self::TimberHouse,
        Self::StoneHouse, Self::Farm, Self::Granary, Self::Warehouse,
        Self::Workshop, Self::Market, Self::Road, Self::Bridge, Self::Dock,
        Self::GuardTower, Self::DefensiveWall, Self::CivicHall, Self::Fortress,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Tent),
            1 => Some(Self::Campfire),
            2 => Some(Self::PrimitiveHut),
            3 => Some(Self::TimberHouse),
            4 => Some(Self::StoneHouse),
            5 => Some(Self::Farm),
            6 => Some(Self::Granary),
            7 => Some(Self::Warehouse),
            8 => Some(Self::Workshop),
            9 => Some(Self::Market),
            10 => Some(Self::Road),
            11 => Some(Self::Bridge),
            12 => Some(Self::Dock),
            13 => Some(Self::GuardTower),
            14 => Some(Self::DefensiveWall),
            15 => Some(Self::CivicHall),
            16 => Some(Self::Fortress),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Tent => b"TENT",
            Self::Campfire => b"CAMPFIRE",
            Self::PrimitiveHut => b"HUT",
            Self::TimberHouse => b"TIMBER HOUSE",
            Self::StoneHouse => b"STONE HOUSE",
            Self::Farm => b"FARM",
            Self::Granary => b"GRANARY",
            Self::Warehouse => b"WAREHOUSE",
            Self::Workshop => b"WORKSHOP",
            Self::Market => b"MARKET",
            Self::Road => b"ROAD",
            Self::Bridge => b"BRIDGE",
            Self::Dock => b"DOCK",
            Self::GuardTower => b"GUARD TOWER",
            Self::DefensiveWall => b"WALL",
            Self::CivicHall => b"CIVIC HALL",
            Self::Fortress => b"FORTRESS",
        }
    }

    /// `(wood_cost, stone_cost, work_required)` for legitimate construction.
    pub const fn cost(self) -> (u16, u16, u16) {
        match self {
            Self::Tent => (4, 0, 2),
            Self::Campfire => (3, 1, 1),
            Self::PrimitiveHut => (8, 0, 3),
            Self::TimberHouse => (12, 2, 4),
            Self::StoneHouse => (8, 12, 6),
            Self::Farm => (6, 0, 3),
            Self::Granary => (10, 4, 4),
            Self::Warehouse => (14, 6, 5),
            Self::Workshop => (12, 6, 5),
            Self::Market => (14, 4, 5),
            Self::Road => (1, 1, 1),
            Self::Bridge => (8, 4, 4),
            Self::Dock => (12, 2, 5),
            Self::GuardTower => (8, 10, 5),
            Self::DefensiveWall => (3, 8, 3),
            Self::CivicHall => (18, 18, 8),
            Self::Fortress => (24, 30, 12),
        }
    }

    pub const fn housing_bonus(self) -> u16 {
        match self {
            Self::Tent => 2,
            Self::PrimitiveHut => 3,
            Self::TimberHouse => 4,
            Self::StoneHouse => 6,
            Self::CivicHall => 2,
            Self::Fortress => 4,
            _ => 0,
        }
    }

    pub const fn storage_bonus(self) -> u32 {
        match self {
            Self::Warehouse => 160,
            Self::CivicHall => 80,
            Self::Market => 60,
            Self::Fortress => 100,
            _ => 0,
        }
    }

    pub const fn granary_bonus(self) -> u32 {
        match self {
            Self::Granary => 200,
            Self::Farm => 24,
            _ => 0,
        }
    }

    pub const fn influence_bonus(self) -> u16 {
        match self {
            Self::GuardTower => 3,
            Self::CivicHall => 4,
            Self::Fortress => 6,
            Self::Market => 2,
            _ => 0,
        }
    }

    pub const fn max_hp(self) -> u16 {
        match self {
            Self::Tent | Self::Campfire | Self::Road => 30,
            Self::PrimitiveHut | Self::Farm => 50,
            Self::TimberHouse | Self::Granary | Self::Dock | Self::Bridge => 80,
            Self::Warehouse | Self::Workshop | Self::Market => 100,
            Self::StoneHouse | Self::GuardTower | Self::DefensiveWall => 140,
            Self::CivicHall => 180,
            Self::Fortress => 260,
        }
    }

    pub const fn emits_light(self) -> u8 {
        match self {
            Self::Campfire => 13,
            Self::CivicHall | Self::Fortress => 11,
            Self::Market | Self::GuardTower => 10,
            Self::TimberHouse | Self::StoneHouse | Self::Workshop => 9,
            Self::PrimitiveHut | Self::Tent | Self::Warehouse | Self::Granary | Self::Dock => 7,
            _ => 0,
        }
    }

    pub const fn is_major_landmark(self) -> bool {
        matches!(
            self,
            Self::CivicHall | Self::Fortress | Self::GuardTower | Self::Market | Self::Warehouse | Self::Dock
        )
    }

    pub const fn is_infrastructure(self) -> bool {
        matches!(self, Self::Road | Self::Bridge | Self::DefensiveWall)
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BuildingStage {
    #[default]
    Foundation = 0,
    Framing = 1,
    Complete = 2,
    Damaged = 3,
    Abandoned = 4,
}

impl BuildingStage {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Foundation),
            1 => Some(Self::Framing),
            2 => Some(Self::Complete),
            3 => Some(Self::Damaged),
            4 => Some(Self::Abandoned),
            _ => None,
        }
    }

    pub fn is_operational(self) -> bool {
        matches!(self, Self::Complete | Self::Damaged)
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Foundation => b"FOUNDATION",
            Self::Framing => b"FRAMING",
            Self::Complete => b"COMPLETE",
            Self::Damaged => b"DAMAGED",
            Self::Abandoned => b"ABANDONED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildingRecord {
    pub id: BuildingId,
    pub settlement_id: SettlementId,
    pub kind: BuildingKind,
    pub x: u16,
    pub y: u16,
    pub stage: BuildingStage,
    pub wood_delivered: u16,
    pub stone_delivered: u16,
    pub work_progress: u16,
    pub hp: u16,
    pub crop_growth: u8, // 0..=3 stage for Farms
}

impl BuildingRecord {
    pub fn new_site(id: BuildingId, settlement_id: SettlementId, kind: BuildingKind, x: u16, y: u16) -> Self {
        let max_hp = kind.max_hp();
        Self {
            id,
            settlement_id,
            kind,
            x,
            y,
            stage: BuildingStage::Foundation,
            wood_delivered: 0,
            stone_delivered: 0,
            work_progress: 0,
            hp: max_hp / 4,
            crop_growth: 0,
        }
    }

    pub fn new_complete(id: BuildingId, settlement_id: SettlementId, kind: BuildingKind, x: u16, y: u16) -> Self {
        let (wood_req, stone_req, work_req) = kind.cost();
        Self {
            id,
            settlement_id,
            kind,
            x,
            y,
            stage: BuildingStage::Complete,
            wood_delivered: wood_req,
            stone_delivered: stone_req,
            work_progress: work_req,
            hp: kind.max_hp(),
            crop_growth: if kind == BuildingKind::Farm { 1 } else { 0 },
        }
    }

    pub fn materials_ready(self) -> bool {
        let (w_req, s_req, _) = self.kind.cost();
        self.wood_delivered >= w_req && self.stone_delivered >= s_req
    }

    pub fn missing_wood(self) -> u16 {
        self.kind.cost().0.saturating_sub(self.wood_delivered)
    }

    pub fn missing_stone(self) -> u16 {
        self.kind.cost().1.saturating_sub(self.stone_delivered)
    }

    pub fn advance_work(&mut self, amount: u16) -> bool {
        let (_, _, work_req) = self.kind.cost();
        if self.stage == BuildingStage::Damaged {
            let max_hp = self.kind.max_hp();
            self.hp = self.hp.saturating_add(amount * 15).min(max_hp);
            if self.hp >= max_hp {
                self.stage = BuildingStage::Complete;
                return true;
            }
            return false;
        }
        if self.stage.is_operational() || self.stage == BuildingStage::Abandoned {
            return false;
        }
        if !self.materials_ready() {
            return false;
        }
        self.work_progress = self.work_progress.saturating_add(amount).min(work_req);
        let max_hp = self.kind.max_hp();
        if self.work_progress >= work_req {
            self.stage = BuildingStage::Complete;
            self.hp = max_hp;
            true
        } else {
            if self.work_progress * 2 >= work_req {
                self.stage = BuildingStage::Framing;
                self.hp = max_hp / 2;
            }
            false
        }
    }
}

/// Validates terrain & neighborhood rules for a candidate building site.
pub fn site_valid_for_building(
    surface: &dyn WorldSurfaceAccess,
    existing: &[BuildingRecord],
    kind: BuildingKind,
    x: u16,
    y: u16,
) -> bool {
    if !surface.is_loaded(x, y) { return false; }
    if existing.iter().any(|b| (b.x, b.y) == (x, y) && b.kind != BuildingKind::Road) {
        return false;
    }
    let Some(live) = surface.live_tile(x, y) else { return false; };
    if live.lava > 0 || live.burning { return false; }
    let biome = surface.baseline_biome(x, y).unwrap_or(Biome::Grass);

    match kind {
        BuildingKind::Bridge => {
            // Bridges span shallow water connecting walkable banks.
            let is_shallow = live.water > 4 && live.water <= 64;
            if !is_shallow { return false; }
            let ew_banks = x.checked_sub(1).is_some_and(|lx| surface.is_terrain_walkable(lx, y))
                && x.checked_add(1).is_some_and(|rx| surface.is_terrain_walkable(rx, y));
            let ns_banks = y.checked_sub(1).is_some_and(|uy| surface.is_terrain_walkable(x, uy))
                && y.checked_add(1).is_some_and(|dy| surface.is_terrain_walkable(x, dy));
            ew_banks || ns_banks
        }
        BuildingKind::Dock => {
            if !surface.is_terrain_walkable(x, y) { return false; }
            [
                x.checked_sub(1).map(|nx| (nx, y)),
                x.checked_add(1).map(|nx| (nx, y)),
                y.checked_sub(1).map(|ny| (x, ny)),
                y.checked_add(1).map(|ny| (x, ny)),
            ]
            .into_iter()
            .flatten()
            .any(|(nx, ny)| surface.live_tile(nx, ny).is_some_and(|t| t.water > 4))
        }
        BuildingKind::Farm => {
            surface.is_terrain_walkable(x, y)
                && matches!(biome, Biome::Grass | Biome::Forest | Biome::Sand)
        }
        BuildingKind::Road => surface.is_terrain_walkable(x, y),
        _ => {
            surface.is_terrain_walkable(x, y)
                && !matches!(biome, Biome::DeepOcean | Biome::Lava)
        }
    }
}

/// Deterministic ring search choosing the best valid site for a planned structure.
pub fn choose_building_site(
    surface: &dyn WorldSurfaceAccess,
    existing: &[BuildingRecord],
    anchor: (u16, u16),
    kind: BuildingKind,
    max_radius: u16,
) -> Option<(u16, u16)> {
    let min_r = match kind {
        BuildingKind::GuardTower | BuildingKind::DefensiveWall => 3,
        BuildingKind::Farm | BuildingKind::Dock | BuildingKind::Bridge => 1,
        _ => 1,
    };
    for r in min_r..=max_radius {
        for dy in -(r as i32)..=(r as i32) {
            for dx in -(r as i32)..=(r as i32) {
                if dx.unsigned_abs() + dy.unsigned_abs() != u32::from(r) {
                    continue;
                }
                let Some(tx) = anchor.0.checked_add_signed(dx as i16) else { continue; };
                let Some(ty) = anchor.1.checked_add_signed(dy as i16) else { continue; };
                if site_valid_for_building(surface, existing, kind, tx, ty) {
                    return Some((tx, ty));
                }
            }
        }
    }
    None
}
