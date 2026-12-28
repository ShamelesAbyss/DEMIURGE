# DEMIURGE — Operation Apotheosis Architecture

**Version:** `0.2.0-apotheosis` (`versionCode 48`)  
**Engine Baseline:** `EIDOLITH v0.6.0 AION` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`)  
**Base Source:** Pantheon v0.0.3 (`b3f40f0`) + Hearthwatch PR #143 (`2e4596d`)

## Module Map

### `demiurge-core` (`core/src/`)
| Subsystem | Module | Responsibility |
| --- | --- | --- |
| **TITANHEART** | `engine_bridge.rs` | Wires real `eidolith` v0.6.0 AION crates: `NEXUS`, `AEGIS Governor` (+ `AutoAdaptive`), `ORACLE`, `CHRONOS`, `ATLAS`, `HYPERION`, `ENTROPY`, `BIOSPHERE II`. |
| **COSMOGENESIS** | `cosmogenesis.rs` | 6 world scales (`256²`..`8192²`), 8 archetypes, 16 biomes, tectonic ridges, climate, rain-shadows, rivers, magic fields, mineral veins, RGBA cartographic previews. |
| **OMNISPHERE** | `omnisphere/` | Sparse `32×32` region residency LRU cache (`RegionCache`), cross-region double-buffered water/fire seam physics (`seam_physics.rs`), `RGN5`/`DME5` CRC-32 chunked persistence with atomic verified commits (`persistence.rs`). |
| **ANTHROPOS** | `anthropos.rs` | Unified `CORTEX` (sparse CSR Hebbian eligibility-trace networks) + `HEREDITAS` (deterministic trait inheritance) + `MNEMOSYNE` (bounded typed memories) + `BRN1`/`MNM1` codec fixing AION's `GNS2` checkpoint gap. |
| **BIOSPHERE** | `biosphere.rs` | 16-species ecosystem (herbivores, carnivores, omnivores, aquatic, flying, pollinators, scavengers, mystics), food web, pollination, scavenging, disease, extinction/recovery, Species Encyclopedia ring buffers. |
| **DIVINITY** | `divinity.rs` | 48 god powers across 5 categories (`Creation`, `Life`, `Environment`, `Cataclysm`, `Mythology`), 5 brush sizes, 3 intensity tiers, keyword search, typed `DivineVfxEvent`s. |
| **PANTHEON ASCENDANT** | `civilization/ascendant.rs` | 7 settlement eras (`NomadicCamp`..`AscendantCitadel`), 4 culture styles, 26 structures incl. 4 Wonders, organic neighborhood district planner, political systems, citizen biographies. All existing Pantheon/Hearthwatch systems preserved. |
| **EUPHONIA** | `euphonia.rs` | Allocation-free 24 kHz stereo PCM synthesizer: D Lydian adaptive music, biome ambience, storm layers, stereo-panned SFX, 5-bus volume & mute controls. |
| **Asset Manifest** | `asset_manifest.rs` | Runtime atlas metadata, dimensions, GPU byte budgets, and provenance ledger. |

### `demiurge-lumen-host` (`crates/lumen_host/src/`)
| Subsystem | Module | Responsibility |
| --- | --- | --- |
| **AESTHERA Terrain** | `aesthera_terrain.rs` | Extends `terrain_atlas.rs` with 16-biome slots `128..=136` and emissive `144..=145` without altering legacy tiles. |
| **AESTHERA Atlas** | `aesthera_atlas.rs` | `2048×2048` multi-res diorama, prop, 16-species, cultural building, hero citizen, and 64×64 landmark/wonder atlas. |
| **DIORAMA** | `diorama_scene.rs` | Sunlit 3/4 Y-sorted landmark compositor for both real Vulkan `DMR3` quads and CPU showcase previews. |
| **MORPHOS** | `morphos_anim.rs` | Sub-tile visual interpolation & zoom-dependent animation LOD (presentation-only). |
| **CELESTIAL** | `celestial_atlas.rs`, `celestial_fx.rs` | `512×512` VFX decal atlas, Dawn/Noon/Sunset/Night/Storm/Eclipse palettes, weather particles, cloud shadows, AION shader FX bits `9..=16`. |
| **SOVEREIGN UI** | `sovereign_ui_atlas.rs`, `sovereign_ui.rs` | `1024×1024` icon atlas, compact expandable 5-category dock, Fold-responsive scaling, live **SYNAPSE Neural Observatory** meter HUD. |
| **FFI & DMR3** | `apotheosis_ffi.rs` | `ApotheosisSession`, `DMR3` packet builder, C ABI exports alongside intact `dm_world_*` Pantheon/Hearthwatch surface. |

### Android & Native Bridge (`android/`)
- **`render_packet.hpp`**: Adds `DMR3` (`sky_top_argb`, `sky_horizon_argb`, `daylight`, `bg_quads` ≤ 2048, `fg_quads` ≤ 4096, `tex_sel 0..=4`, FX bits `9..=16`) alongside intact `DMR1`/`DMR2` decoders.
- **`bridge.cpp`**: Uploads **all 4 GPU atlases** into `DirectVulkanRenderer` and exposes `ApotheosisBridge` JNI entry points.
- **Java Host**: `ApotheosisBridge.java`, `EuphoniaAudioEngine.java` (background `AudioTrack` stream), `AegisTelemetryBridge.java` (`PowerManager` thermal/memory telemetry), `SovereignMenus.java` (Cosmogenesis creator w/ live preview, searchable power library, AEGIS & audio settings).
