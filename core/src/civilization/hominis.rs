//! HOMINIS — Persistent individual inhabitants with occupations, needs, traits,
//! social bonds, personal inventories, and bounded memory banks.

use super::ids::{BuildingId, FixedName, InhabitantId, SettlementId, splitmix64};
use super::polis::ResourceKind;

pub const MAX_SOCIAL_BONDS: usize = 4;
pub const MEMORY_SLOTS: usize = 6;
pub const MAX_CITIZEN_HEALTH: u8 = 100;
pub const MAX_CITIZEN_HUNGER: u8 = 100;
pub const MAX_CITIZEN_ENERGY: u8 = 100;
pub const MAX_CITIZEN_AGE_TICKS: u32 = 2_400;

/// All eleven meaningful civilization occupations.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Occupation {
    Farmer = 0,
    Forager = 1,
    Hunter = 2,
    Woodcutter = 3,
    Miner = 4,
    Builder = 5,
    Trader = 6,
    Healer = 7,
    Guard = 8,
    Leader = 9,
    Explorer = 10,
}

impl Occupation {
    pub const ALL: [Self; 11] = [
        Self::Farmer, Self::Forager, Self::Hunter, Self::Woodcutter, Self::Miner,
        Self::Builder, Self::Trader, Self::Healer, Self::Guard, Self::Leader, Self::Explorer,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Farmer),
            1 => Some(Self::Forager),
            2 => Some(Self::Hunter),
            3 => Some(Self::Woodcutter),
            4 => Some(Self::Miner),
            5 => Some(Self::Builder),
            6 => Some(Self::Trader),
            7 => Some(Self::Healer),
            8 => Some(Self::Guard),
            9 => Some(Self::Leader),
            10 => Some(Self::Explorer),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Farmer => b"FARMER",
            Self::Forager => b"FORAGER",
            Self::Hunter => b"HUNTER",
            Self::Woodcutter => b"WOODCUTTER",
            Self::Miner => b"MINER",
            Self::Builder => b"BUILDER",
            Self::Trader => b"TRADER",
            Self::Healer => b"HEALER",
            Self::Guard => b"GUARD",
            Self::Leader => b"LEADER",
            Self::Explorer => b"EXPLORER",
        }
    }

    pub fn short_label(self) -> &'static [u8] {
        match self {
            Self::Farmer => b"FRM",
            Self::Forager => b"FRG",
            Self::Hunter => b"HNT",
            Self::Woodcutter => b"WDC",
            Self::Miner => b"MNR",
            Self::Builder => b"BLD",
            Self::Trader => b"TRD",
            Self::Healer => b"HLR",
            Self::Guard => b"GRD",
            Self::Leader => b"LDR",
            Self::Explorer => b"EXP",
        }
    }

    pub fn carry_capacity(self, has_tools: bool) -> u16 {
        let base: u16 = match self {
            Self::Trader => 10,
            Self::Woodcutter | Self::Miner | Self::Farmer | Self::Forager => 6,
            Self::Builder => 8,
            Self::Hunter => 6,
            _ => 4,
        };
        if has_tools { base + 3 } else { base }
    }
}

/// Physical & behavioral traits inherited via bounded recombination on birth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeritableTraits {
    pub industriousness: i8,
    pub resilience: i8,
    pub caution: i8,
    pub sociability: i8,
    pub agility: i8,
    pub craft: i8,
    /// Visual differentiation parameters for procedural Aurelia clothing & silhouette.
    pub garment_hue: u8,
    pub accent_hue: u8,
    pub build_scale: u8, // 0 = compact, 1 = standard, 2 = tall/broad
    pub hair_tone: u8,   // 0..=3 palette index
}

impl HeritableTraits {
    pub fn seeded(seed: u64, id: InhabitantId) -> Self {
        let mut h = splitmix64(seed ^ id.0.wrapping_mul(0x94d0_49bb_1331_11eb) ^ 0x5452_4149_5453);
        let mut trait_byte = || {
            h = splitmix64(h);
            ((h & 0x7f) as i16 - 64) as i8
        };
        let t0 = trait_byte();
        let t1 = trait_byte();
        let t2 = trait_byte();
        let t3 = trait_byte();
        let t4 = trait_byte();
        let t5 = trait_byte();
        h = splitmix64(h);
        Self {
            industriousness: t0,
            resilience: t1,
            caution: t2,
            sociability: t3,
            agility: t4,
            craft: t5,
            garment_hue: (h & 0xff) as u8,
            accent_hue: ((h >> 8) & 0xff) as u8,
            build_scale: ((h >> 16) % 3) as u8,
            hair_tone: ((h >> 24) & 3) as u8,
        }
    }

    pub fn recombine(a: Self, b: Self, seed: u64, child_id: InhabitantId) -> Self {
        let mut h = splitmix64(seed ^ child_id.0.wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ 0x4845_5245);
        let mut blend = |x: i8, y: i8| -> i8 {
            h = splitmix64(h);
            let pick = if (h & 1) == 0 { i16::from(x) } else { i16::from(y) };
            let avg = (i16::from(x) + i16::from(y) + pick) / 3;
            let mutate = ((h >> 1) & 15) as i16 - 8;
            (avg + mutate).clamp(-64, 63) as i8
        };
        let ind = blend(a.industriousness, b.industriousness);
        let res = blend(a.resilience, b.resilience);
        let cau = blend(a.caution, b.caution);
        let soc = blend(a.sociability, b.sociability);
        let agi = blend(a.agility, b.agility);
        let crf = blend(a.craft, b.craft);
        h = splitmix64(h);
        Self {
            industriousness: ind,
            resilience: res,
            caution: cau,
            sociability: soc,
            agility: agi,
            craft: crf,
            garment_hue: if (h & 1) == 0 { a.garment_hue } else { b.garment_hue },
            accent_hue: if (h & 2) == 0 { a.accent_hue } else { b.accent_hue },
            build_scale: ((h >> 8) % 3) as u8,
            hair_tone: if (h & 4) == 0 { a.hair_tone } else { b.hair_tone },
        }
    }

    pub fn best_occupation(self) -> Occupation {
        let scores = [
            (Occupation::Builder, i16::from(self.industriousness) + i16::from(self.craft)),
            (Occupation::Woodcutter, i16::from(self.industriousness) + i16::from(self.resilience)),
            (Occupation::Miner, i16::from(self.resilience) * 2),
            (Occupation::Farmer, i16::from(self.industriousness) + i16::from(self.caution)),
            (Occupation::Forager, i16::from(self.agility) + i16::from(self.caution)),
            (Occupation::Hunter, i16::from(self.agility) - i16::from(self.caution)),
            (Occupation::Trader, i16::from(self.sociability) + i16::from(self.agility)),
            (Occupation::Healer, i16::from(self.sociability) + i16::from(self.caution)),
            (Occupation::Guard, i16::from(self.resilience) - i16::from(self.caution)),
            (Occupation::Explorer, i16::from(self.agility) * 2 - i16::from(self.caution)),
        ];
        scores
            .into_iter()
            .max_by_key(|&(_, s)| s)
            .map(|(occ, _)| occ)
            .unwrap_or(Occupation::Forager)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarryBag {
    pub kind: Option<ResourceKind>,
    pub amount: u16,
}

impl CarryBag {
    pub fn is_empty(self) -> bool { self.kind.is_none() || self.amount == 0 }
    pub fn clear(&mut self) { self.kind = None; self.amount = 0; }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BondKind {
    Kin = 0,
    Partner = 1,
    Workmate = 2,
    Rival = 3,
}

impl BondKind {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Kin),
            1 => Some(Self::Partner),
            2 => Some(Self::Workmate),
            3 => Some(Self::Rival),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocialBond {
    pub target: InhabitantId,
    pub kind: BondKind,
    pub affinity: i8,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryBank {
    FoodSource = 0,
    ResourceSite = 1,
    HazardTile = 2,
    ShelterSite = 3,
    TradeRoute = 4,
    SignificantEvent = 5,
}

impl MemoryBank {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::FoodSource),
            1 => Some(Self::ResourceSite),
            2 => Some(Self::HazardTile),
            3 => Some(Self::ShelterSite),
            4 => Some(Self::TradeRoute),
            5 => Some(Self::SignificantEvent),
            _ => None,
        }
    }
}

/// Bounded typed memory record aligned with MNEMOSYNE's 6-bank architecture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryEntry {
    pub present: bool,
    pub x: u16,
    pub y: u16,
    pub valence: i8,
    pub tick: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CitizenMemoryBank {
    pub slots: [MemoryEntry; MEMORY_SLOTS],
}

impl CitizenMemoryBank {
    pub fn remember(&mut self, bank: MemoryBank, x: u16, y: u16, valence: i8, tick: u64) {
        self.slots[bank as usize] = MemoryEntry { present: true, x, y, valence, tick };
    }

    pub fn get(&self, bank: MemoryBank) -> Option<MemoryEntry> {
        let entry = self.slots[bank as usize];
        entry.present.then_some(entry)
    }

    pub fn clear(&mut self, bank: MemoryBank) {
        self.slots[bank as usize] = MemoryEntry::default();
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CitizenAnimState {
    #[default]
    Idle = 0,
    Walk = 1,
    Harvest = 2,
    Carry = 3,
    Construct = 4,
    EatRest = 5,
    Mine = 6,
    Farm = 7,
    GuardTrade = 8,
}

impl CitizenAnimState {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Idle),
            1 => Some(Self::Walk),
            2 => Some(Self::Harvest),
            3 => Some(Self::Carry),
            4 => Some(Self::Construct),
            5 => Some(Self::EatRest),
            6 => Some(Self::Mine),
            7 => Some(Self::Farm),
            8 => Some(Self::GuardTrade),
            _ => None,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionGoal {
    #[default]
    Idle = 0,
    HarvestFood = 1,
    HarvestWood = 2,
    HarvestStone = 3,
    HarvestOre = 4,
    ReturnCargo = 5,
    Construct = 6,
    FarmWork = 7,
    Hunt = 8,
    TradeOutbound = 9,
    TradeReturn = 10,
    Heal = 11,
    GuardPatrol = 12,
    Explore = 13,
    SeekShelter = 14,
    FleeHazard = 15,
    Rest = 16,
    Eat = 17,
    Relocate = 18,
}

impl ActionGoal {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Idle),
            1 => Some(Self::HarvestFood),
            2 => Some(Self::HarvestWood),
            3 => Some(Self::HarvestStone),
            4 => Some(Self::HarvestOre),
            5 => Some(Self::ReturnCargo),
            6 => Some(Self::Construct),
            7 => Some(Self::FarmWork),
            8 => Some(Self::Hunt),
            9 => Some(Self::TradeOutbound),
            10 => Some(Self::TradeReturn),
            11 => Some(Self::Heal),
            12 => Some(Self::GuardPatrol),
            13 => Some(Self::Explore),
            14 => Some(Self::SeekShelter),
            15 => Some(Self::FleeHazard),
            16 => Some(Self::Rest),
            17 => Some(Self::Eat),
            18 => Some(Self::Relocate),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Idle => b"IDLE",
            Self::HarvestFood => b"FORAGE",
            Self::HarvestWood => b"CHOPPING",
            Self::HarvestStone => b"QUARRYING",
            Self::HarvestOre => b"MINING",
            Self::ReturnCargo => b"DELIVERING",
            Self::Construct => b"BUILDING",
            Self::FarmWork => b"FARMING",
            Self::Hunt => b"HUNTING",
            Self::TradeOutbound => b"TRADING",
            Self::TradeReturn => b"CARAVAN",
            Self::Heal => b"HEALING",
            Self::GuardPatrol => b"GUARDING",
            Self::Explore => b"EXPLORING",
            Self::SeekShelter => b"SHELTER",
            Self::FleeHazard => b"FLEEING",
            Self::Rest => b"RESTING",
            Self::Eat => b"EATING",
            Self::Relocate => b"MIGRATING",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inhabitant {
    pub id: InhabitantId,
    pub name: FixedName,
    pub settlement_id: SettlementId,
    pub occupation: Occupation,
    pub age_ticks: u32,
    pub x: u16,
    pub y: u16,
    pub facing_west: bool,
    pub health: u8,
    pub hunger: u8,
    pub energy: u8,
    pub traits: HeritableTraits,
    pub carry: CarryBag,
    pub home: Option<BuildingId>,
    pub workplace: Option<BuildingId>,
    pub target_tile: (u16, u16),
    pub target_building: Option<BuildingId>,
    pub target_settlement: Option<SettlementId>,
    pub goal: ActionGoal,
    pub anim: CitizenAnimState,
    pub work_ticks: u8,
    pub step_phase: u8,
    pub bonds: Vec<SocialBond>,
    pub memories: CitizenMemoryBank,
    pub logos: super::logos::LogosController,
    pub last_intent: super::logos::LogosIntent,
    pub used_neural_last_tick: bool,
    /// Optional return payload for outbound/inbound trade settlement pairing.
    pub trade_return_kind: Option<ResourceKind>,
}

impl Inhabitant {
    pub fn new(
        seed: u64,
        id: InhabitantId,
        settlement_id: SettlementId,
        occupation: Occupation,
        x: u16,
        y: u16,
        traits: HeritableTraits,
        neural_enabled: bool,
    ) -> Self {
        let alleles = super::logos::OutputAlleles::from_traits(traits);
        Self {
            id,
            name: super::ids::procedural_person_name(seed, id),
            settlement_id,
            occupation,
            age_ticks: 0,
            x,
            y,
            facing_west: false,
            health: MAX_CITIZEN_HEALTH,
            hunger: 10,
            energy: 92,
            traits,
            carry: CarryBag::default(),
            home: None,
            workplace: None,
            target_tile: (x, y),
            target_building: None,
            target_settlement: None,
            goal: ActionGoal::Idle,
            anim: CitizenAnimState::Idle,
            work_ticks: 0,
            step_phase: (id.0 % 4) as u8,
            bonds: Vec::new(),
            memories: CitizenMemoryBank::default(),
            logos: super::logos::LogosController::new(id, alleles, neural_enabled),
            last_intent: super::logos::LogosIntent::Work,
            used_neural_last_tick: false,
            trade_return_kind: None,
        }
    }

    pub fn add_bond(&mut self, target: InhabitantId, kind: BondKind, affinity: i8) {
        if target == self.id { return; }
        if let Some(existing) = self.bonds.iter_mut().find(|b| b.target == target) {
            existing.affinity = existing.affinity.saturating_add(affinity).clamp(-100, 100);
            if matches!(kind, BondKind::Kin | BondKind::Partner) {
                existing.kind = kind;
            }
            return;
        }
        if self.bonds.len() < MAX_SOCIAL_BONDS {
            self.bonds.push(SocialBond { target, kind, affinity });
        }
    }

    pub fn update_anim_from_goal(&mut self, moved: bool) {
        self.anim = match self.goal {
            ActionGoal::Idle => if moved { CitizenAnimState::Walk } else { CitizenAnimState::Idle },
            ActionGoal::ReturnCargo => CitizenAnimState::Carry,
            ActionGoal::Construct => if moved { CitizenAnimState::Carry } else { CitizenAnimState::Construct },
            ActionGoal::FarmWork => if moved { CitizenAnimState::Walk } else { CitizenAnimState::Farm },
            ActionGoal::HarvestStone | ActionGoal::HarvestOre => {
                if moved { CitizenAnimState::Walk } else { CitizenAnimState::Mine }
            }
            ActionGoal::HarvestFood | ActionGoal::HarvestWood | ActionGoal::Hunt => {
                if moved { CitizenAnimState::Walk } else { CitizenAnimState::Harvest }
            }
            ActionGoal::Eat | ActionGoal::Rest | ActionGoal::SeekShelter => CitizenAnimState::EatRest,
            ActionGoal::GuardPatrol | ActionGoal::TradeOutbound | ActionGoal::TradeReturn | ActionGoal::Heal => {
                if moved { CitizenAnimState::Walk } else { CitizenAnimState::GuardTrade }
            }
            ActionGoal::Explore | ActionGoal::FleeHazard | ActionGoal::Relocate => {
                if moved { CitizenAnimState::Walk } else { CitizenAnimState::Idle }
            }
        };
        if moved {
            self.step_phase = (self.step_phase + 1) % 4;
        }
    }
}
