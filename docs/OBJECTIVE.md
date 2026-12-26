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
- Original procedural art is the default and fallback. Synthesize atlases,
  glyphs, icons and animation frames in Rust or GLSL; do not use third-party
  stock. Selected Chimera Foundry runtime assets are in-house art and may be
  integrated only within the owner's approved scope for public redistribution,
  with a pinned source and recorded provenance. Do not import promotional
  previews as runtime art.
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
| `core/` / `demiurge-core` | Seeded terrain, Surface Lab physics and powers, save state, wildlife, and camp economy; future population and diplomacy | Rust standard library |
| `crates/lumen_host/` / `demiurge-lumen-host` | Rust camera/projection, deterministic procedural atlas buffers, plain C ABI for Android host | Rust standard library; game data only through Rust interfaces |
| `android/native/` | JNI adapter to EIDOLITH LUMEN's Android Vulkan worker | Android NDK, Vulkan loader, public pinned EIDOLITH |
| `android/app/` | Java Activity, SurfaceView and gesture/lifecycle dispatch | Android SDK; no separate UI/graphics framework |
| `android/tools/`, `verification/` | Reproducible package builds and bounded verification | Pinned tools with documented requirements |

EIDOLITH v0.4.0 LEVIATHAN is pinned at
[df648a1e032a4903f7773ceb5f142f5d1baca695](https://github.com/ShamelesAbyss/EIDOLITH/tree/df648a1e032a4903f7773ceb5f142f5d1baca695).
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

- **Released:** First Life v0.0.1, signed Android ARM64, one active 32 × 32 Surface
  Lab on the editable 512 × 512 map. Hosted Android Vulkan is verified on that
  exact release; physical Fold and sustained performance are not measured.
- **Integrated in the Starfall draft, not shipped:** authoritative Meteor,
  detached seeded world copies with separate activation, and food salvage under
  fire threat. The First Life fixture reopens byte-for-byte and advances one
  exact Step on the native host. Code 39 is an unsigned static package only.
- **Isolated or pending:** terminal Living Terrain probes, multi-region
  simulation, adaptive agent experiments, and wider settlement systems. Do not
  count a headless experiment or CPU replay as an Android feature or presentation
  result. Signed in-place upgrade and device smoke are separate release gates.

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

These are production targets, not a claim that all nine are finished. Keep the
original visual vocabulary procedural and readable before adding density or
animation. Let seeded elevation, moisture and neighboring tiles guide variation;
do not let an art-only choice affect traversal, yields, or checkpoint bytes.

| Material family | Readable visual direction |
| --- | --- |
| Deep ocean | Dark broad ribbons with sparse surface highlights. |
| Shallow ocean | Brighter shelf edges and near-shore ripples; keep depth distinct. |
| Sand | Fine dry grain and connected wet bands at shallow corners and sandbars. |
| Plains | Low grassy flecks and open sightlines for figures and tools. |
| Forest | Varied canopy clusters and age silhouettes, not a repeating tile stamp. |
| Hills | Seeded contour terraces that read below mountain height. |
| Mountains | Angular rock faces and short highlights with a stronger profile than hills. |
| Snow | Soft drifts with small exposed rock gaps; keep actors readable on pale ground. |
| Lava | Bright heat seams separated from dull, fractured cooled stone. |

Ship and verify families incrementally. Capture a named seeded crop and an
unchanged neighboring control from the native packet; preserve unrelated atlas
bytes and require replay under compact and expanded layouts. Label CPU replays
as such. Android pixel evidence, touch sizing, fold transitions and performance
are separate checks; do not promote a family based only on a concept image.
