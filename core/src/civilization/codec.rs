//! DMCV v1 — Complete, exact, CRC-32 checksummed binary codec for `CivilizationState`,
//! including full `LogosController` recurrent & learned state so neural continuation
//! across save + cold restore is bit-for-bit identical.

use crate::terrain_edits::terrain_edit_snapshot::crc32;

use super::architekton::{BuildingKind, BuildingRecord, BuildingStage};
use super::concordia::{DiplomaticPair, TreatyKind};
use super::hominis::{
    ActionGoal, BondKind, CitizenAnimState, CitizenMemoryBank, HeritableTraits, Inhabitant,
    MAX_SOCIAL_BONDS, MEMORY_SLOTS, MemoryEntry, Occupation, SocialBond,
};
use super::ids::{
    BuildingId, ChronicleEventId, FixedName, InhabitantId, MAX_NAME_BYTES, PolityId, SettlementId,
};
use super::imperium::{PolityRank, PolityRecord};
use super::logos::{
    LOGOS_FEATURES, LOGOS_HIDDEN, LOGOS_OUTPUTS, LogosController, LogosIntent, OutputAlleles,
};
use super::memoria::{EventKind, HistoricalEvent, MAX_EPOCH_EVENTS, MAX_RECENT_EVENTS, MemoriaChronicle};
use super::polis::{
    BannerHeraldry, EconomyStats, EnvironmentalRisk, ResourceInventory, ResourceKind,
    SettlementPriorities, SettlementState, SettlementStatus, SettlementTier, TileStock,
};
use super::CivilizationState;

pub const DMCV_MAGIC: &[u8; 4] = b"DMCV";
pub const DMCV_VERSION: u16 = 1;
pub const MAX_DMCV_BYTES: usize = 460_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    Envelope,
    Version,
    Integrity,
    InvalidState,
    TooLarge,
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) { self.0.push(v); }
    fn i8(&mut self, v: i8) { self.0.push(v as u8); }
    fn bool(&mut self, v: bool) { self.0.push(u8::from(v)); }
    fn u16(&mut self, v: u16) { self.0.extend_from_slice(&v.to_le_bytes()); }
    fn i16(&mut self, v: i16) { self.0.extend_from_slice(&v.to_le_bytes()); }
    fn u32(&mut self, v: u32) { self.0.extend_from_slice(&v.to_le_bytes()); }
    fn u64(&mut self, v: u64) { self.0.extend_from_slice(&v.to_le_bytes()); }
    fn bytes(&mut self, b: &[u8]) { self.0.extend_from_slice(b); }
    fn name(&mut self, n: &FixedName) {
        self.u8(n.len() as u8);
        self.bytes(&n.raw_bytes());
    }
    fn opt_u32(&mut self, v: Option<u32>) {
        match v {
            Some(x) => { self.bool(true); self.u32(x); }
            None => { self.bool(false); self.u32(0); }
        }
    }
    fn opt_u64(&mut self, v: Option<u64>) {
        match v {
            Some(x) => { self.bool(true); self.u64(x); }
            None => { self.bool(false); self.u64(0); }
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], CodecError> {
        let end = self.pos.checked_add(n).ok_or(CodecError::Envelope)?;
        if end > self.data.len() { return Err(CodecError::Envelope); }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }
    fn u8(&mut self) -> Result<u8, CodecError> { Ok(self.take(1)?[0]) }
    fn i8(&mut self) -> Result<i8, CodecError> { Ok(self.u8()? as i8) }
    fn bool(&mut self) -> Result<bool, CodecError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(CodecError::InvalidState),
        }
    }
    fn u16(&mut self) -> Result<u16, CodecError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i16(&mut self) -> Result<i16, CodecError> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, CodecError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, CodecError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn name(&mut self) -> Result<FixedName, CodecError> {
        let len = self.u8()?;
        let raw: [u8; MAX_NAME_BYTES] = self.take(MAX_NAME_BYTES)?.try_into().unwrap();
        FixedName::from_raw(raw, len).ok_or(CodecError::InvalidState)
    }
    fn opt_u32(&mut self) -> Result<Option<u32>, CodecError> {
        let present = self.bool()?;
        let v = self.u32()?;
        Ok(present.then_some(v))
    }
    fn opt_u64(&mut self) -> Result<Option<u64>, CodecError> {
        let present = self.bool()?;
        let v = self.u64()?;
        Ok(present.then_some(v))
    }
}

pub fn encode_dmcv(civ: &CivilizationState) -> Result<Vec<u8>, CodecError> {
    let mut w = Writer(Vec::with_capacity(4096));
    w.bytes(DMCV_MAGIC);
    w.u16(DMCV_VERSION);
    w.u16(u16::from(civ.neural_enabled));
    w.u64(civ.seed);
    w.u64(civ.tick);
    w.u32(civ.polis.next_id());
    w.u64(civ.next_inhabitant_id);
    w.u32(civ.next_building_id);
    w.u32(civ.next_polity_id);

    // Settlements
    w.u32(civ.polis.len() as u32);
    for s in civ.polis.iter() {
        w.u32(s.id.0);
        w.name(&s.name);
        w.u64(s.founded_tick);
        w.u16(s.site.0);
        w.u16(s.site.1);
        w.opt_u32(s.polity_id.map(|p| p.0));
        w.opt_u64(s.leader.map(|l| l.0));
        w.u8(s.status.code());
        w.u64(s.status.abandoned_tick());
        w.u8(s.tier as u8);
        w.bytes(&s.heraldry.primary_rgb);
        w.bytes(&s.heraldry.secondary_rgb);
        w.u8(s.heraldry.emblem);
        w.u8(s.heraldry.trim);
        w.u8(s.heraldry.material_style);
        for k in ResourceKind::ALL { w.u32(s.inventory.get(k)); }
        w.u16(s.housing_capacity);
        w.u32(s.storage_capacity);
        w.u32(s.granary_capacity);
        w.u16(s.population_count);
        w.u16(s.influence_radius);
        w.bool(s.risk.site_flooded);
        w.bool(s.risk.site_burning);
        w.bool(s.risk.site_lava);
        w.bool(s.risk.adjacent_heat);
        w.bool(s.risk.flood_cut_routes);
        w.u8(s.risk.scarcity_score);
        w.u8(s.risk.predator_threat);
        let st = s.stats;
        for v in [
            st.food_produced, st.food_consumed, st.food_spoiled, st.wood_produced,
            st.wood_spent, st.stone_produced, st.stone_spent, st.ore_produced,
            st.tools_crafted, st.goods_crafted, st.trade_in, st.trade_out,
            st.births, st.deaths,
        ] { w.u32(v); }
        let pr = s.priorities;
        for v in [pr.food_weight, pr.wood_weight, pr.stone_weight, pr.build_weight, pr.trade_weight, pr.defense_weight] {
            w.u8(v);
        }
        w.u16(s.famine_ticks);
        w.u16(s.prosperity_ticks);
        w.u8(s.growth_cooldown);
        w.opt_u32(s.road_center.map(|b| b.0));
        w.bool(s.legacy_source);
        w.u8(s.legacy_houses);
    }

    // Tile resource ledger
    w.u32(civ.ledger.len() as u32);
    for (&(x, y), st) in civ.ledger.iter() {
        w.u16(x);
        w.u16(y);
        w.u16(st.food_initial);
        w.u16(st.food_harvested);
        w.u16(st.food_lost);
        w.u16(st.wood_initial);
        w.u16(st.wood_harvested);
        w.u16(st.wood_lost);
        w.u16(st.stone_initial);
        w.u16(st.stone_harvested);
        w.u16(st.ore_initial);
        w.u16(st.ore_harvested);
        w.u16(st.traffic_wear);
        w.bool(st.legacy_migrated);
    }

    // Buildings
    w.u32(civ.buildings.len() as u32);
    for b in &civ.buildings {
        w.u32(b.id.0);
        w.u32(b.settlement_id.0);
        w.u8(b.kind as u8);
        w.u16(b.x);
        w.u16(b.y);
        w.u8(b.stage as u8);
        w.u16(b.wood_delivered);
        w.u16(b.stone_delivered);
        w.u16(b.work_progress);
        w.u16(b.hp);
        w.u8(b.crop_growth);
    }

    // Inhabitants (including complete LogosController state)
    w.u32(civ.inhabitants.len() as u32);
    for c in &civ.inhabitants {
        w.u64(c.id.0);
        w.name(&c.name);
        w.u32(c.settlement_id.0);
        w.u8(c.occupation as u8);
        w.u32(c.age_ticks);
        w.u16(c.x);
        w.u16(c.y);
        w.bool(c.facing_west);
        w.u8(c.health);
        w.u8(c.hunger);
        w.u8(c.energy);
        w.i8(c.traits.industriousness);
        w.i8(c.traits.resilience);
        w.i8(c.traits.caution);
        w.i8(c.traits.sociability);
        w.i8(c.traits.agility);
        w.i8(c.traits.craft);
        w.u8(c.traits.garment_hue);
        w.u8(c.traits.accent_hue);
        w.u8(c.traits.build_scale);
        w.u8(c.traits.hair_tone);
        match c.carry.kind {
            Some(k) => { w.u8(k as u8 + 1); }
            None => { w.u8(0); }
        }
        w.u16(c.carry.amount);
        w.opt_u32(c.home.map(|b| b.0));
        w.opt_u32(c.workplace.map(|b| b.0));
        w.u16(c.target_tile.0);
        w.u16(c.target_tile.1);
        w.opt_u32(c.target_building.map(|b| b.0));
        w.opt_u32(c.target_settlement.map(|s| s.0));
        w.u8(c.goal as u8);
        w.u8(c.anim as u8);
        w.u8(c.work_ticks);
        w.u8(c.step_phase);
        w.u8(c.bonds.len() as u8);
        for bond in &c.bonds {
            w.u64(bond.target.0);
            w.u8(bond.kind as u8);
            w.i8(bond.affinity);
        }
        for slot in &c.memories.slots {
            w.bool(slot.present);
            w.u16(slot.x);
            w.u16(slot.y);
            w.i8(slot.valence);
            w.u64(slot.tick);
        }
        // Complete LogosController state (bit-exact continuation).
        let l = &c.logos;
        w.bool(l.enabled);
        w.u32(l.decisions);
        for &h in &l.hidden { w.i16(h); }
        for row in &l.delta {
            for &d in row { w.i16(d); }
        }
        for &a in &l.alleles.0 { w.i8(a); }
        match l.pending {
            Some(p) => w.u8(p as u8 + 1),
            None => w.u8(0),
        }
        w.u8(c.last_intent as u8);
        w.bool(c.used_neural_last_tick);
        match c.trade_return_kind {
            Some(k) => w.u8(k as u8 + 1),
            None => w.u8(0),
        }
    }

    // Polities
    w.u32(civ.polities.len() as u32);
    for p in &civ.polities {
        w.u32(p.id.0);
        w.name(&p.name);
        w.u8(p.rank as u8);
        w.u32(p.capital.0);
        w.u32(p.members.len() as u32);
        for m in &p.members { w.u32(m.0); }
        w.opt_u64(p.leader.map(|l| l.0));
        w.bytes(&p.heraldry.primary_rgb);
        w.bytes(&p.heraldry.secondary_rgb);
        w.u8(p.heraldry.emblem);
        w.u8(p.heraldry.trim);
        w.u8(p.heraldry.material_style);
        w.u64(p.founded_tick);
    }

    // Diplomacy
    w.u32(civ.diplomacy.len() as u32);
    for d in civ.diplomacy.iter() {
        w.u32(d.a.0);
        w.u32(d.b.0);
        w.i16(d.trust);
        w.u16(d.border_pressure);
        w.u32(d.trade_volume);
        w.u16(d.conflict_ticks);
        w.u8(d.treaty.code());
        w.u64(d.treaty.until_tick());
    }

    // Memoria chronicle
    w.u64(civ.chronicle.next_id());
    w.u16(civ.chronicle.epoch_events().len() as u16);
    for e in civ.chronicle.epoch_events() { write_event(&mut w, e); }
    w.u16(civ.chronicle.recent_events().len() as u16);
    for e in civ.chronicle.recent_events() { write_event(&mut w, e); }

    let crc = crc32(&w.0);
    w.u32(crc);
    if w.0.len() > MAX_DMCV_BYTES {
        return Err(CodecError::TooLarge);
    }
    Ok(w.0)
}

fn write_event(w: &mut Writer, e: &HistoricalEvent) {
    w.u64(e.id.0);
    w.u64(e.tick);
    w.u8(e.kind as u8);
    w.opt_u32(e.primary_settlement.map(|s| s.0));
    w.opt_u32(e.secondary_settlement.map(|s| s.0));
    w.opt_u64(e.inhabitant.map(|i| i.0));
    w.u32(e.value);
}

fn read_event(r: &mut Reader<'_>) -> Result<HistoricalEvent, CodecError> {
    let id = ChronicleEventId(r.u64()?);
    let tick = r.u64()?;
    let kind = EventKind::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
    let primary_settlement = r.opt_u32()?.map(SettlementId);
    let secondary_settlement = r.opt_u32()?.map(SettlementId);
    let inhabitant = r.opt_u64()?.map(InhabitantId);
    let value = r.u32()?;
    Ok(HistoricalEvent { id, tick, kind, primary_settlement, secondary_settlement, inhabitant, value })
}

pub fn decode_dmcv(bytes: &[u8]) -> Result<CivilizationState, CodecError> {
    if bytes.len() < 48 || bytes.len() > MAX_DMCV_BYTES || &bytes[..4] != DMCV_MAGIC {
        return Err(CodecError::Envelope);
    }
    let body_end = bytes.len() - 4;
    let stored_crc = u32::from_le_bytes(bytes[body_end..].try_into().unwrap());
    if crc32(&bytes[..body_end]) != stored_crc {
        return Err(CodecError::Integrity);
    }
    let mut r = Reader { data: &bytes[..body_end], pos: 4 };
    let version = r.u16()?;
    if version != DMCV_VERSION { return Err(CodecError::Version); }
    let flags = r.u16()?;
    if flags > 1 { return Err(CodecError::Envelope); }
    let seed = r.u64()?;
    let tick = r.u64()?;
    let next_settlement_id = r.u32()?;
    let next_inhabitant_id = r.u64()?;
    let next_building_id = r.u32()?;
    let next_polity_id = r.u32()?;
    if next_settlement_id == 0 || next_inhabitant_id == 0 || next_building_id == 0 || next_polity_id == 0 {
        return Err(CodecError::InvalidState);
    }

    let mut civ = CivilizationState::new(seed);
    civ.tick = tick;
    civ.neural_enabled = flags == 1;
    civ.polis.set_next_id(next_settlement_id);
    civ.next_inhabitant_id = next_inhabitant_id;
    civ.next_building_id = next_building_id;
    civ.next_polity_id = next_polity_id;

    let sc = r.u32()? as usize;
    if sc > super::polis::MAX_SETTLEMENTS_PER_WORLD { return Err(CodecError::InvalidState); }
    for _ in 0..sc {
        let id = SettlementId(r.u32()?);
        let name = r.name()?;
        let founded_tick = r.u64()?;
        let site = (r.u16()?, r.u16()?);
        let polity_id = r.opt_u32()?.map(PolityId);
        let leader = r.opt_u64()?.map(InhabitantId);
        let status = SettlementStatus::from_raw(r.u8()?, r.u64()?).ok_or(CodecError::InvalidState)?;
        let tier = SettlementTier::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let primary_rgb: [u8; 3] = r.take(3)?.try_into().unwrap();
        let secondary_rgb: [u8; 3] = r.take(3)?.try_into().unwrap();
        let heraldry = BannerHeraldry {
            primary_rgb, secondary_rgb, emblem: r.u8()?, trim: r.u8()?, material_style: r.u8()?,
        };
        let mut inventory = ResourceInventory::default();
        for k in ResourceKind::ALL { inventory.set(k, r.u32()?); }
        let housing_capacity = r.u16()?;
        let storage_capacity = r.u32()?;
        let granary_capacity = r.u32()?;
        let population_count = r.u16()?;
        let influence_radius = r.u16()?;
        let risk = EnvironmentalRisk {
            site_flooded: r.bool()?,
            site_burning: r.bool()?,
            site_lava: r.bool()?,
            adjacent_heat: r.bool()?,
            flood_cut_routes: r.bool()?,
            scarcity_score: r.u8()?,
            predator_threat: r.u8()?,
        };
        let stats = EconomyStats {
            food_produced: r.u32()?, food_consumed: r.u32()?, food_spoiled: r.u32()?,
            wood_produced: r.u32()?, wood_spent: r.u32()?, stone_produced: r.u32()?,
            stone_spent: r.u32()?, ore_produced: r.u32()?, tools_crafted: r.u32()?,
            goods_crafted: r.u32()?, trade_in: r.u32()?, trade_out: r.u32()?,
            births: r.u32()?, deaths: r.u32()?,
        };
        let priorities = SettlementPriorities {
            food_weight: r.u8()?, wood_weight: r.u8()?, stone_weight: r.u8()?,
            build_weight: r.u8()?, trade_weight: r.u8()?, defense_weight: r.u8()?,
        };
        let famine_ticks = r.u16()?;
        let prosperity_ticks = r.u16()?;
        let growth_cooldown = r.u8()?;
        let road_center = r.opt_u32()?.map(BuildingId);
        let legacy_source = r.bool()?;
        let legacy_houses = r.u8()?;
        if !civ.polis.insert_exact(SettlementState {
            id, name, founded_tick, site, polity_id, leader, status, tier, heraldry,
            inventory, housing_capacity, storage_capacity, granary_capacity,
            population_count, influence_radius, risk, stats, priorities,
            famine_ticks, prosperity_ticks, growth_cooldown, road_center,
            legacy_source, legacy_houses,
        }) {
            return Err(CodecError::InvalidState);
        }
    }
    // Preserve exact saved next_id even when IDs were skipped.
    civ.polis.set_next_id(next_settlement_id);

    let lc = r.u32()? as usize;
    if lc > 16_384 { return Err(CodecError::InvalidState); }
    for _ in 0..lc {
        let x = r.u16()?;
        let y = r.u16()?;
        let st = TileStock {
            food_initial: r.u16()?, food_harvested: r.u16()?, food_lost: r.u16()?,
            wood_initial: r.u16()?, wood_harvested: r.u16()?, wood_lost: r.u16()?,
            stone_initial: r.u16()?, stone_harvested: r.u16()?,
            ore_initial: r.u16()?, ore_harvested: r.u16()?,
            traffic_wear: r.u16()?,
            legacy_migrated: r.bool()?,
        };
        if !st.balanced() { return Err(CodecError::InvalidState); }
        civ.ledger.insert_exact(x, y, st);
    }

    let bc = r.u32()? as usize;
    if bc > super::architekton::MAX_BUILDINGS_PER_WORLD { return Err(CodecError::InvalidState); }
    for _ in 0..bc {
        let id = BuildingId(r.u32()?);
        let settlement_id = SettlementId(r.u32()?);
        let kind = BuildingKind::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let x = r.u16()?;
        let y = r.u16()?;
        let stage = BuildingStage::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let wood_delivered = r.u16()?;
        let stone_delivered = r.u16()?;
        let work_progress = r.u16()?;
        let hp = r.u16()?;
        let crop_growth = r.u8()?;
        if crop_growth > 3 || id.0 == 0 || id.0 >= next_building_id {
            return Err(CodecError::InvalidState);
        }
        civ.buildings.push(BuildingRecord {
            id, settlement_id, kind, x, y, stage, wood_delivered, stone_delivered,
            work_progress, hp, crop_growth,
        });
    }

    let ic = r.u32()? as usize;
    if ic > 12_000 { return Err(CodecError::InvalidState); }
    for _ in 0..ic {
        let id = InhabitantId(r.u64()?);
        if id.0 == 0 || id.0 >= next_inhabitant_id { return Err(CodecError::InvalidState); }
        let name = r.name()?;
        let settlement_id = SettlementId(r.u32()?);
        let occupation = Occupation::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let age_ticks = r.u32()?;
        let x = r.u16()?;
        let y = r.u16()?;
        let facing_west = r.bool()?;
        let health = r.u8()?;
        let hunger = r.u8()?;
        let energy = r.u8()?;
        let traits = HeritableTraits {
            industriousness: r.i8()?, resilience: r.i8()?, caution: r.i8()?,
            sociability: r.i8()?, agility: r.i8()?, craft: r.i8()?,
            garment_hue: r.u8()?, accent_hue: r.u8()?, build_scale: r.u8()?, hair_tone: r.u8()?,
        };
        let ck_raw = r.u8()?;
        let carry_kind = if ck_raw == 0 { None } else { Some(ResourceKind::from_u8(ck_raw - 1).ok_or(CodecError::InvalidState)?) };
        let carry_amount = r.u16()?;
        let home = r.opt_u32()?.map(BuildingId);
        let workplace = r.opt_u32()?.map(BuildingId);
        let target_tile = (r.u16()?, r.u16()?);
        let target_building = r.opt_u32()?.map(BuildingId);
        let target_settlement = r.opt_u32()?.map(SettlementId);
        let goal = ActionGoal::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let anim = CitizenAnimState::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let work_ticks = r.u8()?;
        let step_phase = r.u8()?;
        let bond_count = usize::from(r.u8()?);
        if bond_count > MAX_SOCIAL_BONDS { return Err(CodecError::InvalidState); }
        let mut bonds = Vec::with_capacity(bond_count);
        for _ in 0..bond_count {
            let target = InhabitantId(r.u64()?);
            let kind = BondKind::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
            let affinity = r.i8()?;
            bonds.push(SocialBond { target, kind, affinity });
        }
        let mut memories = CitizenMemoryBank::default();
        for slot in &mut memories.slots {
            *slot = MemoryEntry {
                present: r.bool()?, x: r.u16()?, y: r.u16()?, valence: r.i8()?, tick: r.u64()?,
            };
        }
        let enabled = r.bool()?;
        let decisions = r.u32()?;
        let hidden: [i16; LOGOS_HIDDEN] = core::array::from_fn(|_| 0);
        let mut h_buf = hidden;
        for slot in &mut h_buf { *slot = r.i16()?; }
        let mut d_buf = [[0i16; LOGOS_FEATURES]; LOGOS_OUTPUTS];
        for row in &mut d_buf {
            for cell in row { *cell = r.i16()?; }
        }
        let mut a_buf = [0i8; LOGOS_OUTPUTS];
        for cell in &mut a_buf { *cell = r.i8()?; }
        let pending_raw = r.u8()?;
        let pending = if pending_raw == 0 {
            None
        } else {
            Some(LogosIntent::from_u8(pending_raw - 1).ok_or(CodecError::InvalidState)?)
        };
        let logos = LogosController {
            agent_id: id, enabled, decisions, hidden: h_buf, delta: d_buf,
            alleles: OutputAlleles(a_buf), pending,
        };
        if !logos.validate() { return Err(CodecError::InvalidState); }
        let last_intent = LogosIntent::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let used_neural_last_tick = r.bool()?;
        let trk_raw = r.u8()?;
        let trade_return_kind = if trk_raw == 0 {
            None
        } else {
            Some(ResourceKind::from_u8(trk_raw - 1).ok_or(CodecError::InvalidState)?)
        };
        let _ = MEMORY_SLOTS;
        civ.inhabitants.push(Inhabitant {
            id, name, settlement_id, occupation, age_ticks, x, y, facing_west,
            health, hunger, energy, traits,
            carry: super::hominis::CarryBag { kind: carry_kind, amount: carry_amount },
            home, workplace, target_tile, target_building, target_settlement,
            goal, anim, work_ticks, step_phase, bonds, memories, logos,
            last_intent, used_neural_last_tick, trade_return_kind,
        });
    }

    let pc = r.u32()? as usize;
    if pc > super::polis::MAX_SETTLEMENTS_PER_WORLD { return Err(CodecError::InvalidState); }
    for _ in 0..pc {
        let id = PolityId(r.u32()?);
        let name = r.name()?;
        let rank = PolityRank::from_u8(r.u8()?).ok_or(CodecError::InvalidState)?;
        let capital = SettlementId(r.u32()?);
        let mc = r.u32()? as usize;
        if mc > super::polis::MAX_SETTLEMENTS_PER_WORLD { return Err(CodecError::InvalidState); }
        let mut members = Vec::with_capacity(mc);
        for _ in 0..mc { members.push(SettlementId(r.u32()?)); }
        let leader = r.opt_u64()?.map(InhabitantId);
        let primary_rgb: [u8; 3] = r.take(3)?.try_into().unwrap();
        let secondary_rgb: [u8; 3] = r.take(3)?.try_into().unwrap();
        let heraldry = BannerHeraldry {
            primary_rgb, secondary_rgb, emblem: r.u8()?, trim: r.u8()?, material_style: r.u8()?,
        };
        let founded_tick = r.u64()?;
        civ.polities.push(PolityRecord { id, name, rank, capital, members, leader, heraldry, founded_tick });
    }

    let dc = r.u32()? as usize;
    if dc > 2048 { return Err(CodecError::InvalidState); }
    for _ in 0..dc {
        let a = SettlementId(r.u32()?);
        let b = SettlementId(r.u32()?);
        let trust = r.i16()?;
        let border_pressure = r.u16()?;
        let trade_volume = r.u32()?;
        let conflict_ticks = r.u16()?;
        let treaty = TreatyKind::from_raw(r.u8()?, r.u64()?).ok_or(CodecError::InvalidState)?;
        if !civ.diplomacy.insert_exact(DiplomaticPair {
            a, b, trust, border_pressure, trade_volume, conflict_ticks, treaty,
        }) {
            return Err(CodecError::InvalidState);
        }
    }

    let next_ev = r.u64()?;
    let ec = usize::from(r.u16()?);
    if ec > MAX_EPOCH_EVENTS { return Err(CodecError::InvalidState); }
    let mut epoch = Vec::with_capacity(ec);
    for _ in 0..ec { epoch.push(read_event(&mut r)?); }
    let rc = usize::from(r.u16()?);
    if rc > MAX_RECENT_EVENTS { return Err(CodecError::InvalidState); }
    let mut recent = Vec::with_capacity(rc);
    for _ in 0..rc { recent.push(read_event(&mut r)?); }
    civ.chronicle = MemoriaChronicle::from_parts(next_ev, epoch, recent).ok_or(CodecError::InvalidState)?;

    if r.pos != r.data.len() {
        return Err(CodecError::Envelope);
    }
    Ok(civ)
}
