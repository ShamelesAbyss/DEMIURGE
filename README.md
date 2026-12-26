# DEMIURGE

A private, original god sandbox. Shape a world and watch its inhabitants respond.

The new game is tracked here. The [development objective](docs/OBJECTIVE.md)
sets the scope: Rust simulation, EIDOLITH Vulkan, code-generated visuals,
and Android ARM64 first.

**Current milestone:** [editable terrain candidate](docs/M3_TERRAIN_TOOLS.md).
Pan a seeded 512×512 climate world, select a procedural Vulkan terrain tool,
and paint the world. Android autosave routes through the Rust sparse-edit
schema. The [earlier device smoke](docs/M1_ANDROID_RESULT.md) verified Vulkan
pixels and drag but caught a black-screen return from Home. This build's
terrain tools, foreground recovery and autosave still need Android
verification. There is no owner-installable release yet.

## Verify Rust

With the pinned tested Rust 1.100.1:

```sh
cargo test --locked --offline --workspace
cargo build --locked --offline --release -p demiurge-lumen-host --target aarch64-linux-android
```

The exact EIDOLITH pin is in the objective. Keep tested work on private main
with independent readback. Publish only verified installable builds as private
releases; never commit signing keys or credentials.

The latest source also builds a [Surface Lab](docs/M3_SURFACE_LAB.md): step a
bounded water/lava/fire experiment directly on the terrain. It is a separate
untested package, not the frozen terrain-tools device test.

The newest source adds [wildlife](docs/M4_WILDLIFE.md) to that experiment.
STEP advances actual forage, motion, and hunting; the renderer uses original
code-generated grazer and prowler poses.

[Wildlife placement](docs/M4_WILDLIFE_TOOLS.md) adds Grazer and Prowler tools:
start with a single creature on safe ground or add to an existing experiment.
STEP advances the experiment. This source build has not been tested on a phone.

[Surface Lab time controls](docs/M4_LAB_TIME.md) let the lab run at its own
fixed rate or pause for individual steps. That Android build is not device-tested.
