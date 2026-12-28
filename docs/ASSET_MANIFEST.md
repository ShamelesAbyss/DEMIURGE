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

## Original Generated Source Art (`assets/art/`)
- `assets/art/demiurge_key_art_banner.jpg` — Original key art vista (16:9).
- `assets/art/demiurge_citadel_architecture_sheet.jpg` — 2×4 architectural sheet sliced into 8 transparent PNGs in `assets/art/sprites/`: `walled_citadel`, `cliff_castle`, `terracotta_cottage`, `cobalt_cottage`, `stone_bridge`, `marble_ruins`, `watchtower`, `sun_spire_wonder`.
- Note: Mythic fauna & flora AI sprite sheets hit transient server HTTP 503 capacity errors; complete procedural 3/4 artwork for all 16 species, Stone Colossus, Horned Titan, Crimson Drake, Sapphire Wyvern, Armored Mammoth, oak/spruce groves, cliffs, and snow peaks is built directly into `aesthera_atlas.rs`.

## Audio Provenance
`core/src/euphonia.rs` synthesizes 100% original real-time stereo PCM (24 kHz, `i16`) — D Lydian generative music, biome ambience, spatial panning, god-power SFX, and UI tones. Zero external audio files, zero copyrighted melodies.
