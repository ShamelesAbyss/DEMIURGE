# DEMIURGE

An original god sandbox. Shape a world and watch its inhabitants respond.

**Latest release: [v0.0.1 · First Life](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.1).**
Download the signed Android ARM64 APK and matching checksum on GitHub Releases.
The [tagged source notes](docs/releases/v0.0.1.md) describe this early sandbox and
its build; the GitHub release records exact signed-artifact verification.

Pan and zoom a seeded 512×512 world. Paint terrain, rain, or fire, then step
through a 32×32 [Surface Lab](docs/M3_SURFACE_LAB.md) with local water and lava
simulation. Place grazers and prowlers, found a camp, and inspect its population
and supplies. **Backup** exports the live world; **Inspect backup** validates a
selected export without loading it. Only the active lab patch runs the local
simulation; this is not a full-map civilization simulator.

First Life links [EIDOLITH v0.4.0 LEVIATHAN](docs/M6_LEVIATHAN.md) for the
Android Vulkan renderer. The exact signed release passed a hosted Android 15
SwiftShader smoke test: visible terrain, lava edits, Home return and cold
reopen, backup export and read-only inspection, plus camp founding and rain
wetting cells. This was not a physical Fold or a performance benchmark.
Historical [code-3 smoke evidence](verification/m3-terrain/README.md) predates
the current [isolated renderer recovery](docs/M1_RENDERER_RECOVERY.md).

## Follow development

[Development builds and exact source commits](CHANGELOG.md) · [Commit history](https://github.com/ShamelesAbyss/DEMIURGE/commits/main) · [Pull requests](https://github.com/ShamelesAbyss/DEMIURGE/pulls) · [Releases](https://github.com/ShamelesAbyss/DEMIURGE/releases)

## Verify Rust

With the pinned tested Rust 1.100.1:

```sh
cargo test --locked --offline --workspace
cargo build --locked --offline --release -p demiurge-lumen-host --target aarch64-linux-android
```

The exact EIDOLITH pin is in the objective. Keep tested work on main with independent
readback, and use PRs for larger changes. Release only verified installable
APKs; never commit signing keys or credentials.

See also: [Surface physics](docs/M3_SURFACE_LAB.md), [wildlife behavior](docs/M4_WILDLIFE.md),
and [wildlife placement](docs/M4_WILDLIFE_TOOLS.md).
