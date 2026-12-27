//! MEMORIA — Bounded persistent chronicle of observable civilization history.

use super::ids::{ChronicleEventId, InhabitantId, SettlementId};

pub const MAX_EPOCH_EVENTS: usize = 128;
pub const MAX_RECENT_EVENTS: usize = 384;
pub const MAX_TOTAL_CHRONICLE_EVENTS: usize = MAX_EPOCH_EVENTS + MAX_RECENT_EVENTS;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    SettlementFounded = 1,
    SettlementReoccupied = 2,
    SettlementAbandoned = 3,
    LegacyMigrated = 4,
    PopulationMilestone = 5,
    Birth = 6,
    Death = 7,
    BuildingStarted = 8,
    BuildingCompleted = 9,
    BuildingDamaged = 10,
    BuildingAbandoned = 11,
    Famine = 12,
    Prosperity = 13,
    SupplyShortage = 14,
    ResourceDepletion = 15,
    Disaster = 16,
    EconomicRecovery = 17,
    TradeAgreementSigned = 18,
    TradeCompleted = 19,
    MutualAidDelivered = 20,
    AllianceFormed = 21,
    RivalryStarted = 22,
    TerritorialDispute = 23,
    ConflictStarted = 24,
    ConflictEnded = 25,
    PeaceTreatySigned = 26,
    Migration = 27,
    PolityRankChanged = 28,
    PolityFormed = 29,
    LeadershipChanged = 30,
}

impl EventKind {
    pub fn from_u8(v: u8) -> Option<Self> {
        use EventKind::*;
        Some(match v {
            1 => SettlementFounded, 2 => SettlementReoccupied, 3 => SettlementAbandoned,
            4 => LegacyMigrated, 5 => PopulationMilestone, 6 => Birth, 7 => Death,
            8 => BuildingStarted, 9 => BuildingCompleted, 10 => BuildingDamaged,
            11 => BuildingAbandoned, 12 => Famine, 13 => Prosperity, 14 => SupplyShortage,
            15 => ResourceDepletion, 16 => Disaster, 17 => EconomicRecovery,
            18 => TradeAgreementSigned, 19 => TradeCompleted, 20 => MutualAidDelivered,
            21 => AllianceFormed, 22 => RivalryStarted, 23 => TerritorialDispute,
            24 => ConflictStarted, 25 => ConflictEnded, 26 => PeaceTreatySigned,
            27 => Migration, 28 => PolityRankChanged, 29 => PolityFormed,
            30 => LeadershipChanged,
            _ => return None,
        })
    }

    /// Epoch milestones are preserved in the permanent chronicle partition.
    pub fn is_epoch(self) -> bool {
        use EventKind::*;
        matches!(
            self,
            SettlementFounded | SettlementReoccupied | SettlementAbandoned | LegacyMigrated
                | PopulationMilestone | TradeAgreementSigned | AllianceFormed
                | ConflictStarted | PeaceTreatySigned | PolityRankChanged | PolityFormed
        )
    }

    pub fn label(self) -> &'static [u8] {
        use EventKind::*;
        match self {
            SettlementFounded => b"FOUNDED",
            SettlementReoccupied => b"REOPENED",
            SettlementAbandoned => b"ABANDONED",
            LegacyMigrated => b"MIGRATED V2",
            PopulationMilestone => b"MILESTONE",
            Birth => b"BIRTH",
            Death => b"DEATH",
            BuildingStarted => b"SITE PLAN",
            BuildingCompleted => b"BUILT",
            BuildingDamaged => b"DAMAGED",
            BuildingAbandoned => b"RUINED",
            Famine => b"FAMINE",
            Prosperity => b"PROSPERITY",
            SupplyShortage => b"SHORTAGE",
            ResourceDepletion => b"DEPLETED",
            Disaster => b"DISASTER",
            EconomicRecovery => b"RECOVERY",
            TradeAgreementSigned => b"TRADE PACT",
            TradeCompleted => b"CARAVAN",
            MutualAidDelivered => b"AID SENT",
            AllianceFormed => b"ALLIANCE",
            RivalryStarted => b"RIVALRY",
            TerritorialDispute => b"DISPUTE",
            ConflictStarted => b"CONFLICT",
            ConflictEnded => b"SKIRMISH",
            PeaceTreatySigned => b"PEACE",
            Migration => b"MIGRATION",
            PolityRankChanged => b"RANK UP",
            PolityFormed => b"POLITY",
            LeadershipChanged => b"NEW LEADER",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoricalEvent {
    pub id: ChronicleEventId,
    pub tick: u64,
    pub kind: EventKind,
    pub primary_settlement: Option<SettlementId>,
    pub secondary_settlement: Option<SettlementId>,
    pub inhabitant: Option<InhabitantId>,
    pub value: u32,
}

/// Bounded dual-tier world chronicle:
/// - `epoch`: up to `MAX_EPOCH_EVENTS` permanent foundational milestones.
/// - `recent`: rolling ring of up to `MAX_RECENT_EVENTS` operational events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoriaChronicle {
    next_id: u64,
    epoch: Vec<HistoricalEvent>,
    recent: Vec<HistoricalEvent>,
}

impl Default for MemoriaChronicle {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoriaChronicle {
    pub fn new() -> Self {
        Self { next_id: 1, epoch: Vec::new(), recent: Vec::new() }
    }

    pub fn next_id(&self) -> u64 { self.next_id }
    pub fn epoch_events(&self) -> &[HistoricalEvent] { &self.epoch }
    pub fn recent_events(&self) -> &[HistoricalEvent] { &self.recent }
    pub fn total_len(&self) -> usize { self.epoch.len() + self.recent.len() }

    pub fn from_parts(
        next_id: u64,
        epoch: Vec<HistoricalEvent>,
        recent: Vec<HistoricalEvent>,
    ) -> Option<Self> {
        if next_id == 0 || epoch.len() > MAX_EPOCH_EVENTS || recent.len() > MAX_RECENT_EVENTS {
            return None;
        }
        if epoch.iter().chain(recent.iter()).any(|e| e.id.0 == 0 || e.id.0 >= next_id) {
            return None;
        }
        Some(Self { next_id, epoch, recent })
    }

    pub fn record(
        &mut self,
        tick: u64,
        kind: EventKind,
        primary_settlement: Option<SettlementId>,
        secondary_settlement: Option<SettlementId>,
        inhabitant: Option<InhabitantId>,
        value: u32,
    ) -> Option<ChronicleEventId> {
        let id = ChronicleEventId(self.next_id);
        self.next_id = self.next_id.checked_add(1)?;
        let event = HistoricalEvent {
            id, tick, kind, primary_settlement, secondary_settlement, inhabitant, value,
        };
        if kind.is_epoch() && self.epoch.len() < MAX_EPOCH_EVENTS {
            self.epoch.push(event);
        }
        if self.recent.len() == MAX_RECENT_EVENTS {
            self.recent.remove(0);
        }
        self.recent.push(event);
        Some(id)
    }

    /// Most recent events for a specific settlement (newest first).
    pub fn for_settlement(&self, sid: SettlementId, limit: usize) -> Vec<HistoricalEvent> {
        self.recent
            .iter()
            .rev()
            .filter(|e| e.primary_settlement == Some(sid) || e.secondary_settlement == Some(sid))
            .take(limit)
            .copied()
            .collect()
    }
}
