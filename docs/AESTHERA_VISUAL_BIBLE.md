# AESTHERA — DEMIURGE Visual Bible (Operation Apotheosis)

## Creative Vision & Original Identity
DEMIURGE's visual identity blends **sunlit mythic diorama craft**, ancient stone masonry, living natural valleys, and celestial grandeur — inspired directly by ShamelesAbyss's uploaded vision direction while remaining 100% original (zero assets or layouts copied from commercial games).

## Lighting & Atmosphere Grammar
- **Primary Key Light**: Warm golden sunlight from the **upper-left** (`dx = -0.58, dy = -0.62`).
- **Cast Shadows & Occlusion**: Cool slate-blue soft shadows anchored to the **lower-right** (`[12, 18, 28, 125..145]`).
- **Atmospheric Moods** (`celestial_fx.rs` & `diorama_scene.rs`):
  - **Dawn** — Soft amber rim wash & cool blue hollows.
  - **Sunlit Noon** — Crisp emerald/olive meadows, turquoise-cobalt rivers, warm limestone, ivory peaks.
  - **Golden Sunset** — Warm burnt-gold wash with lengthened shadow contrast.
  - **Starry Night** — Deep indigo wash, glowing settlement windows, firelight, embers, relic stars.
  - **Storm Rain / Winter Snow** — Drifting clouds, streaks/flakes, dimmed horizon contrast.
  - **Astral Eclipse** — Dark violet-black corona veil with amber horizon ring.

## Core Palette & Material Language
| Material | Sunlit Highlight | Midtone | Cool Shadow |
| --- | --- | --- | --- |
| Valley Meadow | `#96B24C` | `#5E8E3A` | `#3A5E2C` |
| Broadleaf Oak | `#86B646` | `#4A8A36` | `#284C24` |
| Alpine Spruce | `#3D6E42` | `#285432` | `#163022` |
| Deep Cobalt River | `#3A94B8` | `#226098` | `#143458` |
| Whitewater Foam | `#EAF8FF` | `#B6E0E8` | `#5C9EC0` |
| Terracotta Roof | `#C86442` | `#AC4830` | `#6E2C20` |
| Royal Cobalt Roof | `#4C84CA` | `#346CA8` | `#1E4470` |
| Warm Limestone / Marble | `#E8E2D0` | `#C2BAAE` | `#7E7B78` |
| Sunlit Road | `#D6C296` | `#C2B084` | `#92805C` |
| Alpine Snow Peak | `#F4F8FC` | `#C6D8E8` | `#8AA8C4` |

## Runtime Multi-Resolution Atlas Architecture (21.7 MiB GPU Resident)
1. **`u_terrain_atlas` (selector 1 — `448×420`)**: 240 slots (`24×24 + 2 px` extruded gutter). Preserves 100% of Pantheon v0.0.3 & Hearthwatch snow-drift, shoreline, meadow, canopy, and ash slots while adding 16-biome slots `128..=136` and EIDOLITH emissive slots `144..=145` (`AetherGrove`, `CrystalSteppe`).
2. **`u_surveyor_atlas` (selector 2 — `2048×2048`)**: Preserves legacy AURELIA `512×512` quadrant verbatim; adds `32×32` flora/props (4 growth stages), `32×32` × 4-frame animations for all 16 BIOSPHERE species, `48×48` cultural architecture across 4 palettes (`Solarian`, `Boreal`, `Duneclad`, `Astral`), `48×48` expressive directional hero citizens, `48×48` diorama landmarks (cottages, arched bridges, marble ruins, snow peaks, cliff waterfall, oak/spruce groves, Stone Colossus, Horned Titan, Crimson Drake, Sapphire Wyvern, Armored Mammoth), and `64×64` hero landmarks (Octagonal Walled Citadel, Cliffside Alpine Castle, 4 Monumental Wonders).
3. **`u_ui_atlas` (selector 3 — `1024×1024`)**: 48 distinct `32×32` god-power icons grouped by category color, 5 category emblems, bronze/gold celestial frames.
4. **`u_scene_atlas` (selector 4 — `512×512`)**: 16 VFX decals (glow orb, meteor, lightning, tornado, tsunami, blessing halo, blight miasma, cloud shadow, water caustic, ember, snowflake, rain streak, eclipse corona, aether ring, smoke, relic star).

## Original Generated Studio Art (`assets/art/`) & Baked Runtime GPU Atlases (`assets/runtime/`)

### AESTHERA III — Painterly Evolution (Beyond Blocky Pixels)
To capture DEMIURGE's full sunlit 3/4 overhead mythic diorama identity without blocky tile edges, AESTHERA III ships **6 original hand-painted studio art sheets**, **32 clean isolated transparent sprites** (`assets/art/sprites/*.png`, anti-halo edge-color dilated via `tools/bake_aesthera_assets.py`), and **baked runtime GPU PNG atlases** uploaded directly into EIDOLITH Vulkan via `AestheraAssetLoader.java` -> `ApotheosisBridge.uploadRuntimeAtlas(...)`:

- **`assets/art/demiurge_key_art_banner.jpg`** (`1,072,299` bytes) — Official DEMIURGE title & menu vista (no text overlaid).
- **`assets/art/demiurge_citadel_architecture_sheet.jpg`** (`582,259` bytes) — 8 sprites: `walled_citadel`, `cliff_castle`, `terracotta_cottage`, `cobalt_cottage`, `stone_bridge`, `marble_ruins`, `watchtower`, `sun_spire_wonder`.
- **`assets/art/demiurge_flora_terrain_sheet.jpg`** (`689,123` bytes) — 8 sprites: `oak_grove`, `alpine_spruce`, `snow_peaks`, `cliff_waterfall`, `marble_obelisk`, `meadow_flowers`, `aether_crystal`, `river_willow`.
- **`assets/art/demiurge_mythic_fauna_sheet.jpg`** (`644,849` bytes) — 8 sprites: `stone_colossus`, `horned_titan`, `crimson_drake`, `sapphire_wyvern`, `tundra_mammoth`, `canopy_stag`, `dusk_prowler`, `villagers`.
- **`assets/art/demiurge_settlement_life_sheet.jpg`** (`710,423` bytes) — 8 sprites: `farmstead`, `watermill`, `market_square`, `harbor_pier`, `gatehouse`, `aether_sanctum`, `aqueduct`, `blacksmith`.
- **`assets/art/demiurge_painterly_ground_sheet.jpg`** (`969,977` bytes) — 8 seamless hand-painted gouache ground material swatches (emerald meadow, olive highland, snowy alpine limestone, turquoise-cobalt river foam, cobblestone road, mossy fern forest floor, golden pebbled shore, shimmering Aether meadow).

### Runtime GPU Packages (`assets/runtime/`)
- **`aesthera_painterly_2048.png`** (`4,097,271` bytes, `2048×2048` RGBA8888): All 32 painted sprites packed at `256×256`–`512×512` (8 hero blocks + 24 detail slots) with 6px anti-halo bleed gutters; **top-left `512×512` strictly reserved empty** so legacy Hearthwatch sprites merge intact on upload to `u_surveyor_atlas` (slot 1). Exact UV & aspect table mirrored in `crates/lumen_host/src/painterly_atlas.rs`.
- **`terrain_painterly_448.png`** (`320,303` bytes, `448×420` RGBA8888): All 16 biomes and transition slots painted with Lanczos-sampled gouache crops from `demiurge_painterly_ground_sheet.jpg` and 2px extruded gutters (`u_terrain_atlas`, slot 0).
- **`aesthera_painterly_manifest.json`** (`8,670` bytes): Exact normalized UV rectangles, pixel bounds, and aspect ratios.

### Showcase Gallery (`docs/media/apotheosis/`)
*Note: All showcase images below are CPU-composited studio previews rendered from the exact 32 baked sprites and 8 gouache terrain swatches — **not** on-device Pixel 10 Pro Fold Vulkan screenshots (`UNMEASURED`).*
- `00_demiurge_painterly_hero_vista.png` (`4,521,325` bytes) — 1920×1080 sunlit living-world diorama (clean unlabelled twin saved as `00_demiurge_diorama_studio_showcase.png`).
- `01_before_pantheon_vs_after_painterly.png` (`2,460,416` bytes) — Split comparison: blocky low-res tile grid vs AESTHERA III painterly diorama.
- `02_painterly_lighting_moods.png` (`4,471,870` bytes) — 2×2 quad: Dawn, Sunlit Noon, Golden Sunset, Starry Night with additive warm hearths/lanterns & Aether glow.
- `03_painterly_powers_and_weather.png` (`4,338,586` bytes) — 2×2 quad: Meteor Cataclysm, Divine Aegis Sanctuary Dome, Tempest Rain & Lightning, Astral Eclipse.
- `04_painterly_atlas_2048_preview.png` (`2,581,828` bytes) — Contact preview of the actual packaged `aesthera_painterly_2048.png` GPU runtime atlas.
