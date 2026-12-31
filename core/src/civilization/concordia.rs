//! CONCORDIA — Inter-settlement diplomacy, trade agreements, mutual assistance,
//! migration, rivalries, territorial disputes, causal conflict, and peace treaties.

use std::collections::BTreeMap;

use super::{ids::SettlementId, memoria::{EventKind, HistoricalEvent}};

/// HistoricalEvent::value stores physical border pressure in the low 16
/// bits; this flag distinguishes a negotiated accord from an exhausted war.
pub const NEGOTIATED_ACCORD_FLAG: u32 = 1 << 31;

pub fn is_negotiated_accord(event: &HistoricalEvent) -> bool {
    event.kind == EventKind::PeaceTreatySigned && event.value & NEGOTIATED_ACCORD_FLAG != 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TreatyKind {
    #[default]
    Neutral,
    TradeAgreement,
    MutualAssistance,
    Alliance,
    Rivalry,
    TerritorialDispute,
    Conflict,
    PeaceTreaty { until_tick: u64 },
}

impl TreatyKind {
    pub fn code(self) -> u8 {
        match self {
            Self::Neutral => 0,
            Self::TradeAgreement => 1,
            Self::MutualAssistance => 2,
            Self::Alliance => 3,
            Self::Rivalry => 4,
            Self::TerritorialDispute => 5,
            Self::Conflict => 6,
            Self::PeaceTreaty { .. } => 7,
        }
    }

    pub fn until_tick(self) -> u64 {
        match self {
            Self::PeaceTreaty { until_tick } => until_tick,
            _ => 0,
        }
    }

    pub fn from_raw(code: u8, until_tick: u64) -> Option<Self> {
        match code {
            0 => Some(Self::Neutral),
            1 => Some(Self::TradeAgreement),
            2 => Some(Self::MutualAssistance),
            3 => Some(Self::Alliance),
            4 => Some(Self::Rivalry),
            5 => Some(Self::TerritorialDispute),
            6 => Some(Self::Conflict),
            7 => Some(Self::PeaceTreaty { until_tick }),
            _ => None,
        }
    }

    pub fn is_peaceful(self) -> bool {
        matches!(
            self,
            Self::TradeAgreement | Self::MutualAssistance | Self::Alliance | Self::PeaceTreaty { .. }
        )
    }

    pub fn is_hostile(self) -> bool {
        matches!(self, Self::Rivalry | Self::TerritorialDispute | Self::Conflict)
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Neutral => b"NEUTRAL",
            Self::TradeAgreement => b"TRADE",
            Self::MutualAssistance => b"AID PACT",
            Self::Alliance => b"ALLIED",
            Self::Rivalry => b"RIVALRY",
            Self::TerritorialDispute => b"DISPUTE",
            Self::Conflict => b"WAR",
            Self::PeaceTreaty { .. } => b"PEACE",
        }
    }
}

/// Ordered pair `(a < b)` tracking trust, border friction, trade volume, and active treaty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiplomaticPair {
    pub a: SettlementId,
    pub b: SettlementId,
    pub trust: i16,           // -100..=100
    pub border_pressure: u16, // touching territory tiles count
    pub trade_volume: u32,
    pub conflict_ticks: u16,
    pub treaty: TreatyKind,
}

impl DiplomaticPair {
    pub fn ordered(x: SettlementId, y: SettlementId) -> (SettlementId, SettlementId) {
        if x <= y { (x, y) } else { (y, x) }
    }

    pub fn new(x: SettlementId, y: SettlementId) -> Self {
        let (a, b) = Self::ordered(x, y);
        Self {
            a,
            b,
            trust: 5,
            border_pressure: 0,
            trade_volume: 0,
            conflict_ticks: 0,
            treaty: TreatyKind::Neutral,
        }
    }

    pub fn involves(&self, id: SettlementId) -> bool {
        self.a == id || self.b == id
    }

    pub fn other(&self, id: SettlementId) -> Option<SettlementId> {
        if self.a == id { Some(self.b) }
        else if self.b == id { Some(self.a) }
        else { None }
    }

    pub fn adjust_trust(&mut self, delta: i16) {
        self.trust = self.trust.saturating_add(delta).clamp(-100, 100);
    }
}

/// Deterministic diplomatic relation table keyed by ordered `(SettlementId, SettlementId)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiplomacyTable {
    pairs: BTreeMap<(SettlementId, SettlementId), DiplomaticPair>,
}

impl DiplomacyTable {
    pub fn new() -> Self { Self { pairs: BTreeMap::new() } }
    pub fn len(&self) -> usize { self.pairs.len() }
    pub fn is_empty(&self) -> bool { self.pairs.is_empty() }
    pub fn iter(&self) -> impl Iterator<Item = &DiplomaticPair> { self.pairs.values() }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut DiplomaticPair> { self.pairs.values_mut() }

    pub fn get(&self, x: SettlementId, y: SettlementId) -> Option<&DiplomaticPair> {
        self.pairs.get(&DiplomaticPair::ordered(x, y))
    }

    pub fn get_mut(&mut self, x: SettlementId, y: SettlementId) -> Option<&mut DiplomaticPair> {
        self.pairs.get_mut(&DiplomaticPair::ordered(x, y))
    }

    pub fn ensure(&mut self, x: SettlementId, y: SettlementId) -> &mut DiplomaticPair {
        let key = DiplomaticPair::ordered(x, y);
        self.pairs.entry(key).or_insert_with(|| DiplomaticPair::new(key.0, key.1))
    }

    pub fn insert_exact(&mut self, pair: DiplomaticPair) -> bool {
        if pair.a >= pair.b { return false; }
        self.pairs.insert((pair.a, pair.b), pair);
        true
    }

    pub fn for_settlement(&self, sid: SettlementId) -> Vec<DiplomaticPair> {
        self.pairs.values().filter(|p| p.involves(sid)).copied().collect()
    }

    pub fn allied_count(&self, sid: SettlementId) -> usize {
        self.pairs
            .values()
            .filter(|p| p.involves(sid) && p.treaty == TreatyKind::Alliance)
            .count()
    }

    pub fn are_hostile(&self, x: SettlementId, y: SettlementId) -> bool {
        self.get(x, y).is_some_and(|p| p.treaty == TreatyKind::Conflict)
    }

    pub fn are_trade_partners(&self, x: SettlementId, y: SettlementId) -> bool {
        self.get(x, y).is_some_and(|p| p.treaty.is_peaceful())
    }
}
