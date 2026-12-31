//! TITANHEART — Production EIDOLITH v0.7.0 PROMETHEUS Engine Bridge.
//!
//! Unifies DEMIURGE's simulation, scheduling, residency, hydrology/physics,
//! adaptive performance governor, observability, and acoustic primitives
//! directly on top of the pinned `eidolith` v0.7.0 PROMETHEUS crate (`6851ad796e`).
//!
//! Hard guarantees:
//! - Deterministic single-owner execution; zero unsafe code.
//! - Headless hosts honestly report `gpu_timestamp_us` / `present_fps` as
//!   `MetricValue::Unavailable` rather than converting CPU timings into FPS.
//! - Tiny worlds automatically select `workers = 1` per AION known limitation
//!   so thread-barrier overhead never regresses interactive frame times.

use std::sync::Arc;

pub use eidolith::aegis_governor::{
    AegisBudgetDecision, AegisGovernor, AegisOverrides, AegisProfile, AegisReasonCode,
    HostHardwareLimits, HostTelemetryInput,
};
pub use eidolith::atlas::{
    AtlasError, AtlasMetrics, AtlasRegionData, AtlasRegionKey, AtlasRequestPriority,
    AtlasStatus, AtlasStorageBackend, AtlasStreamer, CameraOriginRebaser, MemoryAtlasBackend,
};
pub use eidolith::biosphere_v2::{
    BioBoundary, BiosphereCell, BiosphereStepStats, BiosphereWorld, ConservationLedger,
    MacroClimateCell,
};
pub use eidolith::chronos::{
    ChronosConfig, ChronosDeferredEvent, ChronosEntity, ChronosError, ChronosRegion, ChronosWorld,
    InterestPoint, IrreversibleEventKind,
};
pub use eidolith::entropy::{
    EdgePolicy, EntropyCell, EntropyError, EntropyGeometry, EntropyLedger, EntropyMaterial,
    EntropyWorld, FieldConfig,
};
pub use eidolith::hyperion::{ChunkCoord, EntityId, FidelityTier, HyperionExecutor};
pub use eidolith::nexus::{
    CAP_AEGIS, CAP_ALL_AION, CAP_ATLAS, CAP_CHRONOS, CAP_ENTROPY, CAP_GENESIS, CAP_LUMEN_II,
    CAP_NEXUS, CAP_ORACLE, CapabilityFlags, CapabilityRegistry, DeterministicRng,
    EIDOLITH_VERSION_MAJOR, EIDOLITH_VERSION_MINOR, EIDOLITH_VERSION_PATCH, NEXUS_MODE_ALLOW_AGGREGATION,
    NEXUS_MODE_DIAGNOSTICS_ENABLED, NEXUS_SETTINGS_VERSION, NexusError, NexusSettingsV1,
    crc32_ieee, fnv1a_mix,
};
pub use eidolith::oracle::{
    MetricValue, ORACLE_DEFAULT_MAX_EXPORT_BYTES, ORACLE_SCHEMA_VERSION, OracleError,
    OracleProfiler, OracleReplaySettings, OracleTickRecord, SubsystemTimingsUs,
};
pub use eidolith::velocity::ThermalState;

/// Runtime release identity; NEXUS continues reporting its compatible 0.6 protocol.
pub const ENGINE_RELEASE_REV: &str = crate::ENGINE_REVISION;
pub const ENGINE_RELEASE_LABEL: &str = "EIDOLITH v0.7.0 PROMETHEUS";

/// Select optimal deterministic worker count given active region/agent load.
/// Per AION known limitation, tiny grids perform faster on 1 worker due to barrier cost.
pub fn recommended_worker_count(active_regions: usize, active_agents: usize, ceiling: u32) -> usize {
    if active_regions < 16 && active_agents < 512 {
        1
    } else {
        let desired = (active_regions / 8).max(active_agents / 512).max(2);
        desired.min(ceiling.max(1) as usize).min(8)
    }
}

/// NEXUS capability & settings validator bound to DEMIURGE's full production suite.
#[derive(Debug, Clone)]
pub struct NexusCapabilityBridge {
    pub active_caps: CapabilityFlags,
    pub settings: NexusSettingsV1,
}

impl NexusCapabilityBridge {
    pub fn initialize(seed: u64, width: i32, height: i32, workers: u32) -> Result<Self, NexusError> {
        let compiled = CapabilityRegistry::compiled_capabilities();
        let requested = CapabilityRegistry::resolve_dependencies(CapabilityFlags(CAP_ALL_AION))?;
        let mut settings = NexusSettingsV1::full_simulation(seed);
        settings.world_width = width.clamp(16, 16_384);
        settings.world_height = height.clamp(16, 16_384);
        settings.requested_capabilities = requested;
        settings.mode_flags = NEXUS_MODE_ALLOW_AGGREGATION | NEXUS_MODE_DIAGNOSTICS_ENABLED;
        settings.worker_count = workers.clamp(1, 16);
        let active_caps = settings.validate()?;
        debug_assert!(compiled.contains(active_caps.bits()));
        Ok(Self { active_caps, settings })
    }

    pub fn has_all_aion(&self) -> bool {
        self.active_caps.contains(CAP_ALL_AION)
    }

    pub fn version_tuple(&self) -> (u32, u32, u32) {
        (EIDOLITH_VERSION_MAJOR, EIDOLITH_VERSION_MINOR, EIDOLITH_VERSION_PATCH)
    }
}

/// Player-selectable performance preset including automatic adaptive hysteresis.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GovernorMode {
    Efficiency = 0,
    #[default]
    Balanced = 1,
    Performance = 2,
    Overdrive = 3,
    AutoAdaptive = 4,
}

impl GovernorMode {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Efficiency),
            1 => Some(Self::Balanced),
            2 => Some(Self::Performance),
            3 => Some(Self::Overdrive),
            4 => Some(Self::AutoAdaptive),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Efficiency => "EFFICIENCY",
            Self::Balanced => "BALANCED",
            Self::Performance => "PERFORMANCE",
            Self::Overdrive => "OVERDRIVE",
            Self::AutoAdaptive => "AUTO",
        }
    }
}

/// Wraps `eidolith::aegis_governor::AegisGovernor` with optional AutoAdaptive profiling
/// driven by real frame timings, Android thermal headroom, and memory pressure.
pub struct AegisGovernorBridge {
    mode: GovernorMode,
    governor: AegisGovernor,
    last_decision: AegisBudgetDecision,
    last_telemetry_us: u64,
    last_gpu_us: Option<u64>,
    last_present_fps: Option<f64>,
}

impl AegisGovernorBridge {
    pub fn new(mode: GovernorMode, os_memory_budget_bytes: u64) -> Self {
        let profile = match mode {
            GovernorMode::Efficiency => AegisProfile::Efficiency,
            GovernorMode::Balanced | GovernorMode::AutoAdaptive => AegisProfile::Balanced,
            GovernorMode::Performance => AegisProfile::Performance,
            GovernorMode::Overdrive => AegisProfile::Overdrive,
        };
        let host = HostHardwareLimits::detect(os_memory_budget_bytes);
        let mut governor = AegisGovernor::new(profile, host);
        let last_decision = governor.evaluate(0, None, 0, 0);
        Self {
            mode,
            governor,
            last_decision,
            last_telemetry_us: 0,
            last_gpu_us: None,
            last_present_fps: None,
        }
    }

    pub fn mode(&self) -> GovernorMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: GovernorMode) {
        self.mode = mode;
        let profile = match mode {
            GovernorMode::Efficiency => AegisProfile::Efficiency,
            GovernorMode::Balanced => AegisProfile::Balanced,
            GovernorMode::Performance => AegisProfile::Performance,
            GovernorMode::Overdrive => AegisProfile::Overdrive,
            GovernorMode::AutoAdaptive => self.governor.profile(),
        };
        self.governor.set_profile(profile);
    }

    pub fn profile(&self) -> AegisProfile {
        self.governor.profile()
    }

    pub fn decision(&self) -> AegisBudgetDecision {
        self.last_decision
    }

    pub fn transition_count(&self) -> u64 {
        self.governor.transition_count()
    }

    pub fn pressure_level(&self) -> u8 {
        self.governor.pressure_level()
    }

    pub fn last_gpu_us(&self) -> Option<u64> {
        self.last_gpu_us
    }

    pub fn last_present_fps(&self) -> Option<f64> {
        self.last_present_fps
    }

    pub fn on_display_resize(&mut self, width: u32, height: u32, hz: u32) {
        self.governor.on_display_resize(width, height, hz);
    }

    pub fn on_pause(&mut self) {
        self.governor.on_pause();
        self.last_decision = self.governor.evaluate(self.last_telemetry_us, None, 0, 0);
    }

    pub fn on_resume(&mut self, now_us: u64) {
        self.governor.on_resume(now_us);
        self.last_telemetry_us = now_us;
    }

    /// Ingest real host/Android telemetry and return the coordinated budget decision.
    pub fn update_telemetry(
        &mut self,
        now_us: u64,
        memory_pressure_permille: Option<u16>,
        cpu_time_us: Option<u64>,
        gpu_time_us: Option<u64>,
        thermal: Option<ThermalState>,
        display_hz: Option<u32>,
        queue_depth: usize,
        cache_used_bytes: u64,
    ) -> AegisBudgetDecision {
        self.last_telemetry_us = now_us;
        self.last_gpu_us = gpu_time_us;
        if self.mode == GovernorMode::AutoAdaptive {
            let mem = memory_pressure_permille.unwrap_or(400);
            let hot = matches!(thermal, Some(ThermalState::Severe | ThermalState::Critical));
            let warm = matches!(thermal, Some(ThermalState::Moderate));
            let cpu = cpu_time_us.unwrap_or(0);
            let target = if hot || mem >= 850 || cpu > 28_000 {
                AegisProfile::Efficiency
            } else if warm || mem >= 680 || cpu > 14_000 {
                AegisProfile::Balanced
            } else if cpu > 0 && cpu < 6_000 && mem < 520 {
                AegisProfile::Overdrive
            } else {
                AegisProfile::Performance
            };
            self.governor.set_profile(target);
        }
        let input = HostTelemetryInput {
            timestamp_us: now_us,
            memory_pressure_permille,
            cpu_time_us,
            gpu_time_us,
            thermal,
            battery_pct: None,
            on_battery: None,
            display_hz,
            display_size: None,
        };
        let decision = self
            .governor
            .evaluate(now_us, Some(input), queue_depth, cache_used_bytes);
        self.last_decision = decision;
        decision
    }

    pub fn record_observed_present_fps(&mut self, fps: Option<f64>) {
        self.last_present_fps = fps.filter(|v| v.is_finite() && *v > 0.0);
    }

    pub fn max_foreground_quads(&self) -> usize {
        match self.last_decision.profile {
            AegisProfile::Efficiency => 1024,
            AegisProfile::Balanced => 2048,
            AegisProfile::Performance => 3072,
            AegisProfile::Overdrive => 4096,
        }
    }
}

/// Strictly read-only ORACLE ring wrapper exporting reproducible JSON/CSV reports.
pub struct OracleTelemetryBridge {
    profiler: OracleProfiler,
}

impl OracleTelemetryBridge {
    pub fn new(enabled: bool, capacity: usize, sample_stride: u32) -> Result<Self, OracleError> {
        Ok(Self {
            profiler: OracleProfiler::new(enabled, capacity.clamp(16, 4096), sample_stride.max(1))?,
        })
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.profiler.set_enabled(enabled);
    }

    pub fn is_enabled(&self) -> bool {
        self.profiler.is_enabled()
    }

    pub fn record_tick(
        &mut self,
        tick: u64,
        state_hash: u64,
        timings: SubsystemTimingsUs,
        tracked_alloc_bytes: u64,
        cache_pressure_permille: u16,
        regions: (u32, u32, u32, u32),
        aegis: &AegisBudgetDecision,
        gpu_timestamp_us: Option<u64>,
        present_fps: Option<f64>,
    ) {
        let rec = OracleTickRecord {
            tick,
            state_hash,
            timings,
            tracked_alloc_bytes,
            cache_pressure_permille,
            active_regions_full: regions.0,
            active_regions_reduced: regions.1,
            active_regions_aggregate: regions.2,
            active_regions_dormant: regions.3,
            aegis_profile_u8: aegis.profile as u8,
            aegis_reason_u8: aegis.reason as u8,
            dropped_optional_work: u64::from(aegis.dropped_optional_hint),
            gpu_timestamp_us: match gpu_timestamp_us {
                Some(us) => MetricValue::Observed(us),
                None => MetricValue::Unavailable("no_gpu_timestamp_query"),
            },
            present_fps: match present_fps {
                Some(fps) if fps.is_finite() && fps > 0.0 => MetricValue::Observed(fps),
                _ => MetricValue::Unavailable("no_swapchain_present_timestamps"),
            },
            ..OracleTickRecord::default()
        };
        let _ = self.profiler.record_tick(rec);
    }

    pub fn total_ticks_observed(&self) -> u64 {
        self.profiler.total_ticks_observed()
    }

    pub fn export_json(
        &mut self,
        scenario_id: &'static str,
        seed: u64,
        workers: u32,
        aegis_profile: u8,
        hardware_class: &'static str,
    ) -> Result<String, OracleError> {
        let settings = OracleReplaySettings {
            schema_version: ORACLE_SCHEMA_VERSION,
            scenario_id,
            seed,
            workers,
            aegis_profile,
            capability_mask: CAP_ALL_AION,
            git_sha: ENGINE_RELEASE_REV,
            hardware_class,
        };
        self.profiler
            .export_oracle_json(&settings, ORACLE_DEFAULT_MAX_EXPORT_BYTES)
    }

    pub fn export_csv(&self) -> Result<String, OracleError> {
        self.profiler.export_oracle_csv(ORACLE_DEFAULT_MAX_EXPORT_BYTES)
    }
}

/// Multi-resolution simulation scheduler backed by `eidolith::chronos::ChronosWorld`.
pub struct ChronosSchedulerBridge {
    pub world: ChronosWorld,
}

impl ChronosSchedulerBridge {
    pub fn new(seed: u64, max_regions: usize) -> Result<Self, ChronosError> {
        let mut cfg = ChronosConfig::standard(seed);
        cfg.max_regions = max_regions.clamp(1, eidolith::chronos::CHRONOS_MAX_REGIONS);
        Ok(Self {
            world: ChronosWorld::new(cfg)?,
        })
    }

    pub fn set_camera_observer(&mut self, tile_x: i32, tile_y: i32) {
        self.world.set_observers(vec![InterestPoint {
            observer_id: 1,
            x: tile_x,
            y: tile_y,
            full_radius_chunks: 3,
            reduced_radius_chunks: 8,
            aggregate_radius_chunks: 24,
        }]);
    }

    pub fn step_deterministic(
        &mut self,
        executor: Option<&mut HyperionExecutor>,
    ) -> Result<(), ChronosError> {
        let _ = self.world.step_tick(executor)?;
        Ok(())
    }

    pub fn state_hash(&self) -> u64 {
        self.world.state_hash()
    }
}

/// Bounded streaming region cache backed by `eidolith::atlas::AtlasStreamer`.
pub struct AtlasResidencyBridge {
    pub streamer: AtlasStreamer,
    pub rebaser: CameraOriginRebaser,
}

impl AtlasResidencyBridge {
    pub fn new(seed: u64, max_cache_bytes: usize, worker_count: usize) -> Self {
        let backend: Arc<dyn AtlasStorageBackend> = Arc::new(MemoryAtlasBackend::new());
        let streamer = AtlasStreamer::new(
            seed,
            1,
            worker_count,
            max_cache_bytes.max(64 * 1024),
            128,
            backend,
        );
        Self {
            streamer,
            rebaser: CameraOriginRebaser::new(256),
        }
    }

    pub fn request_visible(&mut self, rx: i32, ry: i32) -> Result<bool, AtlasError> {
        self.streamer
            .request_region(AtlasRegionKey { rx, ry }, AtlasRequestPriority::CriticalVisible)
    }

    pub fn poll_budget(&mut self, budget: usize) -> usize {
        self.streamer.poll(budget.max(1))
    }

    pub fn metrics(&self) -> AtlasMetrics {
        self.streamer.metrics.clone()
    }

    pub fn status(&self) -> AtlasStatus {
        self.streamer.status()
    }
}

/// Coupled multi-physics cell grid backed by `eidolith::entropy::EntropyWorld`.
pub struct EntropyRegionBridge {
    pub world: EntropyWorld,
}

impl EntropyRegionBridge {
    pub fn new(side: i32) -> Result<Self, EntropyError> {
        let s = side.clamp(4, 128);
        let world = EntropyWorld::new(
            s,
            s,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            128,
        )?;
        Ok(Self { world })
    }

    pub fn step(&mut self, executor: Option<&mut HyperionExecutor>) -> Result<(), EntropyError> {
        self.world.step_tick(executor)
    }

    pub fn state_hash(&self) -> u64 {
        self.world.state_hash()
    }
}

/// Macro environmental biosphere backed by `eidolith::biosphere_v2::BiosphereWorld`.
pub struct BiosphereBridge {
    pub world: BiosphereWorld,
}

impl BiosphereBridge {
    pub fn new(seed: u64, width: i32, height: i32) -> Self {
        Self {
            world: BiosphereWorld::new(seed, width, height, BioBoundary::Closed, 64, 16),
        }
    }

    pub fn step(&mut self) -> BiosphereStepStats {
        self.world.step_tick()
    }

    pub fn state_hash(&self) -> u64 {
        self.world.state_hash()
    }
}

/// Unified TITANHEART runtime bundling EIDOLITH AION subsystems under one owner.
pub struct TitanheartRuntime {
    pub nexus: NexusCapabilityBridge,
    pub governor: AegisGovernorBridge,
    pub oracle: OracleTelemetryBridge,
    pub chronos: ChronosSchedulerBridge,
    pub atlas: AtlasResidencyBridge,
    pub biosphere: BiosphereBridge,
    pub entropy: EntropyRegionBridge,
    pub executor: Option<HyperionExecutor>,
}

impl TitanheartRuntime {
    pub fn new(seed: u64, width: i32, height: i32, mode: GovernorMode) -> Result<Self, String> {
        let nexus = NexusCapabilityBridge::initialize(seed, width, height, 1)
            .map_err(|e| format!("nexus init failed: {e}"))?;
        let governor = AegisGovernorBridge::new(mode, 256 * 1024 * 1024);
        let oracle = OracleTelemetryBridge::new(true, 256, 1)
            .map_err(|e| format!("oracle init failed: {e}"))?;
        let chronos = ChronosSchedulerBridge::new(seed, 1024)
            .map_err(|e| format!("chronos init failed: {e}"))?;
        let atlas = AtlasResidencyBridge::new(seed, 8 * 1024 * 1024, 0);
        let biosphere = BiosphereBridge::new(seed, width.clamp(16, 8192), height.clamp(16, 8192));
        let entropy = EntropyRegionBridge::new(32)
            .map_err(|e| format!("entropy init failed: {e}"))?;
        Ok(Self {
            nexus,
            governor,
            oracle,
            chronos,
            atlas,
            biosphere,
            entropy,
            executor: None,
        })
    }

    /// Enable the persistent HYPERION worker pool only when load justifies barrier overhead.
    pub fn configure_workers(&mut self, active_regions: usize, active_agents: usize) {
        let target = recommended_worker_count(
            active_regions,
            active_agents,
            self.governor.decision().worker_target,
        );
        if target > 1 && self.executor.is_none() {
            if let Ok(exec) = HyperionExecutor::new(target, 64) {
                self.executor = Some(exec);
            }
        } else if target == 1 {
            self.executor = None;
        }
    }

    /// Compute combined deterministic state hash across AION subsystems.
    pub fn state_hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        fnv1a_mix(&mut h, &self.chronos.state_hash().to_le_bytes());
        fnv1a_mix(&mut h, &self.entropy.state_hash().to_le_bytes());
        fnv1a_mix(&mut h, &self.biosphere.state_hash().to_le_bytes());
        h
    }
}
