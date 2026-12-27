# Operation Pantheon — Architecture & Specification

**Repository:** `ShamelesAbyss/DEMIURGE`  
**Branch:** `ag/operation-pantheon`  
**Save Compatibility Baseline:** `DEMIURGE v0.0.2` (`988511824518ae25d2709b4a50c03adf9a3a2bb7`)  
**Engine Reference:** `EIDOLITH v0.6.0 AION` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`, unmodified)

---

## 1. Capability Status Matrix

| Subsystem | Status | Location | Notes |
|---|---|---|---|
| **POLIS** (Multi-settlement registry, disjoint inventories, shared `TileResourceLedger`) | **Completed** | `core/src/civilization/polis.rs`, `mod.rs` | Supports founding, expansion, decline, abandonment, reoccupation, legacy `v0.0.2` migration |
| **HOMINIS** (Persistent inhabitants, 11 occupations, traits, carry bags, bonds, 6 memory banks) | **Completed** | `core/src/civilization/hominis.rs` | Physical travel, extraction, hauling, crafting, trading, building, guarding, healing |
| **LOGOS** (Compact signed Q8 Elman RNN + mandatory conventional fallback) | **Completed** | `core/src/civilization/logos.rs` | Aligned with Aliyah's `ANTHROPOS`; bit-exact `DMCV`/`DME4` neural continuation |
| **OIKONOMIA** (Conserved economy, spoilage, trade caravans, causal events) | **Completed** | `core/src/civilization/oikonomia.rs` | Cardinal BFS pathfinding honoring completed bridges; zero double-harvesting |
| **ARCHITEKTON** (17 functional buildings, 5 stages, terrain rules) | **Completed** | `core/src/civilization/architekton.rs` | `Foundation`, `Framing`, `Complete`, `Damaged`, `Abandoned` |
| **IMPERIUM** (Territory claims, 8 polity ranks, procedural heraldry) | **Completed** | `core/src/civilization/imperium.rs` | Loaded tiles only; detects contested borders |
| **CONCORDIA** (Diplomacy: trade, aid, alliance, rivalry, dispute, conflict, peace) | **Completed** | `core/src/civilization/concordia.rs` | Peaceful cooperation & trade prioritized over causal conflict |
| **MEMORIA** (Bounded dual-tier chronicle: 128 epoch + 384 recent = 512 max) | **Completed** | `core/src/civilization/memoria.rs` | 30 typed `EventKind`s with stable IDs and tick timestamps |
| **AURELIA** (`512×512` procedural civilization atlas, `tex_sel = 2`) | **Completed** | `crates/lumen_host/src/aurelia_atlas.rs` | 17 buildings × 3 states, 2 construction stages, 3 crop stages, 5 stockpiles, 4 banners, 11×9 citizen poses |
| **LUMEN II** (Day/night transitions, localized window/firelight glow, smoke wisps) | **Completed** | `crates/lumen_host/src/lumen_lighting.rs`, `titanheart_budget.rs` | Toggleable via `dm_world_set_daynight`; default `false` preserves `v0.0.2` daylight |
| **TITANHEART** (4 AEGIS profiles, 3 zoom LOD tiers, Y-depth sort, critical UI reservation) | **Completed** | `crates/lumen_host/src/titanheart_budget.rs` | `Efficiency=1024`, `Balanced=2048`, `Performance=3072`, `Overdrive=4096` |
| **OBSERVATORY** (4-tab Settlement + Citizen HUD, Fold-safe `(288×220)`–`(2076×2152)`) | **Completed** | `crates/lumen_host/src/observatory_panel.rs` | Interactive tabs (`MAIN`/`ECON`/`POLIT`/`HIST`), `[NEXT]` switcher, `USE DRAIN` hint |
| **Persistence (`DME4` / `DMCV` v1)** | **Completed** | `core/src/civilization/codec.rs`, `civilization_snapshot.rs` | Transparently loads `DME1`, `DME2`, `DME3` (lossless migration), and `DME4` |
| **Transport (`DMR2`)** | **Completed** | `android/native/render_packet.hpp`, `bridge.cpp` | `DMR1` (`1024` quads) kept intact; `DMR2` adds `4096` quads, `tex_sel = 2`, `1 << 8` critical, `daylight` |
| **Multi-Region Runtime Integration** | **Interface Ready / Planned** | `core/src/civilization/surface_access.rs` | `WorldSurfaceAccess` + `MultiRegionSurface` tested; live multi-region streaming awaits Aliyah's `SurfaceRegistry` |
| **Physical Android Device Validation** | **UNMEASURED** | — | No physical Android device attached; GPU/panel FPS, battery, and thermals remain unmeasured |

---

## 2. Persistence & Wire Protocol Specifications

### Save Envelope: `DME4` (`MAX_WORLD_V4_BYTES = 558,136`)
```text
[0..4]    magic    = "DME4"
[4..6]    version  = 1 (u16 LE)
[6..8]    flags    = 0 (u16 LE)
[8..12]   lab_len  = byte length of wrapped DME2 Surface Lab + wildlife payload
[12..16]  civ_len  = byte length of wrapped DMCV v1 CivilizationState payload
[16..]    payload  = dme2_bytes || dmcv_bytes
[end-4..] crc32    = IEEE CRC-32 of preceding bytes
```
- **Backward Compatibility:** `DME1`, `DME2`, and `DME3` (`v0.0.2` baseline) remain directly loadable. `WorldView` keeps single-camp legacy mode emitting `DME3` until a second settlement is founded or `dm_world_upgrade_pantheon` is called, ensuring zero disruption to existing players and tests.
- **Transactional Upgrade:** Attempting to found a second settlement on invalid ground (`< 5` tiles apart or impassable) leaves the active `DME3` world byte-for-byte untouched.
- **Neural Persistence:** Unlike AION v0.6.0's `GNS2` codec (see [`PANTHEON_AION_EVALUATION.md`](PANTHEON_AION_EVALUATION.md)), `DMCV` v1 serializes every `LogosController`'s `hidden`, `delta`, `alleles`, `decisions`, `enabled`, and `pending` state bit-for-bit.

### Renderer Wire Protocol: `DMR2` (`kMaxBytesV2 = 327,732`)
- Keeps `DMR1` (`kHeaderBytes = 48`, `kMaxQuads = 1024`) unchanged for legacy callers.
- `DMR2` header (`52` bytes) adds `float daylight` at byte offset `48` (validated finite in `[0.05, 1.0]`).
- Foreground budget expands to `kMaxQuadsV2 = 4,096` quads (`RendererFrameMailbox.MAX_FRAME_BYTES = 328 KiB`).
- Valid `DMR2` flags strip optional `kCriticalForeground = 1 << 8` and admit base selectors `0` (solid), `1` (`u_terrain_atlas`), `2` (`u_surveyor_atlas` Aurelia `512×512`), and `1 << 12` (untextured radial particle on selector `0` only).
- **Zero Engine Patch Churn:** `android/native/patches/eidolith-foreground-particle.patch` is untouched.

---

## 3. Rendering Budgets & Visual Gallery

All procedural artwork is synthesized in pure Rust (`std` only, zero third-party assets).

| Profile | Total FG Quads | Max Citizens | Max Cosmetic FX | Critical UI Reserved |
|---|---:|---:|---:|---|
| `Efficiency` | `1,024` | `96` | `24` | Always |
| `Balanced` | `2,048` | `320` | `160` | Always |
| `Performance` | `3,072` | `768` | `360` | Always |
| `Overdrive` | `4,096` | `1,200` | `640` | Always |

Host-rendered visual evidence (synthesized directly from the real atlases and quad streams):
- [`aurelia-civilization-atlas.png`](media/pantheon/aurelia-civilization-atlas.png) — complete `512×512` procedural sprite sheet (2× nearest-neighbor upscale)
- [`settlement-progression-stages.png`](media/pantheon/settlement-progression-stages.png) — Camp → Village → Walled Stone Town → Damaged/Abandoned Ruin
- [`zoom-lod-triptych.png`](media/pantheon/zoom-lod-triptych.png) — Distant / Medium / Close zoom-dependent LOD
- [`day-night-lumen-lighting.png`](media/pantheon/day-night-lumen-lighting.png) — Noon / Dusk / Midnight with bilinear illumination and radial firelight glows
- [`observatory-hud-preview.png`](media/pantheon/observatory-hud-preview.png) — Settlement (`MAIN` tab) & Citizen Observatory cards
