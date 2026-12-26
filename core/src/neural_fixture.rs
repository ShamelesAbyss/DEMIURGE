//! Experimental bounded, deterministic neural decision seam. No world or save
//! integration. The host owns sensors, legal actions, outcomes and accounting.
//! This module never moves an entity, consumes stock or changes a world tick.

const Q: i16 = 256;
const DELTA_CAP: i16 = 128;
pub const REWARD_CAP: i16 = 32;
pub const SENSOR_COUNT: usize = 4;
pub const HIDDEN_COUNT: usize = 4;
const OUTPUTS: usize = 3;
const FEATURES: usize = HIDDEN_COUNT + 1;
pub const SNAPSHOT_BYTES: usize = 60;
const MAGIC: &[u8; 4] = b"DNC1";

const W_IN: [[i16; SENSOR_COUNT]; HIDDEN_COUNT] = [
    [128,64,-97,21],
    [-31,93,160,-32],
    [73,-91,42,112],
    [25,-61,23,125],
];
const W_REC: [[i16; HIDDEN_COUNT]; HIDDEN_COUNT] = [
    [80,28,0,0],
    [-33,72,0,0],
    [0,26,64,0],
    [0,0,-42,59],
];
const W_OUT: [[i16; HIDDEN_COUNT]; OUTPUTS] = [
    [115,-52,29,12],
    [-48,115,16,-18],
    [5,9,-51,90],
];
const BIAS: [i16; OUTPUTS] = [24,7,0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Intent {
    Forage,
    Retreat,
    Rest,
}
impl Intent {
    const ALL: [Self; OUTPUTS] = [Self::Forage, Self::Retreat, Self::Rest];
    fn index(self) -> usize { self as usize }
}

/// One bounded experimental immutable output preference. Not part of
/// controller state or the DNC1 test codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OutputAllele(i16);
impl OutputAllele {
    pub(super) const NEUTRAL: Self = Self(0);
    pub(super) fn rest(bias: i16) -> Option<Self> {
        (-96..=96).contains(&bias).then_some(Self(bias))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyError {
    InvalidId,
    InvalidSensors,
    NoLegalIntent,
    DecisionPending,
    NoPendingDecision,
    MismatchedIntent,
    InvalidReward,
    TickExhausted,
    InvalidSnapshot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub intent: Intent,
    pub scores: [i16; OUTPUTS],
}

/// An independently instantiated 4-input, 4-hidden, 3-output Elman-style
/// network. Inputs, recurrent state, output weights and updates are signed
/// Q8 coordinates. Delta clamping and stable ties make replay bit exact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    id: u64,
    ticks: u64,
    hidden: [i16; HIDDEN_COUNT],
    delta: [[i16; FEATURES]; OUTPUTS],
    pending: Option<Intent>,
    learning: bool,
}
impl Controller {
    pub fn new(id: u64, learning: bool) -> Result<Self, PolicyError> {
        if id == 0 { return Err(PolicyError::InvalidId); }
        Ok(Self { id, ticks: 0, hidden: [0; HIDDEN_COUNT], delta: [[0; FEATURES]; OUTPUTS],
            pending: None, learning })
    }

    pub fn agent_id(&self) -> u64 { self.id }
    pub fn decisions(&self) -> u64 { self.ticks }
    pub fn hidden(&self) -> [i16; HIDDEN_COUNT] { self.hidden }
    pub fn learned_delta(&self) -> [[i16; FEATURES]; OUTPUTS] { self.delta }

    /// Sensors: hunger, locally obtainable food, local hazard, social/shelter
    /// cue. Host maps observations into −256..=256 and validates legal intent
    /// separately. Calling code must settle or discard exactly once per result.
    pub fn select(&mut self, sensors: [i16; SENSOR_COUNT], legal: [bool; OUTPUTS]) -> Result<Decision, PolicyError> {
        self.select_with_allele(sensors, legal, OutputAllele::NEUTRAL)
    }

    pub(super) fn select_with_allele(&mut self, sensors: [i16; SENSOR_COUNT], legal: [bool; OUTPUTS], allele: OutputAllele) -> Result<Decision, PolicyError> {
        if self.pending.is_some() { return Err(PolicyError::DecisionPending); }
        if sensors.iter().any(|v| !(-Q..=Q).contains(v)) { return Err(PolicyError::InvalidSensors); }
        if !legal.iter().any(|&v| v) { return Err(PolicyError::NoLegalIntent); }
        let ticks = self.ticks.checked_add(1).ok_or(PolicyError::TickExhausted)?;
        let hidden = core::array::from_fn(|i| {
            let sum = dot(W_IN[i],sensors) + dot(W_REC[i],self.hidden);
            (sum / i32::from(Q)).clamp(-i32::from(Q), i32::from(Q)) as i16
        });
        let scores = core::array::from_fn(|i| {
            let weights = core::array::from_fn(|j| W_OUT[i][j] + self.delta[i][j]);
            let bias = i32::from(BIAS[i]) + i32::from(self.delta[i][HIDDEN_COUNT]);
            let preference = if i == Intent::Rest.index() { i32::from(allele.0) } else { 0 };
            (bias + preference + dot(weights,hidden) / i32::from(Q)) as i16
        });
        let mut best = None;
        for i in 0..OUTPUTS {
            if legal[i] && best.is_none_or(|b: usize| scores[i] > scores[b]) {
                best = Some(i);
            }
        }
        let intent = Intent::ALL[best.expect("at least one legal intent")];
        self.ticks = ticks;
        self.hidden = hidden;
        self.pending = Some(intent);
        Ok(Decision {intent,scores})
    }

    /// Reinforce/penalize the selected intent, using only its saved eligibility
    /// features and a bounded externally supplied scalar result. This is
    /// reward-modulated local adaptation, not backpropagation or an LLM.
    pub fn settle(&mut self, actual: Intent, reward: i16) -> Result<(), PolicyError> {
        let intended = self.pending.ok_or(PolicyError::NoPendingDecision)?;
        if actual != intended { return Err(PolicyError::MismatchedIntent); }
        if !(-REWARD_CAP..=REWARD_CAP).contains(&reward) { return Err(PolicyError::InvalidReward); }
        if self.learning {
            for (j, weight) in self.delta[intended.index()].iter_mut().enumerate() {
                let feature = self.hidden.get(j).copied().unwrap_or(Q);
                let change = (i32::from(reward) * i32::from(feature) / i32::from(Q)) as i16;
                *weight = (*weight + change).clamp(-DELTA_CAP,DELTA_CAP);
            }
        }
        self.pending = None;
        Ok(())
    }

    /// Close a decision with no reinforcement if the deterministic executor
    /// could not enact it. The sensory memory still advanced once.
    pub fn discard(&mut self) -> Result<(), PolicyError> {
        if self.pending.take().is_none() { return Err(PolicyError::NoPendingDecision); }
        Ok(())
    }

    /// Prototype-local 60-byte LE state, including an unsettled decision.
    /// Not a DME/DMC extension. DNC1 fixes this template and update algorithm.
    pub fn snapshot(&self) -> [u8; SNAPSHOT_BYTES] {
        let mut b = [0; SNAPSHOT_BYTES];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&self.id.to_le_bytes());
        b[12..20].copy_from_slice(&self.ticks.to_le_bytes());
        b[20] = u8::from(self.learning);
        b[21] = self.pending.map_or(0,|k| k as u8 + 1);
        for (pair,value) in b[22..].chunks_exact_mut(2).zip(self.hidden.iter().chain(self.delta.iter().flatten())) {
            pair.copy_from_slice(&value.to_le_bytes());
        }
        b
    }

    pub fn from_snapshot(b: &[u8]) -> Result<Self, PolicyError> {
        use PolicyError::InvalidSnapshot;
        if b.len() != SNAPSHOT_BYTES || &b[..4] != MAGIC || b[20] > 1 || b[21] > 3 { return Err(InvalidSnapshot); }
        let id = u64::from_le_bytes(b[4..12].try_into().expect("fixed width"));
        let ticks = u64::from_le_bytes(b[12..20].try_into().expect("fixed width"));
        if id == 0 || (ticks == 0 && b[21] != 0) { return Err(InvalidSnapshot); }
        let mut values = b[22..].chunks_exact(2).map(|x| i16::from_le_bytes([x[0],x[1]]));
        let hidden = core::array::from_fn(|_| values.next().expect("verified width"));
        let delta = core::array::from_fn(|_| core::array::from_fn(|_| values.next().expect("verified width")));
        let learning = b[20] == 1;
        if hidden.iter().any(|x| !(-Q..=Q).contains(x))
            || delta.iter().flatten().any(|x| !(-DELTA_CAP..=DELTA_CAP).contains(x)) {
            return Err(InvalidSnapshot);
        }
        if (!learning || ticks == 0) && delta.iter().flatten().any(|&x| x != 0)
            || ticks == 0 && hidden != [0; HIDDEN_COUNT] {
            return Err(InvalidSnapshot);
        }
        Ok(Self {id,ticks,hidden,delta,
            pending:b[21].checked_sub(1).map(|i| Intent::ALL[usize::from(i)]),learning})
    }
}
fn dot<const N: usize>(a: [i16; N], b: [i16; N]) -> i32 {
    a.into_iter().zip(b).map(|(a,b)| i32::from(a) * i32::from(b)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [bool;3] = [true,true,true];
    const FORAGE: [bool;3] = [true,false,false];
    const SAME: [i16;4] = [92,68,33,12];

    #[test]
    fn contrasting_experience_changes_policy_under_identical_probe_and_recurrent_state() {
        let mut a = Controller::new(1,true).unwrap();
        let mut b = Controller::new(2,true).unwrap();
        let mut no_learn_a = Controller::new(3,false).unwrap();
        let mut no_learn_b = Controller::new(4,false).unwrap();
        assert_eq!(a.select(SAME,ALL),b.select(SAME,ALL));
        for c in [&mut a,&mut b] { c.discard().unwrap(); }
        for c in [&mut no_learn_a,&mut no_learn_b] {
            c.select(SAME,ALL).unwrap();c.discard().unwrap();
        }
        for _ in 0..4 {
            for (c,r) in [(&mut a,27),(&mut b,-27),(&mut no_learn_a,27),(&mut no_learn_b,-27)] {
                assert_eq!(c.select(SAME,FORAGE).unwrap().intent,Intent::Forage);
                c.settle(Intent::Forage,r).unwrap();
            }
        }
        assert_eq!(a.hidden(),b.hidden());
        assert_eq!(no_learn_a.hidden(),no_learn_b.hidden());
        let pa = a.select(SAME,ALL).unwrap();
        let pb = b.select(SAME,ALL).unwrap();
        let qa = no_learn_a.select(SAME,ALL).unwrap();
        let qb = no_learn_b.select(SAME,ALL).unwrap();
        assert_eq!(pa.intent,Intent::Forage);
        assert_ne!(pa.intent,pb.intent);
        assert_eq!(qa,qb);
        assert_eq!(a.hidden(),b.hidden());
        assert_eq!(no_learn_b.learned_delta(),[[0;FEATURES];OUTPUTS]);
    }

    #[test]
    fn restore_pending_decision_and_replay_are_byte_exact() {
        let mut a = Controller::new(77,true).unwrap();
        let d = a.select(SAME,ALL).unwrap();
        let initial = a.snapshot();
        let mut b = Controller::from_snapshot(&initial).unwrap();
        assert_eq!(a,b);
        a.settle(d.intent,-12).unwrap();
        b.settle(d.intent,-12).unwrap();
        for k in -64_i16..64 {
            let s=[k,10+k,22-k,k/3];
            let da=a.select(s,ALL).unwrap();
            let db=b.select(s,ALL).unwrap();
            assert_eq!(da,db);
            a.settle(da.intent,k/2).unwrap();
            b.settle(db.intent,k/2).unwrap();
            assert_eq!(a.snapshot(),b.snapshot());
        }
        assert_eq!(Controller::from_snapshot(&a.snapshot()).unwrap(),a);
    }

    #[test]
    fn recurrent_memory_is_independent_of_learning() {
        let mut a=Controller::new(1,false).unwrap();
        let mut b=Controller::new(2,false).unwrap();
        a.select([256,0,0,0],ALL).unwrap();
        b.select([-256,0,0,0],ALL).unwrap();
        a.discard().unwrap();b.discard().unwrap();
        assert_ne!(a.select(SAME,ALL).unwrap().scores,b.select(SAME,ALL).unwrap().scores);
    }

    #[test]
    fn rejects_illegal_or_double_settlement_without_mutation_and_caps_weights() {
        let mut a=Controller::new(1,true).unwrap();
        let virgin=a.snapshot();
        assert_eq!(a.select([0,257,0,0],ALL),Err(PolicyError::InvalidSensors));
        assert_eq!(a.select(SAME,[false;3]),Err(PolicyError::NoLegalIntent));
        assert_eq!(a.snapshot(),virgin);
        a.select(SAME,FORAGE).unwrap();
        let pending=a.snapshot();
        assert_eq!(a.select(SAME,ALL),Err(PolicyError::DecisionPending));
        assert_eq!(a.settle(Intent::Rest,1),Err(PolicyError::MismatchedIntent));
        assert_eq!(a.settle(Intent::Forage,REWARD_CAP+1),Err(PolicyError::InvalidReward));
        assert_eq!(a.snapshot(),pending);
        a.settle(Intent::Forage,REWARD_CAP).unwrap();
        assert_eq!(a.settle(Intent::Forage,1),Err(PolicyError::NoPendingDecision));
        for _ in 0..200 {
            a.select([Q, Q, -Q, Q],FORAGE).unwrap();
            a.settle(Intent::Forage,REWARD_CAP).unwrap();
        }
        assert_eq!(a.delta[0][HIDDEN_COUNT],DELTA_CAP);
        assert!(a.delta.iter().flatten().all(|v| (-DELTA_CAP..=DELTA_CAP).contains(v)));
        let mut broken=a.snapshot();
        broken[21]=6;
        assert_eq!(Controller::from_snapshot(&broken),Err(PolicyError::InvalidSnapshot));
    }
}
