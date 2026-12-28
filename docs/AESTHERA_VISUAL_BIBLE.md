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

## Original Generated Studio Art (`assets/art/`)
- `demiurge_key_art_banner.jpg` — Official DEMIURGE title & menu vista (no text overlaid).
- `demiurge_citadel_architecture_sheet.jpg` — 2×4 architectural reference sheet sliced cleanly into 8 transparent PNGs in `assets/art/sprites/`.
