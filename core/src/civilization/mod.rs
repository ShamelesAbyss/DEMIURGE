//! OPERATION PANTHEON — Autonomous, persistent multi-settlement civilization core.
//!
//! Pure `std`, `#![forbid(unsafe_code)]`, deterministic, and camera-independent.
//! Integrates cleanly beside DEMIURGE v0.0.2's legacy `Settlement` via lossless
//! `DME1`/`DME2`/`DME3` -> `DME4` migration without modifying or breaking existing saves.

pub mod architekton;
pub mod ascendant;
pub mod codec;
pub mod concordia;
pub mod hominis;
pub mod ids;
pub mod imperium;
pub mod logos;
pub mod memoria;
pub mod oikonomia;
pub mod polis;
pub mod refuge;
pub mod surface_access;

use crate::biome_field::Biome;
use crate::settlement::Settlement;
use crate::surface_region::SurfaceRegion;

use architekton::{BuildingKind, BuildingRecord, BuildingStage};
use concordia::DiplomacyTable;
use hominis::{BondKind, HeritableTraits, Inhabitant, Occupation};
use ids::{BuildingId, InhabitantId, PolityId, SettlementId, procedural_settlement_name};
use imperium::{PolityRecord, TerritoryMap};
use memoria::{EventKind, MemoriaChronicle};
use polis::{
    BannerHeraldry, EconomyStats, EnvironmentalRisk, PolisRegistry, ResourceInventory,
    ResourceKind, SettlementPriorities, SettlementState, SettlementStatus, SettlementTier,
    TileResourceLedger, TileStock,
};
use surface_access::{SingleRegionSurface, WorldSurfaceAccess};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CivilizationTickReport {
    pub food_delivered: u32,
    pub wood_delivered: u32,
    pub stone_delivered: u32,
    pub ore_delivered: u32,
    pub food_spoiled: u32,
    pub buildings_completed: u32,
    pub trades_completed: u32,
    pub births: u32,
    pub deaths: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundError {
    OutsideLoadedRegion,
    Impassable,
    TooCloseToExisting,
    CapacityReached,
}

/// Top-level authoritative container for all civilizations in a DEMIURGE world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CivilizationState {
    pub seed: u64,
    pub tick: u64,
    pub neural_enabled: bool,
    pub polis: PolisRegistry,
    pub ledger: TileResourceLedger,
    pub buildings: Vec<BuildingRecord>,
    pub inhabitants: Vec<Inhabitant>,
    pub polities: Vec<PolityRecord>,
    pub diplomacy: DiplomacyTable,
    pub territory: TerritoryMap,
    pub chronicle: MemoriaChronicle,
    pub next_inhabitant_id: u64,
    pub next_building_id: u32,
    pub next_polity_id: u32,
}

impl CivilizationState {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            tick: 0,
            neural_enabled: false,
            polis: PolisRegistry::new(),
            ledger: TileResourceLedger::new(),
            buildings: Vec::new(),
            inhabitants: Vec::new(),
            polities: Vec::new(),
            diplomacy: DiplomacyTable::new(),
            territory: TerritoryMap::new(),
            chronicle: MemoriaChronicle::new(),
            next_inhabitant_id: 1,
            next_building_id: 1,
            next_polity_id: 1,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.polis.is_empty() && self.inhabitants.is_empty() && self.buildings.is_empty()
    }

    pub fn allocate_inhabitant_id(&mut self) -> InhabitantId {
        let id = InhabitantId(self.next_inhabitant_id);
        self.next_inhabitant_id = self.next_inhabitant_id.saturating_add(1);
        id
    }

    pub fn allocate_building_id(&mut self) -> BuildingId {
        let id = BuildingId(self.next_building_id);
        self.next_building_id = self.next_building_id.saturating_add(1);
        id
    }

    /// Recomputes territory claims against the supplied loaded surface.
    pub fn refresh_territory(&mut self, surface: &dyn WorldSurfaceAccess) {
        self.territory.recompute(surface, self.polis.iter(), &self.buildings);
    }

    /// Founds a new autonomous settlement with 3 founders (Leader, Forager, Woodcutter),
    /// initial camp structures (Tent + Campfire), and conserved starter rations.
    pub fn found_settlement(
        &mut self,
        surface: &dyn WorldSurfaceAccess,
        x: u16,
        y: u16,
        founder_count: u16,
    ) -> Result<SettlementId, FoundError> {
        if !surface.is_loaded(x, y) {
            return Err(FoundError::OutsideLoadedRegion);
        }
        if !surface.is_terrain_walkable(x, y) {
            return Err(FoundError::Impassable);
        }
        if self.polis.len() >= polis::MAX_SETTLEMENTS_PER_WORLD {
            return Err(FoundError::CapacityReached);
        }
        if !self.polis.can_found_at(x, y, surface) {
            return Err(FoundError::TooCloseToExisting);
        }

        let sid = self.polis.allocate_id().ok_or(FoundError::CapacityReached)?;
        let biome = surface.baseline_biome(x, y).unwrap_or(Biome::Grass);
        let name = procedural_settlement_name(self.seed, sid, x, y, biome);
        let heraldry = BannerHeraldry::generate(self.seed, sid);
        let tick = surface.tick_count();
        self.tick = tick;

        let mut inventory = ResourceInventory::default();
        // Starter kit harvested legitimately from founding site neighborhood where available.
        let mut starter_food = 0u32;
        for dy in -1i16..=1 {
            for dx in -1i16..=1 {
                if let (Some(tx), Some(ty)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) {
                    if let Some(st) = self.ledger.ensure(surface, tx, ty) {
                        if starter_food < 6 {
                            let need = (6 - starter_food) as u16;
                            starter_food += u32::from(st.take(ResourceKind::Food, need));
                        }
                    }
                }
            }
        }
        inventory.set(ResourceKind::Food, starter_food);

        let camp_id = self.allocate_building_id();
        self.buildings.push(BuildingRecord::new_complete(camp_id, sid, BuildingKind::Tent, x, y));
        let fire_pos = oikonomia::cardinal_neighbors(x, y)
            .find(|&(nx, ny)| surface.is_terrain_walkable(nx, ny))
            .unwrap_or((x, y));
        if fire_pos != (x, y) {
            let fire_id = self.allocate_building_id();
            self.buildings.push(BuildingRecord::new_complete(fire_id, sid, BuildingKind::Campfire, fire_pos.0, fire_pos.1));
        }

        let pid = PolityId(self.next_polity_id);
        self.next_polity_id = self.next_polity_id.saturating_add(1);

        let mut state = SettlementState {
            id: sid,
            name,
            founded_tick: tick,
            site: (x, y),
            polity_id: Some(pid),
            leader: None,
            status: SettlementStatus::Active,
            tier: SettlementTier::Camp,
            heraldry,
            inventory,
            housing_capacity: 4,
            storage_capacity: 120,
            granary_capacity: 0,
            population_count: 0,
            influence_radius: 3,
            risk: EnvironmentalRisk::default(),
            stats: EconomyStats { food_produced: starter_food, ..EconomyStats::default() },
            priorities: SettlementPriorities::balanced(),
            famine_ticks: 0,
            prosperity_ticks: 0,
            growth_cooldown: 0,
            road_center: Some(camp_id),
            legacy_source: false,
            legacy_houses: 0,
        };

        let founders = founder_count.max(1);
        let roles = [
            Occupation::Leader, Occupation::Forager, Occupation::Woodcutter,
            Occupation::Builder, Occupation::Miner, Occupation::Farmer,
            Occupation::Trader, Occupation::Guard, Occupation::Healer,
            Occupation::Hunter, Occupation::Explorer,
        ];
        let mut created_ids = Vec::with_capacity(usize::from(founders));
        for i in 0..usize::from(founders) {
            let cid = self.allocate_inhabitant_id();
            let traits = HeritableTraits::seeded(self.seed, cid);
            let occ = roles[i % roles.len()];
            let mut citizen = Inhabitant::new(self.seed, cid, sid, occ, x, y, traits, self.neural_enabled);
            citizen.home = Some(camp_id);
            for &other in &created_ids {
                citizen.add_bond(other, BondKind::Workmate, 25);
            }
            created_ids.push(cid);
            self.inhabitants.push(citizen);
        }
        state.leader = created_ids.first().copied();
        state.population_count = founders;
        state.housing_capacity = founders.max(4);
        let polity = PolityRecord::found(self.seed, pid, &state, tick);
        self.polities.push(polity);
        self.polis.insert_exact(state);
        self.chronicle.record(tick, EventKind::SettlementFounded, Some(sid), None, None, u32::from(founders));
        self.refresh_territory(surface);
        Ok(sid)
    }

    /// Reoccupies an abandoned settlement site using conserved local food/stores.
    pub fn reoccupy_settlement(
        &mut self,
        surface: &dyn WorldSurfaceAccess,
        sid: SettlementId,
    ) -> Result<(), FoundError> {
        let Some((site, abandoned)) = self.polis.get(sid).map(|s| (s.site, s.is_abandoned())) else {
            return Err(FoundError::OutsideLoadedRegion);
        };
        if !abandoned { return Err(FoundError::TooCloseToExisting); }
        if !surface.is_terrain_walkable(site.0, site.1) { return Err(FoundError::Impassable); }
        let tick = surface.tick_count();
        let stored = self.polis.get(sid).unwrap().inventory.food;
        let mut gathered = 0u32;
        if stored < 2 {
            let mut needed = 2 - stored;
            for dy in -2i16..=2 {
                for dx in -2i16..=2 {
                    if needed == 0 { break; }
                    if let (Some(tx), Some(ty)) = (site.0.checked_add_signed(dx), site.1.checked_add_signed(dy)) {
                        if let Some(st) = self.ledger.ensure(surface, tx, ty) {
                            let take = st.take(ResourceKind::Food, needed as u16);
                            gathered += u32::from(take);
                            needed -= u32::from(take);
                        }
                    }
                }
            }
            if stored + gathered < 2 {
                return Err(FoundError::Impassable);
            }
        }
        if let Some(s) = self.polis.get_mut(sid) {
            s.inventory.food = (s.inventory.food + gathered).saturating_sub(2);
            s.stats.food_consumed = s.stats.food_consumed.saturating_add(2);
            s.status = SettlementStatus::Active;
            s.famine_ticks = 0;
        }
        for b in self.buildings.iter_mut().filter(|b| b.settlement_id == sid) {
            if b.stage == BuildingStage::Abandoned {
                b.stage = BuildingStage::Complete;
                b.hp = b.kind.max_hp();
            }
        }
        for occ in [Occupation::Leader, Occupation::Forager] {
            let cid = self.allocate_inhabitant_id();
            let traits = HeritableTraits::seeded(self.seed, cid);
            self.inhabitants.push(Inhabitant::new(self.seed, cid, sid, occ, site.0, site.1, traits, self.neural_enabled));
        }
        oikonomia::sync_population_counts(self);
        self.chronicle.record(tick, EventKind::SettlementReoccupied, Some(sid), None, None, 2);
        self.refresh_territory(surface);
        Ok(())
    }

    /// Lossless migration from an authoritative `DEMIURGE v0.0.2` (`DMC1`) single camp.
    /// Exact per-cell `initial`, `lost`, and `gathered` stocks are copied into the
    /// shared `TileResourceLedger` with ZERO resource duplication.
    pub fn migrate_legacy_camp(seed: u64, region: &SurfaceRegion, camp: &Settlement) -> Self {
        let mut civ = Self::new(seed);
        civ.tick = camp.tick_count();
        let dmc1 = camp.checkpoint_bytes();
        let site = camp.site();
        let ledger = camp.ledger();
        let pop = camp.population();
        let houses = camp.houses();

        // Parse exact DMC1 7×7 diamond cells so per-tile depletion/loss is 100% preserved.
        const HEADER: usize = 24;
        const ENTRY: usize = 20;
        const SIDE: i16 = 7;
        const RADIUS: i16 = 3;
        for (i, slot) in dmc1[HEADER..].chunks_exact(ENTRY).enumerate() {
            let dx = (i as i16 % SIDE) - RADIUS;
            let dy = (i as i16 / SIDE) - RADIUS;
            if dx.abs() + dy.abs() > RADIUS { continue; }
            let (Some(tx), Some(ty)) = (site.0.checked_add_signed(dx), site.1.checked_add_signed(dy)) else {
                continue;
            };
            let (Some(biome), Some(base_tile)) = (region.baseline_biome(tx, ty), region.baseline_tile(tx, ty)) else {
                continue;
            };
            let mut st = TileStock::from_biome_and_tile(biome, base_tile);
            // The original camp had no Hills food. Preserve exact legacy food
            // and wood baselines even where new Pantheon tiles use richer rules.
            (st.food_initial, st.wood_initial) = crate::settlement::capacity(biome, base_tile);
            st.food_lost = u16::from_le_bytes([slot[12], slot[13]]);
            st.food_harvested = u16::from_le_bytes([slot[14], slot[15]]);
            st.wood_lost = u16::from_le_bytes([slot[16], slot[17]]);
            st.wood_harvested = u16::from_le_bytes([slot[18], slot[19]]);
            st.legacy_migrated = true;
            civ.ledger.insert_exact(tx, ty, st);
        }

        let sid = civ.polis.allocate_id().expect("fresh registry");
        let biome = region.baseline_biome(site.0, site.1).unwrap_or(Biome::Grass);
        let name = procedural_settlement_name(seed, sid, site.0, site.1, biome);
        let heraldry = BannerHeraldry::generate(seed, sid);
        let pid = PolityId(civ.next_polity_id);
        civ.next_polity_id += 1;

        let mut inventory = ResourceInventory::default();
        inventory.set(ResourceKind::Food, u32::from(ledger.food.stored));
        inventory.set(ResourceKind::Wood, u32::from(ledger.wood.stored));

        let tent_id = civ.allocate_building_id();
        let mut tent = BuildingRecord::new_complete(tent_id, sid, BuildingKind::Tent, site.0, site.1);
        if pop == 0 { tent.stage = BuildingStage::Abandoned; }
        civ.buildings.push(tent);

        // Preserve every built legacy shelter verbatim as a standing TimberHouse/PrimitiveHut.
        let house_offsets = [(-1i16, 0i16), (1, 0), (0, -1)];
        for h_idx in 0..usize::from(houses) {
            let (ox, oy) = house_offsets[h_idx % house_offsets.len()];
            let bx = site.0.checked_add_signed(ox).unwrap_or(site.0);
            let by = site.1.checked_add_signed(oy).unwrap_or(site.1);
            let kind = if h_idx == 0 { BuildingKind::PrimitiveHut } else { BuildingKind::TimberHouse };
            let bid = civ.allocate_building_id();
            let mut b = BuildingRecord::new_complete(bid, sid, kind, bx, by);
            if pop == 0 { b.stage = BuildingStage::Abandoned; }
            civ.buildings.push(b);
        }

        let status = if pop == 0 {
            SettlementStatus::Abandoned { tick: camp.tick_count() }
        } else {
            SettlementStatus::Active
        };
        let state = SettlementState {
            id: sid,
            name,
            founded_tick: 0,
            site,
            polity_id: Some(pid),
            leader: None,
            status,
            tier: if pop == 0 { SettlementTier::Ruins } else if houses >= 2 { SettlementTier::Hamlet } else { SettlementTier::Camp },
            heraldry,
            inventory,
            housing_capacity: 2 + u16::from(houses) * 2,
            storage_capacity: 120,
            granary_capacity: 0,
            population_count: u16::from(pop),
            influence_radius: 3,
            risk: EnvironmentalRisk::default(),
            stats: EconomyStats {
                food_produced: u32::from(ledger.food.harvested),
                food_consumed: u32::from(ledger.food.used),
                wood_produced: u32::from(ledger.wood.harvested),
                wood_spent: u32::from(ledger.wood.used),
                ..EconomyStats::default()
            },
            priorities: SettlementPriorities::balanced(),
            famine_ticks: 0,
            prosperity_ticks: 0,
            growth_cooldown: 0,
            road_center: Some(tent_id),
            legacy_source: true,
            legacy_houses: houses,
        };
        let roles = [
            Occupation::Leader, Occupation::Forager, Occupation::Woodcutter,
            Occupation::Builder, Occupation::Farmer, Occupation::Miner,
            Occupation::Trader, Occupation::Guard,
        ];
        let mut first_id = None;
        for i in 0..usize::from(pop) {
            let cid = civ.allocate_inhabitant_id();
            if first_id.is_none() { first_id = Some(cid); }
            let traits = HeritableTraits::seeded(seed, cid);
            let mut citizen = Inhabitant::new(seed, cid, sid, roles[i % roles.len()], site.0, site.1, traits, false);
            citizen.home = Some(tent_id);
            civ.inhabitants.push(citizen);
        }
        let mut st_with_leader = state;
        st_with_leader.leader = first_id;
        civ.polities.push(PolityRecord::found(seed, pid, &st_with_leader, camp.tick_count()));
        civ.polis.insert_exact(st_with_leader);
        civ.chronicle.record(camp.tick_count(), EventKind::LegacyMigrated, Some(sid), None, None, u32::from(pop));
        civ.refresh_territory(&SingleRegionSurface::new(seed, region));
        civ
    }

    pub fn step(&mut self, surface: &dyn WorldSurfaceAccess) -> CivilizationTickReport {
        oikonomia::step_civilization(self, surface)
    }

    /// Strict conservation and integrity invariant check.
    pub fn validate(&self) -> bool {
        self.ledger.all_balanced()
            && self.inhabitants.iter().all(|c| {
                c.id.0 != 0
                    && self.polis.get(c.settlement_id).is_some()
                    && c.logos.validate()
                    && c.carry.amount <= 64
            })
            && self.buildings.iter().all(|b| {
                b.id.0 != 0 && self.polis.get(b.settlement_id).is_some()
            })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, codec::CodecError> {
        codec::encode_dmcv(self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, codec::CodecError> {
        codec::decode_dmcv(bytes)
    }

    /// Fast deterministic fingerprint for replay parity assertions.
    pub fn state_hash(&self) -> u64 {
        let Ok(bytes) = self.to_bytes() else { return 0; };
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for &b in &bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }
}
