# PROMETHEUS Worldseed · Android build 49

Runtime and native Vulkan source pin: [EIDOLITH v0.7.0 PROMETHEUS](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.7.0), `6851ad796e3737eb67159230f6e91e65a071a9bf`.
NEXUS's compatible protocol version is still 0.6; do not use it as the engine
release label. The APK notice and ORACLE source revision identify the exact pin.

## Where the systems belong

| System | DEMIURGE integration |
|---|---|
| CHRONOS, ATLAS, AEGIS, ENTROPY, NEXUS, ORACLE | Existing TITANHEART simulation clock, region residency, governor, environmental fields, capability validation and profiler now build against the new tag. |
| GENESIS and BIOSPHERE | Existing ecology and simulation are preserved. No resident or save-schema reset. |
| LUMEN II | Android stays on the existing 2D Vulkan path and shader ABI. The downstream foreground-particle patch is checked against the new tag's byte-identical LUMEN inputs. |
| FLORA, MORPHOS, ICONOGRAPH | Host bake for two Aether Grove Lantern Caps. The Android runtime chooses a pre-baked texture based on live biome, moisture, fertility, water and hazard state. |
| ARGUS, DAEDALUS | Offline silhouette and edge-clipping gate; per-variant seed and input specs recorded in the atlas manifest. |
| CHROMA | Custom seamless ground materials are not enabled in this build. The next safe insertion point is the host terrain atlas bake, never the phone frame loop. |
| ANIMA | Not enabled in this build. For Mycelith, bake directional clips with ground contact markers and validate them before connecting to BIOSPHERE actors. |
| SONORA | Not enabled in this build. Use original offline modal cues in EUPHONIA rather than introducing a second Android mixer. |

No extra runtime texture slot, procedural tracing on Android, or save schema change.
No new physical device FPS claim.

## Reproduce the grove assets

From a Git checkout containing the Apotheosis base commit, with Python Pillow
13.0.0 and Rust 1.100.1:

```sh
cargo +1.100.1 run --locked --release -p demiurge-prometheus-forge -- local-build/prometheus-grove
python tools/pack-prometheus-grove.py local-build/prometheus-grove
```

The packer reads the original atlas from the pinned Apotheosis commit and
refuses to overwrite occupied pixels. Both 124px images have 2px extruded
gutters and are placed in unused space in the existing 2048px texture. The
approved shipside PNGs are committed so APK builds need neither Pillow nor the
PROMETHEUS authoring crate. The custom launcher art is an Android vector,
not a texture or a changed signing identity.

## Verify

- Rust suite: `cargo +1.100.1 test --locked --workspace`.
- The live DMR3 test checks the young and mature UVs and that neither is
  emitted after flooding. Existing DME5 cold reopen checks still run.
- APK package verification checks pinned shader bytes, declared engine
  revision, atlas digests and the manifest's custom launcher icon.
- Physical Fold Vulkan rendering, save upgrade and icon appearance remain
  separate release checks.
