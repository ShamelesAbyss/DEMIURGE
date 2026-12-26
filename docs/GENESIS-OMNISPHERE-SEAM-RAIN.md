# OMNISPHERE: accountable Rain at region seams

This is an opt-in DEMIURGE Rust prototype above #21 (`3ca5fd3`). It invokes the same bounded active registry and existing radius-one circular brush, not the closed live Surface Lab. There is no code 28 APK, Android, save format, wall clock, implicit activation, or performance change. One input visits at most five world cells; no second grid owns the simulation or renderer state.

Each Rain receipt conserves requested water units:

```
requested = accepted + saturated + inactive + frozen + outside_world
```

Count the nominal five-cell footprint. A valid active center may have portions rejected individually by world clipping, physical capacity or non-residency; frozen cells cannot be modified or reopened by a brush. A center outside the world, or one not active, rejects the whole action without touching adjacent cells. Manual accepted water in another patch is `cross_region_accepted`, a subset of accepted, **not** the separately reported physics flow across seams. No tick or dormant age advances during a Rain tap.

## Terminal proof and tests

```sh
CARGO_INCREMENTAL=0 cargo run --offline -p demiurge-core --example omnisphere_seam_rain
CARGO_INCREMENTAL=0 cargo test --offline -p demiurge-core --lib
```

The fixed-seed example prints actual registry water before Rain, after Rain but before physics, and after the real shared physics tick. Four seeded patches share the (31,31) corner. One 37-unit brush deposits 185 units, including 74 directly into two neighboring patch owners, while leaving the diagonal unpainted. The next shared tick conserves all 185 units. These are measured integer quantities, not a screenshot or performance benchmark. Separate tests cover blocked/frozen/clipped/saturated cases, duplicate-free corner input, activation ordering, typed checkpoint round-trip and eight deterministic conservation ticks.
