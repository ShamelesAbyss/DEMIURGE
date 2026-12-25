# DEMIURGE

A private, original god sandbox. Shape a world and watch its inhabitants respond.

The new game is tracked here. The [development objective](docs/OBJECTIVE.md)
sets the scope: Rust simulation, EIDOLITH Vulkan, code-generated visuals,
and Android ARM64 first.

**Current milestone:** native terrain view. The Android host submits a bounded
window of the seeded 512×512 climate map and nine Rust-generated terrain
textures through EIDOLITH LUMEN. It builds for ARM64, but the terrain view and
its foreground fix still need Android device verification. The earlier
[Vulkan smoke](docs/M1_ANDROID_RESULT.md) proved visible pixels and drag,
and caught a black-screen return from Home. No playable release yet.

## Verify Rust

With the pinned tested Rust 1.100.1:

```sh
cargo test --locked --offline --workspace
cargo build --locked --offline --release -p demiurge-lumen-host --target aarch64-linux-android
```

The exact EIDOLITH pin is in the objective. Keep tested work on private main
with independent readback. Publish only verified installable builds as private
releases; never commit signing keys or credentials.
