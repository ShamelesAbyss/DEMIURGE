# DEMIURGE

An original god sandbox. Shape a world and watch its inhabitants respond.

The new game is tracked here. The [development objective](docs/OBJECTIVE.md)
sets the scope: Rust simulation, EIDOLITH Vulkan, code-generated visuals,
and Android ARM64 first.

**Current milestone: Surface Lab.** Pan a seeded 512×512 world, paint its
terrain, and run a 32×32 water, lava, fire and wildlife experiment at
[selectable speeds](docs/M4_LAB_TIME.md). Paint rain or start a fire with
[the lab weather tools](docs/M4_LAB_WEATHER.md). Creatures and UI use original
code-generated art. No production release yet.

An [Android test of code 3](verification/m3-terrain/README.md) confirmed real
Vulkan pixels, lava painting and persistent terrain paint after a cold reopen.
Returning from Home still went black on the tested driver. The newer source
adds [lifecycle diagnostics and a visible recovery notice](docs/M1_WSI_CAPABILITIES.md),
not an automatic fix. Native world state and rendering now have separate
owners, with a tested [recovery boundary](docs/M1_RENDERER_RECOVERY.md). The
private renderer service compiles but is not connected to the Activity yet.
Newer builds have not been device-tested.

The Android host now queues [a full lab checkpoint](docs/M4_LAB_CHECKPOINTS.md):
terrain, fluids, and wildlife. A loaded lab starts paused, and old terrain-only
saves still load. Cold-reopen of a lab is not yet device-verified.

**Engine checkpoint:** [Build 18 · LEVIATHAN](docs/M6_LEVIATHAN.md) links EIDOLITH v0.4.0 on Android ARM64. The unsigned package passed compile and static verification; Android runtime and device testing are still pending.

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
