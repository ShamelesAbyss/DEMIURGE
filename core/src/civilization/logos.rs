//! LOGOS — Compact, deterministic Q8 Elman recurrent neural controller
//! coordinated with Aliyah's `ANTHROPOS` (`core/src/neural_fixture.rs`),
//! paired with a mandatory verified conventional decision fallback.
//!
//! Unlike AION v0.6.0's `GNS2` v1 codec (which omits recurrent state, learned
//! deltas, and custom config — see `docs/PANTHEON_AION_EVALUATION.md`),
//! `LogosController` is **fully serialized bit-for-bit** in `DMCV`/`DME4`
//! so save + cold restore produces exact continuation parity.

use super::hominis::HeritableTraits;
use super::ids::InhabitantId;

pub const LOGOS_Q: i16 = 256;
pub const LOGOS_DELTA_CAP: i16 = 128;
pub const LOGOS_REWARD_CAP: i16 = 32;
pub const LOGOS_SENSORS: usize = 8;
pub const LOGOS_HIDDEN: usize = 6;
pub const LOGOS_OUTPUTS: usize = 8;
pub const LOGOS_FEATURES: usize = LOGOS_HIDDEN + 1;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogosIntent {
    #[default]
    Work = 0,
    GatherFood = 1,
    GatherBuildMat = 2,
    Build = 3,
    Rest = 4,
    SeekShelter = 5,
    Flee = 6,
    TradeOrRelocate = 7,
}

impl LogosIntent {
    pub const ALL: [Self; LOGOS_OUTPUTS] = [
        Self::Work, Self::GatherFood, Self::GatherBuildMat, Self::Build,
        Self::Rest, Self::SeekShelter, Self::Flee, Self::TradeOrRelocate,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Work),
            1 => Some(Self::GatherFood),
            2 => Some(Self::GatherBuildMat),
            3 => Some(Self::Build),
            4 => Some(Self::Rest),
            5 => Some(Self::SeekShelter),
            6 => Some(Self::Flee),
            7 => Some(Self::TradeOrRelocate),
            _ => None,
        }
    }

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Work => b"WORK",
            Self::GatherFood => b"FOOD",
            Self::GatherBuildMat => b"MATS",
            Self::Build => b"BUILD",
            Self::Rest => b"REST",
            Self::SeekShelter => b"SHELTER",
            Self::Flee => b"FLEE",
            Self::TradeOrRelocate => b"TRAVEL",
        }
    }
}

/// Heritable output preference biases (aligned with `ANTHROPOS::OutputAllele` & `HEREDITAS`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutputAlleles(pub [i8; LOGOS_OUTPUTS]);

impl OutputAlleles {
    pub fn from_traits(t: HeritableTraits) -> Self {
        Self([
            (t.industriousness / 2).clamp(-48, 48),
            (t.caution / 3).clamp(-48, 48),
            (t.resilience / 2).clamp(-48, 48),
            (t.craft / 2).clamp(-48, 48),
            (-t.industriousness / 3).clamp(-48, 48),
            (t.caution / 2).clamp(-48, 48),
            (t.caution / 2).clamp(-48, 48),
            (t.sociability / 2).clamp(-48, 48),
        ])
    }
}

/// Normalized sensor vector in `-256..=256` (strictly read-only world observations).
/// Order: `[hunger, fatigue, food_avail, mat_avail, local_hazard, shelter_cue, scarcity, opportunity]`.
pub type LogosSensors = [i16; LOGOS_SENSORS];

// Compact fixed Q8 template weights shared deterministically across citizens.
const W_IN: [[i16; LOGOS_SENSORS]; LOGOS_HIDDEN] = [
    [136, -24,  92,  16, -64,  12,  76,  10],
    [-20, 128, -12,  24, -40,  72,  16, -12],
    [ 16, -28,  12, 118, -32,  20, -28,  64],
    [-36,  18, -24, -18, 168, -28,  68, -32],
    [ 22,  32,  28,  32, -48, 112, -20,  28],
    [-12, -16,  18,  20, -24,  16,  92, 124],
];

const W_REC: [[i16; LOGOS_HIDDEN]; LOGOS_HIDDEN] = [
    [ 64,  12,   0, -16,   0,   0],
    [ -8,  68,   0,  16,  18,   0],
    [  0,  -8,  60,   0,  12,  16],
    [  0,   0,   0,  72,  14,  -8],
    [ 10,  16,   0,  12,  58,   0],
    [  0,   0,  12, -10,   0,  62],
];

const W_OUT: [[i16; LOGOS_HIDDEN]; LOGOS_OUTPUTS] = [
    [ 34, -48,  68, -38,  24,  28], // Work
    [138, -22,  14, -18,  12,   8], // GatherFood
    [ -8, -24, 116, -24,   8,  22], // GatherBuildMat
    [  6, -28,  84, -30,  22,  36], // Build
    [-18, 134, -26,  10,  34, -14], // Rest
    [-10,  58, -12,  76, 116, -16], // SeekShelter
    [-20,  12, -28, 162,  14, -22], // Flee
    [ 18, -20,  12,  22,  -8, 128], // TradeOrRelocate
];

const BASE_BIAS: [i16; LOGOS_OUTPUTS] = [22, 18, 12, 10, 6, 4, 0, 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionMode {
    ConventionalFallback,
    LogosNeural,
}

/// Complete, bit-exact persistable neural state for one citizen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogosController {
    pub agent_id: InhabitantId,
    pub enabled: bool,
    pub decisions: u32,
    pub hidden: [i16; LOGOS_HIDDEN],
    pub delta: [[i16; LOGOS_FEATURES]; LOGOS_OUTPUTS],
    pub alleles: OutputAlleles,
    pub pending: Option<LogosIntent>,
}

impl Default for LogosController {
    fn default() -> Self {
        Self::new(InhabitantId(1), OutputAlleles::default(), false)
    }
}

impl LogosController {
    pub fn new(agent_id: InhabitantId, alleles: OutputAlleles, enabled: bool) -> Self {
        Self {
            agent_id,
            enabled,
            decisions: 0,
            hidden: [0; LOGOS_HIDDEN],
            delta: [[0; LOGOS_FEATURES]; LOGOS_OUTPUTS],
            alleles,
            pending: None,
        }
    }

    pub fn validate(&self) -> bool {
        self.agent_id.0 != 0
            && self.hidden.iter().all(|v| (-LOGOS_Q..=LOGOS_Q).contains(v))
            && self.delta.iter().flatten().all(|v| (-LOGOS_DELTA_CAP..=LOGOS_DELTA_CAP).contains(v))
            && self.alleles.0.iter().all(|v| (-64..=64).contains(v))
    }

    /// Selects a guaranteed-legal intent. When `enabled == false` (default
    /// production mode) or if sensors are out of bounds, invokes the mandatory
    /// verified conventional utility fallback.
    pub fn decide(
        &mut self,
        sensors: LogosSensors,
        legal: [bool; LOGOS_OUTPUTS],
    ) -> (LogosIntent, bool) {
        if !legal.iter().any(|&v| v) {
            return (LogosIntent::Rest, false);
        }
        if !self.enabled || sensors.iter().any(|v| !(-LOGOS_Q..=LOGOS_Q).contains(v)) {
            self.pending = None;
            return (conventional_decide(sensors, legal, self.alleles), false);
        }
        let next_hidden: [i16; LOGOS_HIDDEN] = core::array::from_fn(|i| {
            let mut sum = 0i32;
            for j in 0..LOGOS_SENSORS {
                sum += i32::from(W_IN[i][j]) * i32::from(sensors[j]);
            }
            for j in 0..LOGOS_HIDDEN {
                sum += i32::from(W_REC[i][j]) * i32::from(self.hidden[j]);
            }
            (sum / i32::from(LOGOS_Q)).clamp(-i32::from(LOGOS_Q), i32::from(LOGOS_Q)) as i16
        });
        let scores: [i16; LOGOS_OUTPUTS] = core::array::from_fn(|i| {
            let mut dot = 0i32;
            for j in 0..LOGOS_HIDDEN {
                dot += i32::from(W_OUT[i][j] + self.delta[i][j]) * i32::from(next_hidden[j]);
            }
            let bias = i32::from(BASE_BIAS[i])
                + i32::from(self.delta[i][LOGOS_HIDDEN])
                + i32::from(self.alleles.0[i]);
            (bias + dot / i32::from(LOGOS_Q)) as i16
        });
        let mut best = None;
        for i in 0..LOGOS_OUTPUTS {
            if legal[i] && best.is_none_or(|b: usize| scores[i] > scores[b]) {
                best = Some(i);
            }
        }
        let chosen = LogosIntent::ALL[best.expect("at least one legal intent")];
        self.hidden = next_hidden;
        self.decisions = self.decisions.saturating_add(1);
        self.pending = Some(chosen);
        (chosen, true)
    }

    /// Reward-modulated eligibility update against actual deterministic game outcomes.
    pub fn settle(&mut self, actual: LogosIntent, reward: i16) {
        let Some(intended) = self.pending.take() else { return; };
        if !self.enabled || actual != intended { return; }
        let r = reward.clamp(-LOGOS_REWARD_CAP, LOGOS_REWARD_CAP);
        let idx = intended as usize;
        for j in 0..LOGOS_FEATURES {
            let feature = self.hidden.get(j).copied().unwrap_or(LOGOS_Q);
            let step = (i32::from(r) * i32::from(feature) / i32::from(LOGOS_Q)) as i16;
            self.delta[idx][j] = (self.delta[idx][j] + step).clamp(-LOGOS_DELTA_CAP, LOGOS_DELTA_CAP);
        }
    }
}

/// Mandatory verified conventional utility evaluator. Deterministic, fast,
/// bounded, and zero hidden state.
pub fn conventional_decide(
    sensors: LogosSensors,
    legal: [bool; LOGOS_OUTPUTS],
    alleles: OutputAlleles,
) -> LogosIntent {
    let [hunger, fatigue, food_avail, mat_avail, hazard, shelter, scarcity, opportunity] = sensors;
    let scores: [i32; LOGOS_OUTPUTS] = [
        // Work (occupation duty)
        110 + i32::from(mat_avail) / 4 + i32::from(food_avail) / 4 - i32::from(fatigue) / 2
            - i32::from(hunger) / 3 + i32::from(alleles.0[0]),
        // GatherFood
        90 + i32::from(hunger) * 2 + i32::from(scarcity) + i32::from(food_avail) / 2
            - i32::from(fatigue) / 4 + i32::from(alleles.0[1]),
        // GatherBuildMat
        75 + i32::from(mat_avail) - i32::from(hunger) / 2 - i32::from(fatigue) / 3
            + i32::from(alleles.0[2]),
        // Build
        80 + i32::from(mat_avail) / 2 + i32::from(shelter) / 4 - i32::from(hunger) / 2
            - i32::from(fatigue) / 3 + i32::from(alleles.0[3]),
        // Rest
        20 + i32::from(fatigue) * 2 - i32::from(hunger) / 3 + i32::from(alleles.0[4]),
        // SeekShelter
        30 + i32::from(shelter) + i32::from(hazard) - i32::from(food_avail) / 4
            + i32::from(alleles.0[5]),
        // Flee
        -10 + i32::from(hazard) * 3 + i32::from(alleles.0[6]),
        // TradeOrRelocate
        40 + i32::from(opportunity) * 2 + i32::from(scarcity) / 2 - i32::from(fatigue) / 2
            + i32::from(alleles.0[7]),
    ];
    let mut best = None;
    for i in 0..LOGOS_OUTPUTS {
        if legal[i] && best.is_none_or(|b: usize| scores[i] > scores[b]) {
            best = Some(i);
        }
    }
    LogosIntent::ALL[best.unwrap_or(LogosIntent::Rest as usize)]
}
