# Operation Pantheon — Integration Handoff for Aliyah

**From:** Operation Pantheon (`ag/operation-pantheon`)  
**To:** Aliyah (Terrain, Environmental Simulation, God Powers, `DIVINITY`, `SurfaceRegistry`, `ANTHROPOS`)

Operation Pantheon was engineered to **coexist cleanly** beside your active terrain, Surface Lab, god-power, and multi-region work without overwriting or reverting any of your files.

---

## 1. Zero-Conflict Touchpoints

- **`u_terrain_atlas` (`binding 0`, `tex_sel = 1`, `448×420`):** Untouched. All biome, shoreline, weather overlay, wildlife, and legacy camp sprites stay exactly where they are.
- **`u_surveyor_atlas` (`binding 1`, `tex_sel = 2`, `512×512`):** Claimed by `crates/lumen_host/src/aurelia_atlas.rs` for Operation Pantheon's procedural civilization atlas (17 buildings × 3 states, construction stages, crop stages, stockpiles, banners, 11×9 citizen poses).
- **`android/native/patches/eidolith-foreground-particle.patch`:** Completely untouched. `DMR2` builds strictly inside the existing patched renderer's capabilities (`selector` `0`/`1`/`2`, `kQuadFlagCritical = 1 << 8`, `kQuadFlagParticle = 1 << 12` on selector `0`).
- **Legacy `DME1`–`DME3` & `DMR1`:** 100% preserved. All 144 pre-existing `demiurge-lumen-host` tests and all `m1-*` / `m4-save` verification suites pass with zero behavior regressions on existing saves.

---

## 2. Clean Integration Seams

### A. Connecting `SurfaceRegistry` (`experiment/omnisphere-surface-registry`)
Implement `demiurge_core::civilization::surface_access::WorldSurfaceAccess` on your `SurfaceRegistry`:
- `is_loaded(x, y)` → report `true` **only** for resident regions.
- `live_tile(x, y)` / `baseline_tile(x, y)` / `baseline_biome(x, y)` → return `None` for unloaded tiles.
- `CivilizationState` never claims territory, routes citizens, or harvests resources from unloaded regions. `MultiRegionSurface` already demonstrates this seam in `civilization_grand_trials.rs`.

### B. Aligning `LOGOS` with `ANTHROPOS` (`experiment/anthropos-fixed-allele`)
`core/src/civilization/logos.rs` uses the exact same signed fixed-point **Q8** (`i16`, `-256..=256`) Elman recurrent structure and heritable `OutputAlleles` convention as `ANTHROPOS` so both initiatives share one unified neural architecture rather than competing frameworks.
- `LogosController` is serialized bit-for-bit inside `DMCV` v1 / `DME4` (bypassing AION `GNS2`'s dropped `GenesisConfig` issue documented in [`PANTHEON_AION_EVALUATION.md`](PANTHEON_AION_EVALUATION.md)).
- Toggle neural vs conventional fallback at runtime via `dm_world_set_logos_neural(world, 0 | 1)`.

### C. UI Coexistence (`OBSERVATORY` & `DIVINITY`)
- `crates/lumen_host/src/observatory_panel.rs` occupies the same compact top-band anchor as `camp_panel.rs` (`(288×220)` through `(2076×2152)`) and automatically defers to `terrain_toolbar`, keeping the bottom god-power bar and center world view unobstructed.
- When a legacy camp is upgraded into `DME4`, the Observatory exposes `MAIN`, `ECON`, `POLIT`, and `HIST` tabs plus `[NEXT]` settlement cycling and citizen inspection, and preserves your cyan `USE DRAIN` hint whenever a settlement site is flooded.

### D. Persistence & Android Bounds
- `TerrainStore.MAX_PAYLOAD_BYTES` and `bridge.cpp` `kMaxSnapshot` are aligned at `558,136` bytes (`MAX_WORLD_V4_BYTES`).
- `WorldBackup.isSnapshot` accepts `DME1`, `DME2`, `DME3`, and `DME4`.
- `RendererFrameMailbox.MAX_FRAME_BYTES` is `328 * 1024` (`335,872` bytes) to carry `DMR2` (`327,732` bytes max).
- `dm_inspect_backup` JNI output buffer in `bridge.cpp` is expanded from `256` to `1024` bytes for multi-settlement summaries.

---

## 3. Recommended Next Integration Steps
1. Wire `SurfaceRegistry` → `WorldSurfaceAccess` once multi-region streaming stabilizes on `main`.
2. Add native Android UI toggles for `dm_world_set_render_profile`, `dm_world_set_daynight`, `dm_world_upgrade_pantheon`, and `dm_world_set_logos_neural` inside `DIVINITY` settings.
3. Capture physical Fold/phone GPU frame timing, battery drain, and thermal telemetry using `ORACLE` (`present_fps` remains **`UNMEASURED`** until device testing completes).
