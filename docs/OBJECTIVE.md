# DEMIURGE · Development objective

Canonical repository: [ShamelesAbyss/DEMIURGE](https://github.com/ShamelesAbyss/DEMIURGE), public. This is the new game; the original workspace is retired and is not a delivery dependency. Do not delete any old files that later reappear or treat their history as this game's main branch.

Build an original native god-sandbox with WorldBox-like functional breadth:
terrain creation, autonomous creatures and settlements, emergent civilizations,
readable war and diplomacy, and expressive player powers. Do not copy its
art, code, audio, branding, layouts or other distinctive expression.

## Non-negotiables

- Rust owns world state, simulation, pathfinding, procedural assets, save formats
  and render inputs. GLSL 450 → SPIR-V. EIDOLITH's Vulkan renderer is mandatory.
  Its existing C++17 Android worker and thin JNI/Java surface/input glue are
  platform integration, not separate gameplay or a second renderer.
- Android ARM64 first, with pan, pinch and foldable lifecycle testing.
  Windows desktop can use EIDOLITH-supported surfaces and winit once that host
  exists. Do not introduce an independent ash/vulkano renderer simply to demo.
- Zero external visual assets. No images, atlas files, fonts, pre-made textures
  or sprite sheets in releases. Synthesize RGBA atlases, bitmap glyphs and
  animation frames in Rust, or use GLSL. Render UI with code-generated glyphs and
  icons. Upstream shader source/compiled code is not an asset library.
- Use data-oriented bounded work and spatial partitioning; target 10,000
  simultaneous units, but publish measured active-agent counts and real device
  results, not a promise or a frame counter mislabeled as panel FPS.
- Source, shaders, tools, tests, documentation, and release evidence belong in
  this GitHub repository. Push and independently read back tested
  milestones. Publish tested APKs, checksums and release notes when ready. Label source-only previews explicitly. No secrets, signing keys, build caches, or private credentials in Git.
  Keep source and qualified artifacts backed up outside any one cloud checkout. Never incur paid testing without build-specific approval.

## Workspace and dependency boundary

| Component | Purpose | Dependencies |
| --- | --- | --- |
| `core/` / `demiurge-core` | Seeded terrain, Surface Lab physics and powers, saved state, wildlife and camp economy; future population and diplomacy | Rust standard library |
| `crates/lumen_host/` / `demiurge-lumen-host` | Rust camera/projection, deterministic procedural atlas buffers, plain C ABI for Android host | Rust standard library; game data only through Rust interfaces |
| `android/native/` | JNI adapter to EIDOLITH LUMEN's Android Vulkan worker | Android NDK, Vulkan loader, public pinned EIDOLITH |
| `android/app/` | Java Activity, SurfaceView and gesture/lifecycle dispatch | Android SDK; no separate UI/graphics framework |
| `android/tools/`, `verification/` | Reproducible package builds and bounded verification | Pinned tools with documented requirements |

Current main pins the EIDOLITH v0.6.0 AION renderer at
[2fd856309ec4ab59da8cbd4d62896404790d1c62](https://github.com/ShamelesAbyss/EIDOLITH/tree/2fd856309ec4ab59da8cbd4d62896404790d1c62). Clockwork remains a separately pinned v0.5.0 NOOSPHERE candidate.
First Life remains on v0.4.0 LEVIATHAN
([df648a1e032a4903f7773ceb5f142f5d1baca695](https://github.com/ShamelesAbyss/EIDOLITH/tree/df648a1e032a4903f7773ceb5f142f5d1baca695)).
The updated renderer pin does not enable AION's simulation modules or move gameplay
authority out of DEMIURGE. Add capabilities through explicit, independently verified adapters.
Keep engine source upstream and preserve license and attribution. Build with
an explicit tested stable Rust version and record it in release evidence.
Start with actual LUMEN instanced quads. Treat its 128×128 visible window as
a submission limit, not the maximum simulation map size.

## Milestones and gates

1. **Vulkan foundation.** The Android host creates a real surface and calls the
   pinned EIDOLITH swapchain/GLSL pipeline to draw one procedurally textured
   quad. Rust pan and focal zoom change its placement and scale. Compile and
   package ARM64. Verify actual pixels and current-generation Vulkan proof on a
   device; exercise surface resize and resume before declaring the gate done.
2. **Procedural atlas and world map.** Generate terrain water/land/snow/lava
   cells, procedural structures and vegetation atlases, coherent layered
   elevation/moisture/temperature and a deterministic, larger chunked map.
   Pixel water motion on GPU is visual only; Rust remains authoritative.
3. **God tools and cellular systems.** Gesture/mouse-to-tile mapping, terrain
   and life brushes, rain, evaporation, fire, lava and cooling, plus
   destructive sandbox powers with original visuals. Add pause, 1×, 2×, 5×
   and fast mode, procedural toolbar, inspector and replay/save.
4. **Instanced entities and civilizations.** Code-generated idle/walk wildlife
   and fictional peoples, bounded unit updates, gathering, inventories,
   houses, village borders, population growth, diplomacy and war. Verify
   accounting and deterministic runs across seeds before scaling.

Keep headless tests green while moving through end-to-end gates. Static
inspection is not presentation proof. No uncaptured device performance claims.

## Current implementation boundary

- **Released:** First Life v0.0.1, signed Android ARM64 with a single active
  32 × 32 Surface Lab on an editable 512 × 512 map. Its hosted Android smoke
  is not a physical Fold or performance result.
- **Integrated on main, not released:** Meteor, nine-material terrain palette,
  adjustable brush footprint, direct Lab speed, detached seeded world copies,
  read-only recovery and world inspection, and real camp resource behaviors.
  Clockwork code 41 passed unsigned static ARM64 packaging under the new
  renderer pin. A native First Life fixture retained exact save and next-Step
  bytes; signed in-place Android upgrade remains a separate gate.
- **Groundwork only:** host probes for persistent regions and adaptive agents
  are not production population, diplomacy, war, or Android neural features.
  Evaluate new engine capabilities as explicit consumers of real DEMIURGE
  state before any runtime adoption. Do not add a duplicate authority or
  silently alter save behavior merely to claim integration.

## Production content targets

- **Procedural library:** deep/shallow ocean, sand, plains, forest, hills,
  mountains, snow and lava with distinct code-generated tiles. Generate trees,
  bushes, ores, campfires, tents, houses, docks, watchtowers and castles. Add
  idle/walk sprites for humans, elves, orcs, dwarves, wolves, sheep and bears;
  use original silhouettes and motifs. Generate a 5×7 or 8×8 bitmap typeface
  and icons. Tint banners and territory in shaders.
- **World physics:** 256² and 512² candidate simulation sizes, with bounded
  viewport windows. Use layered coherent elevation/moisture/temperature.
  Fire consumes available fuel and leaves ash; lava flows, ignites fuel and
  cools against water; heat evaporates water, rain replenishes moisture and
  vegetation regrows. Keep CPU rules deterministic and camera-independent.
- **People and societies:** age, health, hunger, heritable traits, inventory,
  kingdom, and roles such as farmer, woodcutter, miner, soldier and leader.
  Consume real wood, stone and gold for village growth; visualize territory.
  Alliances, wars and settlement changes should follow actual units and resources.
- **Player controls:** pan/pinch and desktop drag/scroll/WASD; tile, circle and
  scattered brushes; raise/lower, water, sand, soil, mountains and lava; spawn
  people and wildlife; rain, fire, lightning, meteors, tornadoes and fictional
  blast effects. Distinguish gestures from painting and confirm world-scale
  destructive edits. Give world observers clear pause/speed controls and a
  compact procedural toolbar plus unit/kingdom inspector.


## Nine-biome art plan

All nine material choices are present in the main terrain palette. Rendering
quality still develops per family, using original procedural artwork and
camera-independent variation from real terrain. Never change simulation
because an art variant was chosen.

| Material | Visual target |
| --- | --- |
| Deep ocean | Dark broad ribbons with sparse surface highlights. |
| Shallow ocean | A brighter shelf and near-shore ripples; keep depths distinct. |
| Sand | Fine dry grain and connected wet bands through corners and sandbars. |
| Plains | Varied meadow marks with clear sightlines for units and brushes. |
| Forest | Distinct canopy clusters and age silhouettes. |
| Hills | Seeded contour terraces that read below mountain height. |
| Mountains | Angular rock faces and stronger profiles than hills. |
| Snow | Soft drifts with exposed rock and readable actor contrast. |
| Lava | Bright heat seams, clearly distinct from fractured cooled stone. |

Test each family against the same seeded native crop and unchanged control tile.
Preserve unrelated atlas bytes, terrain/light packets and save authority.
Label CPU replays as host evidence; require separate device pixel, touch,
fold and performance verification before making those claims.
