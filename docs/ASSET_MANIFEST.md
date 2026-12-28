# DEMIURGE — Asset Manifest & Provenance Ledger

Machine-readable manifest: [`assets/manifest.json`](../assets/manifest.json)  
Baker & verifier: [`tools/bake_aesthera_assets.py`](../tools/bake_aesthera_assets.py)

## Chimera-Foundry Evaluation
Inspected `https://github.com/ShamelesAbyss/Chimera-Foundry` (`atelier/HANDOFF.md`, `atelier/catalog.json`, Atelier packs). Adopted its top-left coordinate origin, nearest-edge gutter extrusion, and straight-alpha conventions across all runtime AESTHERA atlases. Kept runtime rendering self-contained in deterministic Rust atlas generators for zero filler, clean Vulkan 4-slot binding, and reproducible SHA-256 verification.

## Runtime GPU Atlases (22,772,736 bytes / ~21.7 MiB GPU resident)
| Binding | Selector | Dimensions | Bytes | Generator |
| --- | --- | --- | ---: | --- |
| `u_terrain_atlas` | `1` | `448×420` | `752,640` | `crates/lumen_host/src/aesthera_terrain.rs` |
| `u_surveyor_atlas` | `2` | `2048×2048` | `16,777,216` | `crates/lumen_host/src/aesthera_atlas.rs` |
| `u_ui_atlas` | `3` | `1024×1024` | `4,194,304` | `crates/lumen_host/src/sovereign_ui_atlas.rs` |
| `u_scene_atlas` | `4` | `512×512` | `1,048,576` | `crates/lumen_host/src/celestial_atlas.rs` |

## Original Generated Source Art (`assets/art/`) & Packaged Runtime Atlases (`assets/runtime/`)
All 6 original generated studio art sheets (`demiurge_key_art_banner.jpg`, `demiurge_citadel_architecture_sheet.jpg`, `demiurge_flora_terrain_sheet.jpg`, `demiurge_mythic_fauna_sheet.jpg`, `demiurge_settlement_life_sheet.jpg`, `demiurge_painterly_ground_sheet.jpg`) are present with zero missing assets and zero commercial-game copies. Exact SHA-256 digests and dimensions are recorded in [`assets/manifest.json`](../assets/manifest.json).

- **32 sliced, anti-halo decontaminated transparent sprites**: `assets/art/sprites/*.png` (8 architecture + 8 flora/terrain + 8 mythic fauna/villagers + 8 settlement life).
- **Packaged APK runtime files (`android/tools/build-arm64.sh` + `add-apk-members.sh`)**:
  | File | Bytes | Role |
  | --- | ---: | --- |
  | `assets/runtime/aesthera_painterly_2048.png` | `4,097,271` | 2048×2048 RGBA8888 painterly atlas (`u_surveyor_atlas` slot 1; top-left 512×512 reserved empty for legacy Hearthwatch) |
  | `assets/runtime/terrain_painterly_448.png` | `320,303` | 448×420 RGBA8888 painterly terrain atlas (`u_terrain_atlas` slot 0; 16×15 tiles + 2px extruded gutters) |
  | `assets/runtime/aesthera_painterly_manifest.json` | `8,670` | Exact UV rects, pixel bounds, and aspect ratios matching `crates/lumen_host/src/painterly_atlas.rs` |
  | `assets/art/demiurge_key_art_banner.jpg` | `1,072,299` | Original 16:9 key art banner |
  - **Total packaged external media**: `5,498,543` bytes (~`5.24 MiB`, excluding `assets/manifest.json` metadata).
  - **Runtime upload path**: `AestheraAssetLoader.java` decodes straight-alpha RGBA8888 via `BitmapFactory` (`inPremultiplied = false`) and uploads into Vulkan through `ApotheosisBridge.uploadRuntimeAtlas(...)` -> `RendererHost::uploadRuntimeAtlas(...)` in `android/native/bridge.cpp` (with automatic procedural Rust fallback if an asset is absent).

## Audio Provenance
`core/src/euphonia.rs` synthesizes 100% original real-time stereo PCM (24 kHz, `i16`) — D Lydian generative music, biome ambience, spatial panning, god-power SFX, and UI tones. Zero external audio files, zero copyrighted melodies.
