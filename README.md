# DEMIURGE

A private, original god sandbox. Shape a world and watch its inhabitants respond.

The new game is tracked here. The [development objective](docs/OBJECTIVE.md)
sets the scope: Rust simulation, EIDOLITH Vulkan, code-generated visuals,
and Android ARM64 first.

**Current milestone:** Vulkan foundation. The Rust core has tested seeded
terrain, water editing, atlas-ID projection and portable terrain snapshots.
The Rust Android bridge layer adds bounded pan, focal zoom and a procedural
single-tile atlas. The [Android host](android/tools/README.md) builds and
passes [static APK checks](docs/M1_BUILD_EVIDENCE.md). Android rendering
and gameplay are not yet verified; there is no playable release.

## Verify Rust

With the pinned tested Rust 1.100.1:

```sh
cargo test --locked --offline --workspace
cargo build --locked --offline --release -p demiurge-lumen-host --target aarch64-linux-android
```

The exact EIDOLITH pin is in the objective. Keep tested work on private main
with independent readback. Publish only verified installable builds as private
releases; never commit signing keys or credentials.
