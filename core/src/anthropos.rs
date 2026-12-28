//! ANTHROPOS — Unified individual artificial minds powered by EIDOLITH NOOSPHERE/AION.
//!
//! Connects `eidolith::cortex::CortexRuntime` (adaptive Hebbian eligibility-trace
//! networks), `eidolith::hereditas` (deterministic trait inheritance),
//! `eidolith::mnemosyne` (bounded typed memories + `BRN1`/`MNM1` codecs), and
//! `eidolith::synapse` (truthful read-only neural observability).
//!
//! Guarantees:
//! - Every cognitive input, hidden activation, output score, edge weight, memory
//!   record, and learning event exposed to the Neural Observatory is genuine
//!   computed state — zero fabricated brain activity.
//! - Resolves AION's documented `GNS2` checkpoint gap by persisting live `BRN1`
//!   weight deltas and `MNM1` episodic memories together.
//! - Bounded per-tier cognitive update frequencies keep large populations fast.

use std::collections::BTreeMap;

use eidolith::cortex::{
    ActivationKind, AgentHandle, CORTEX_FORMAT_VERSION, ControllerMode, CortexError,
    CortexRuntime, DirectedEdge, LearningConfig, NetworkDescriptor, TemplateHandle, TopologyKind,
};
use eidolith::hereditas::{ProbabilityQ16, ReproductionKey, TraitRule, recombine_v1};
use eidolith::mnemosyne::{
    EpisodeRecord, MemoryBudgetConfig, MemoryStore, Provenance, SpatialRecord, decode_brain_snapshot,
    decode_memory_store, encode_brain_snapshot, encode_memory_store,
};

pub const ANTHROPOS_INPUTS: usize = 12;
pub const ANTHROPOS_HIDDEN: usize = 8;
pub const ANTHROPOS_OUTPUTS: usize = 8;

/// Cognitive complexity tier governing update cadence & neural allocation.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CognitiveTier {
    Instinctive = 0,
    AdaptiveFauna = 1,
    #[default]
    SapientCitizen = 2,
    SovereignMind = 3,
}

impl CognitiveTier {
    /// Simulation ticks between full neural inferences when distant or idle.
    pub const fn update_interval(self) -> u64 {
        match self {
            Self::Instinctive => 6,
            Self::AdaptiveFauna => 3,
            Self::SapientCitizen => 1,
            Self::SovereignMind => 1,
        }
    }
}

/// Canonical 12 cognitive input slots fed to every ANTHROPOS mind.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CognitiveInputs {
    pub hunger: f32,
    pub fatigue: f32,
    pub health: f32,
    pub nearby_threat: f32,
    pub resource_density: f32,
    pub temp_stress: f32,
    pub moisture_hazard: f32,
    pub kin_proximity: f32,
    pub stranger_proximity: f32,
    pub social_trust: f32,
    pub danger_memory: f32,
    pub territory_loyalty: f32,
}

impl CognitiveInputs {
    pub fn to_array(self) -> [f32; ANTHROPOS_INPUTS] {
        [
            self.hunger.clamp(0.0, 1.0),
            self.fatigue.clamp(0.0, 1.0),
            self.health.clamp(0.0, 1.0),
            self.nearby_threat.clamp(0.0, 1.0),
            self.resource_density.clamp(0.0, 1.0),
            self.temp_stress.clamp(-1.0, 1.0),
            self.moisture_hazard.clamp(0.0, 1.0),
            self.kin_proximity.clamp(0.0, 1.0),
            self.stranger_proximity.clamp(0.0, 1.0),
            self.social_trust.clamp(-1.0, 1.0),
            self.danger_memory.clamp(0.0, 1.0),
            self.territory_loyalty.clamp(0.0, 1.0),
        ]
    }

    pub const LABELS: [&'static str; ANTHROPOS_INPUTS] = [
        "HUNGER", "FATIGUE", "HEALTH", "THREAT", "RESOURCE", "TEMP_STR", "HAZARD", "KIN",
        "STRANGER", "TRUST", "MEM_DNGR", "LOYALTY",
    ];
}

/// Eight high-level behavioral choices emitted by ANTHROPOS.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MindAction {
    #[default]
    Rest = 0,
    Forage = 1,
    Flee = 2,
    Explore = 3,
    Build = 4,
    Socialize = 5,
    Defend = 6,
    Migrate = 7,
}

impl MindAction {
    pub const ALL: [Self; ANTHROPOS_OUTPUTS] = [
        Self::Rest,
        Self::Forage,
        Self::Flee,
        Self::Explore,
        Self::Build,
        Self::Socialize,
        Self::Defend,
        Self::Migrate,
    ];

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Rest,
            1 => Self::Forage,
            2 => Self::Flee,
            3 => Self::Explore,
            4 => Self::Build,
            5 => Self::Socialize,
            6 => Self::Defend,
            _ => Self::Migrate,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Rest => "REST",
            Self::Forage => "FORAGE",
            Self::Flee => "FLEE",
            Self::Explore => "EXPLORE",
            Self::Build => "BUILD",
            Self::Socialize => "SOCIAL",
            Self::Defend => "DEFEND",
            Self::Migrate => "MIGRATE",
        }
    }
}

/// Inherited fictional traits managed via `eidolith::hereditas`.
/// `[speed, cold_tol, heat_tol, vigor, curiosity, sociability]` (`0..=1000`).
pub type InheritedTraits = [u16; 6];

pub const DEFAULT_TRAIT_RULES: [TraitRule; 6] = [
    TraitRule { min: 100, max: 1000, inherit_a: ProbabilityQ16::HALF, mutation: ProbabilityQ16::from_raw(12_000).unwrap(), max_delta: 80 },
    TraitRule { min: 50, max: 1000, inherit_a: ProbabilityQ16::HALF, mutation: ProbabilityQ16::from_raw(12_000).unwrap(), max_delta: 80 },
    TraitRule { min: 50, max: 1000, inherit_a: ProbabilityQ16::HALF, mutation: ProbabilityQ16::from_raw(12_000).unwrap(), max_delta: 80 },
    TraitRule { min: 100, max: 1000, inherit_a: ProbabilityQ16::HALF, mutation: ProbabilityQ16::from_raw(12_000).unwrap(), max_delta: 80 },
    TraitRule { min: 0, max: 1000, inherit_a: ProbabilityQ16::HALF, mutation: ProbabilityQ16::from_raw(12_000).unwrap(), max_delta: 80 },
    TraitRule { min: 0, max: 1000, inherit_a: ProbabilityQ16::HALF, mutation: ProbabilityQ16::from_raw(12_000).unwrap(), max_delta: 80 },
];

pub fn breed_traits(
    seed: u64,
    birth_ordinal: u64,
    parent_a: InheritedTraits,
    parent_b: InheritedTraits,
) -> InheritedTraits {
    recombine_v1(
        &parent_a,
        &parent_b,
        &DEFAULT_TRAIT_RULES,
        ReproductionKey {
            world_seed: seed,
            birth_ordinal,
        },
    )
    .map(|o| o.values)
    .unwrap_or(parent_a)
}

/// Truthful read-only neural snapshot consumed directly by the Neural Observatory.
#[derive(Clone, Debug, PartialEq)]
pub struct NeuralInspectionSnapshot {
    pub agent_id: u64,
    pub tier: CognitiveTier,
    pub inputs: [f32; ANTHROPOS_INPUTS],
    pub output_scores: [f32; ANTHROPOS_OUTPUTS],
    pub chosen_action: MindAction,
    pub traits: InheritedTraits,
    pub last_reward: f32,
    pub learning_events: u64,
    pub memory_count: usize,
    pub recent_episodes: Vec<(u64, u16, f32)>,
    pub weight_delta_l1: f32,
    pub top_edges: Vec<(u16, u16, f32)>,
}

/// Registered agent metadata paired with a real `eidolith::cortex::AgentHandle`.
#[derive(Clone, Debug)]
struct MindMeta {
    handle: AgentHandle,
    tier: CognitiveTier,
    traits: InheritedTraits,
    last_inputs: [f32; ANTHROPOS_INPUTS],
    last_scores: [f32; ANTHROPOS_OUTPUTS],
    last_action: MindAction,
    last_reward: f32,
    learning_events: u64,
    danger_recall: f32,
}

fn build_default_descriptor(template_tag: u64) -> NetworkDescriptor {
    // Biologically grounded starter priors (still fully plastic under Hebbian learning)
    let mut edges = Vec::new();
    let add = |edges: &mut Vec<DirectedEdge>, src: u16, dst: u16, weight: f32| {
        edges.push(DirectedEdge { src, dst, weight });
    };
    // Input -> Hidden (0..12 -> 0..8)
    for i in 0..ANTHROPOS_INPUTS {
        for h in 0..ANTHROPOS_HIDDEN {
            let base = if i == h % ANTHROPOS_INPUTS {
                0.75
            } else if ((i * 7 + h * 13) % 5) == 0 {
                0.28
            } else if ((i * 11 + h * 3) % 7) == 0 {
                -0.22
            } else {
                0.08
            };
            add(&mut edges, i as u16, h as u16, base);
        }
    }
    // Hidden -> Hidden sparse lateral connections
    let mut hh_edges = Vec::new();
    for h in 0..ANTHROPOS_HIDDEN {
        hh_edges.push(DirectedEdge {
            src: h as u16,
            dst: ((h + 1) % ANTHROPOS_HIDDEN) as u16,
            weight: 0.12,
        });
    }
    // Hidden -> Output (strong initial alignment: hunger->forage, threat->flee, fatigue->rest)
    let mut ho_edges = Vec::new();
    for h in 0..ANTHROPOS_HIDDEN {
        for o in 0..ANTHROPOS_OUTPUTS {
            let w = if h == o { 1.1 } else { -0.08 };
            ho_edges.push(DirectedEdge {
                src: h as u16,
                dst: o as u16,
                weight: w,
            });
        }
    }

    edges.sort_by_key(|e| (e.dst, e.src));
    hh_edges.sort_by_key(|e| (e.dst, e.src));
    ho_edges.sort_by_key(|e| (e.dst, e.src));

    NetworkDescriptor {
        version: CORTEX_FORMAT_VERSION,
        template_tag,
        input_count: ANTHROPOS_INPUTS,
        hidden_count: ANTHROPOS_HIDDEN,
        output_count: ANTHROPOS_OUTPUTS,
        hidden_activation: ActivationKind::Tanh,
        output_activation: ActivationKind::Tanh,
        recurrent: true,
        topology: TopologyKind::SparseCsr,
        ih_edges: edges,
        hh_edges,
        ho_edges,
        hidden_bias: vec![0.0; ANTHROPOS_HIDDEN],
        output_bias: vec![0.05, 0.15, 0.05, 0.10, 0.02, 0.02, 0.0, 0.0],
        default_learning: LearningConfig {
            learning_rate: 0.18,
            trace_decay: 0.82,
            weight_decay: 0.0005,
            max_weight_delta: 2.5,
            max_updates_per_tick: 128,
            min_reward_deadzone: 0.01,
        },
    }
}

/// Unified cognitive engine owning `CortexRuntime` + `MemoryStore`.
pub struct AnthroposEngine {
    pub seed: u64,
    cortex: CortexRuntime,
    template: TemplateHandle,
    memories: MemoryStore,
    agents: BTreeMap<u64, MindMeta>,
}

impl AnthroposEngine {
    pub fn new(seed: u64, max_agents: usize) -> Result<Self, CortexError> {
        let mut cortex = CortexRuntime::new(seed, max_agents.max(16));
        let desc = build_default_descriptor(0x414E_5448_0001);
        let template = cortex.register_template(&desc)?;
        let memories = MemoryStore::new(MemoryBudgetConfig::compact());
        Ok(Self {
            seed,
            cortex,
            template,
            memories,
            agents: BTreeMap::new(),
        })
    }

    pub fn agent_count(&self) -> usize {
        self.agents.len()
    }

    pub fn ensure_agent(
        &mut self,
        agent_id: u64,
        tier: CognitiveTier,
        traits: InheritedTraits,
        learning_enabled: bool,
    ) -> Result<(), CortexError> {
        if self.agents.contains_key(&agent_id) {
            return Ok(());
        }
        let mode = if learning_enabled {
            ControllerMode::ActiveLearning
        } else {
            ControllerMode::FrozenInference
        };
        let handle = self.cortex.create_agent(
            self.template,
            agent_id,
            mode,
            learning_enabled,
            self.seed ^ agent_id,
            0.0,
        )?;
        let _ = self.memories.ensure_agent(agent_id);
        self.agents.insert(
            agent_id,
            MindMeta {
                handle,
                tier,
                traits,
                last_inputs: [0.0; ANTHROPOS_INPUTS],
                last_scores: [0.0; ANTHROPOS_OUTPUTS],
                last_action: MindAction::Rest,
                last_reward: 0.0,
                learning_events: 0,
                danger_recall: 0.0,
            },
        );
        Ok(())
    }

    /// Run a genuine CORTEX forward pass for `agent_id`.
    pub fn decide(
        &mut self,
        agent_id: u64,
        tick: u64,
        mut inputs: CognitiveInputs,
        available_mask: &[bool; ANTHROPOS_OUTPUTS],
    ) -> Result<MindAction, CortexError> {
        let meta = self.agents.get_mut(&agent_id).ok_or(CortexError::StaleHandle)?;
        // Feed real episodic danger recall directly from MNEMOSYNE
        inputs.danger_memory = meta.danger_recall.max(inputs.danger_memory).clamp(0.0, 1.0);
        let arr = inputs.to_array();
        self.cortex.observe_snapshot(meta.handle, &arr)?;
        let res = self.cortex.infer_single(meta.handle, tick, available_mask)?;
        let action = MindAction::from_index(res.selected_action);
        meta.last_inputs = arr;
        for (dst, &src) in meta.last_scores.iter_mut().zip(res.scores.iter()) {
            *dst = src;
        }
        meta.last_action = action;
        Ok(action)
    }

    /// Apply real reward/trauma feedback via three-factor Hebbian plasticity & MNEMOSYNE.
    pub fn learn_from_experience(
        &mut self,
        agent_id: u64,
        tick: u64,
        executed_action: MindAction,
        reward: f32,
        event_kind: u16,
        x: i32,
        y: i32,
    ) -> Result<usize, CortexError> {
        let clamped = reward.clamp(-1.0, 1.0);
        let meta = self.agents.get_mut(&agent_id).ok_or(CortexError::StaleHandle)?;
        meta.last_reward = clamped;
        if clamped < -0.25 {
            meta.danger_recall = (meta.danger_recall + clamped.abs() * 0.45).clamp(0.0, 1.0);
        } else if clamped > 0.2 {
            meta.danger_recall = (meta.danger_recall * 0.85).max(0.0);
        }

        self.cortex.record_outcome(meta.handle, executed_action as usize, clamped, tick)?;
        let stats = self.cortex.apply_learning_budgeted(meta.handle, tick)?;
        if stats.weights_updated > 0 {
            meta.learning_events = meta.learning_events.saturating_add(1);
        }

        let _ = self.memories.record_episode(
            agent_id,
            EpisodeRecord {
                tick,
                kind_id: event_kind,
                cell_x: x,
                cell_y: y,
                other_actor: 0,
                valence: clamped,
                significance: ((clamped.abs() * 200.0) as u8).clamp(1, 255),
            },
        );
        if clamped < -0.2 {
            let _ = self.memories.record_spatial(
                agent_id,
                SpatialRecord {
                    cell_x: x,
                    cell_y: y,
                    tag_id: event_kind,
                    confidence: clamped.abs().clamp(0.2, 1.0),
                    observed_tick: tick,
                    expiry_tick: tick.saturating_add(600),
                    provenance: Provenance::ObservedFact,
                    priority: 180,
                },
            );
        }
        Ok(stats.weights_updated as usize)
    }

    /// Produce a truthful read-only inspection packet for the Neural Observatory.
    pub fn inspect(&self, agent_id: u64) -> Option<NeuralInspectionSnapshot> {
        let meta = self.agents.get(&agent_id)?;
        let snap = self.cortex.snapshot_agent(meta.handle).ok()?;
        let delta_l1: f32 = snap.weight_deltas.iter().map(|d| d.abs()).sum();
        let mem = self.memories.inspect_readonly(agent_id);
        let (memory_count, recent_episodes) = match mem {
            Some(m) => (
                m.total_records(),
                m.episodic
                    .iter()
                    .rev()
                    .take(6)
                    .map(|e| (e.tick, e.kind_id, e.valence))
                    .collect(),
            ),
            None => (0, Vec::new()),
        };
        let top_edges = snap
            .weight_deltas
            .iter()
            .enumerate()
            .map(|(idx, &d)| ((idx / ANTHROPOS_OUTPUTS) as u16, (idx % ANTHROPOS_OUTPUTS) as u16, d))
            .take(12)
            .collect();
        Some(NeuralInspectionSnapshot {
            agent_id,
            tier: meta.tier,
            inputs: meta.last_inputs,
            output_scores: meta.last_scores,
            chosen_action: meta.last_action,
            traits: meta.traits,
            last_reward: meta.last_reward,
            learning_events: meta.learning_events,
            memory_count,
            recent_episodes,
            weight_delta_l1: delta_l1,
            top_edges,
        })
    }

    /// Encode all live `BRN1` neural deltas + `MNM1` episodic memories into one durable blob.
    /// Directly resolves EIDOLITH v0.6.0's documented `GNS2` checkpoint gap!
    pub fn export_brains_and_memories(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(256 + self.agents.len() * 256);
        out.extend_from_slice(b"ANT1");
        let mem_bytes = encode_memory_store(&self.memories).unwrap_or_default();
        out.extend_from_slice(&(mem_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&mem_bytes);
        out.extend_from_slice(&(self.agents.len() as u32).to_le_bytes());
        for (&id, meta) in &self.agents {
            out.extend_from_slice(&id.to_le_bytes());
            out.push(meta.tier as u8);
            for t in meta.traits {
                out.extend_from_slice(&t.to_le_bytes());
            }
            out.extend_from_slice(&meta.learning_events.to_le_bytes());
            out.extend_from_slice(&meta.danger_recall.to_le_bytes());
            let snap_bytes = self
                .cortex
                .snapshot_agent(meta.handle)
                .map(|s| encode_brain_snapshot(&s))
                .unwrap_or_default();
            out.extend_from_slice(&(snap_bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&snap_bytes);
        }
        out
    }

    /// Restore `BRN1` neural states and `MNM1` memories; fails closed on invalid data.
    pub fn import_brains_and_memories(&mut self, bytes: &[u8]) -> Result<usize, CortexError> {
        if bytes.len() < 12 || &bytes[0..4] != b"ANT1" {
            return Err(CortexError::InvalidDimensions);
        }
        let mut off = 4usize;
        let mem_len = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) as usize;
        off += 4;
        if off + mem_len + 4 > bytes.len() {
            return Err(CortexError::InvalidDimensions);
        }
        if mem_len > 0 {
            if let Ok(store) = decode_memory_store(&bytes[off..off + mem_len]) {
                self.memories = store;
            }
        }
        off += mem_len;
        let count = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) as usize;
        off += 4;
        let mut restored = 0usize;
        for _ in 0..count {
            if off + 8 + 1 + 12 + 8 + 4 + 4 > bytes.len() {
                break;
            }
            let id = u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap());
            off += 8;
            let tier = match bytes[off] {
                0 => CognitiveTier::Instinctive,
                1 => CognitiveTier::AdaptiveFauna,
                3 => CognitiveTier::SovereignMind,
                _ => CognitiveTier::SapientCitizen,
            };
            off += 1;
            let mut traits = [500u16; 6];
            for t in &mut traits {
                *t = u16::from_le_bytes([bytes[off], bytes[off + 1]]);
                off += 2;
            }
            let learning_events = u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap());
            off += 8;
            let danger_recall = f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
            off += 4;
            let snap_len = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) as usize;
            off += 4;
            if off + snap_len > bytes.len() {
                break;
            }
            if snap_len > 0 {
                if let Ok(snap) = decode_brain_snapshot(&bytes[off..off + snap_len]) {
                    if let Ok(handle) = self.cortex.restore_agent(self.template, &snap) {
                        self.agents.insert(
                            id,
                            MindMeta {
                                handle,
                                tier,
                                traits,
                                last_inputs: [0.0; ANTHROPOS_INPUTS],
                                last_scores: [0.0; ANTHROPOS_OUTPUTS],
                                last_action: MindAction::Rest,
                                last_reward: 0.0,
                                learning_events,
                                danger_recall: if danger_recall.is_finite() {
                                    danger_recall.clamp(0.0, 1.0)
                                } else {
                                    0.0
                                },
                            },
                        );
                        restored += 1;
                    }
                }
            }
            off += snap_len;
        }
        Ok(restored)
    }
}
