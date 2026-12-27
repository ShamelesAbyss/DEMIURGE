//! IMPERIUM — Territorial claims, influence propagation, and political organizations.

use std::collections::BTreeMap;

use super::architekton::BuildingRecord;
use super::ids::{FixedName, InhabitantId, PolityId, SettlementId, procedural_polity_name};
use super::polis::{BannerHeraldry, SettlementState, SettlementTier};
use super::surface_access::WorldSurfaceAccess;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolityRank {
    #[default]
    Camp = 0,
    Village = 1,
    TribalCommunity = 2,
    CityState = 3,
    Kingdom = 4,
    RegionalAlliance = 5,
    Confederation = 6,
    Empire = 7,
}

impl PolityRank {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Camp),
            1 => Some(Self::Village),
            2 => Some(Self::TribalCommunity),
            3 => Some(Self::CityState),
            4 => Some(Self::Kingdom),
            5 => Some(Self::RegionalAlliance),
            6 => Some(Self::Confederation),
            7 => Some(Self::Empire),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Camp => b"CAMP",
            Self::Village => b"VILLAGE",
            Self::TribalCommunity => b"TRIBE",
            Self::CityState => b"CITY-STATE",
            Self::Kingdom => b"KINGDOM",
            Self::RegionalAlliance => b"ALLIANCE",
            Self::Confederation => b"CONFED",
            Self::Empire => b"EMPIRE",
        }
    }

    pub fn compute(members: usize, total_pop: u32, max_tier: SettlementTier, allied_count: usize) -> Self {
        match (members, total_pop, max_tier, allied_count) {
            (m, p, _, _) if m >= 5 && p >= 80 => Self::Empire,
            (m, p, _, a) if m >= 4 && (p >= 48 || a >= 2) => Self::Confederation,
            (_, _, _, a) if a >= 2 => Self::RegionalAlliance,
            (m, p, _, _) if m >= 3 && p >= 28 => Self::Kingdom,
            (_, p, t, _) if p >= 18 || t >= SettlementTier::Town => Self::CityState,
            (m, p, _, _) if m >= 2 || p >= 12 => Self::TribalCommunity,
            (_, p, t, _) if p >= 6 || t >= SettlementTier::Hamlet => Self::Village,
            _ => Self::Camp,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolityRecord {
    pub id: PolityId,
    pub name: FixedName,
    pub rank: PolityRank,
    pub capital: SettlementId,
    pub members: Vec<SettlementId>,
    pub leader: Option<InhabitantId>,
    pub heraldry: BannerHeraldry,
    pub founded_tick: u64,
}

impl PolityRecord {
    pub fn found(
        seed: u64,
        id: PolityId,
        capital: &SettlementState,
        tick: u64,
    ) -> Self {
        Self {
            id,
            name: procedural_polity_name(seed, id),
            rank: PolityRank::Camp,
            capital: capital.id,
            members: vec![capital.id],
            leader: capital.leader,
            heraldry: capital.heraldry,
            founded_tick: tick,
        }
    }
}

/// Persistent spatial ownership claim on a loaded tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerritoryClaim {
    pub owner: SettlementId,
    pub strength: u8,
}

/// Derived territory map recomputed strictly from authoritative loaded settlements
/// and operational civic/defensive buildings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerritoryMap {
    claims: BTreeMap<(u16, u16), TerritoryClaim>,
}

impl TerritoryMap {
    pub fn new() -> Self { Self { claims: BTreeMap::new() } }
    pub fn len(&self) -> usize { self.claims.len() }
    pub fn is_empty(&self) -> bool { self.claims.is_empty() }
    pub fn owner_at(&self, x: u16, y: u16) -> Option<SettlementId> {
        self.claims.get(&(x, y)).map(|c| c.owner)
    }
    pub fn claim_at(&self, x: u16, y: u16) -> Option<TerritoryClaim> {
        self.claims.get(&(x, y)).copied()
    }
    pub fn iter(&self) -> impl Iterator<Item = (&(u16, u16), &TerritoryClaim)> {
        self.claims.iter()
    }

    pub fn tile_count_for(&self, sid: SettlementId) -> usize {
        self.claims.values().filter(|c| c.owner == sid).count()
    }

    pub fn is_border_tile(&self, x: u16, y: u16) -> bool {
        let Some(owner) = self.owner_at(x, y) else { return false; };
        [
            x.checked_sub(1).map(|nx| (nx, y)),
            x.checked_add(1).map(|nx| (nx, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            y.checked_add(1).map(|ny| (x, ny)),
        ]
        .into_iter()
        .flatten()
        .any(|(nx, ny)| self.owner_at(nx, ny) != Some(owner))
    }

    /// Recompute territorial influence across loaded regions. Unloaded tiles
    /// are never claimed.
    pub fn recompute<'a>(
        &mut self,
        surface: &dyn WorldSurfaceAccess,
        settlements: impl Iterator<Item = &'a SettlementState>,
        buildings: &[BuildingRecord],
    ) {
        self.claims.clear();
        for s in settlements {
            let base_r = s.influence_radius.max(s.base_influence());
            Self::stamp_influence(&mut self.claims, surface, s.id, s.site, base_r, 100);
            for b in buildings.iter().filter(|b| b.settlement_id == s.id && b.stage.is_operational()) {
                let bonus = b.kind.influence_bonus();
                if bonus > 0 {
                    Self::stamp_influence(&mut self.claims, surface, s.id, (b.x, b.y), bonus, 80);
                }
            }
        }
    }

    fn stamp_influence(
        claims: &mut BTreeMap<(u16, u16), TerritoryClaim>,
        surface: &dyn WorldSurfaceAccess,
        owner: SettlementId,
        center: (u16, u16),
        radius: u16,
        peak: u8,
    ) {
        for dy in -(radius as i32)..=(radius as i32) {
            for dx in -(radius as i32)..=(radius as i32) {
                let dist = dx.unsigned_abs() + dy.unsigned_abs();
                if dist > u32::from(radius) { continue; }
                let Some(tx) = center.0.checked_add_signed(dx as i16) else { continue; };
                let Some(ty) = center.1.checked_add_signed(dy as i16) else { continue; };
                if !surface.is_loaded(tx, ty) { continue; }
                let drop = (dist * u32::from(peak) / (u32::from(radius) + 1)) as u8;
                let strength = peak.saturating_sub(drop).max(1);
                match claims.get(&(tx, ty)) {
                    Some(prev) if prev.strength > strength => {}
                    Some(prev) if prev.strength == strength && prev.owner.0 < owner.0 => {}
                    _ => { claims.insert((tx, ty), TerritoryClaim { owner, strength }); }
                }
            }
        }
    }

    /// Detects pairs of distinct settlements whose claims touch directly.
    pub fn contested_borders(&self) -> Vec<(SettlementId, SettlementId, u16)> {
        let mut counts: BTreeMap<(SettlementId, SettlementId), u16> = BTreeMap::new();
        for (&(x, y), &claim) in &self.claims {
            for (nx, ny) in [
                x.checked_add(1).map(|nx| (nx, y)),
                y.checked_add(1).map(|ny| (x, ny)),
            ]
            .into_iter()
            .flatten()
            {
                if let Some(other) = self.claims.get(&(nx, ny)) {
                    if other.owner != claim.owner {
                        let key = if claim.owner < other.owner {
                            (claim.owner, other.owner)
                        } else {
                            (other.owner, claim.owner)
                        };
                        let entry = counts.entry(key).or_insert(0);
                        *entry = entry.saturating_add(1);
                    }
                }
            }
        }
        counts.into_iter().map(|((a, b), c)| (a, b, c)).collect()
    }
}
