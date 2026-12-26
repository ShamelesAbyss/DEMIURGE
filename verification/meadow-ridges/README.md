# Meadow and ridge art proof

Presentation-only change to existing meadow ID 35 and rolling hills ID 37. Meadow uses open grass value bands and a few subdued sedge blades; hills use broad relief planes and staggered, broken ridge marks. This visual relief does not change elevation simulation or collision. The previously shipped forest canopy, shore profiles, water, hazard, fauna, settlement, placement, saves and toolbar are untouched. No files ship into the game; native Rust still synthesizes the original 448×420 atlas at startup.

## Reproduce

1. In exact Waterlines base 57b30e42eba61415878498ab035e9570925301f8, compile the native Rust release library and dump its RGBA atlas with verification/biome-atlas/dump.cpp. Retain the baseline bytes.
2. In this checkout:

    cargo test --release --offline --locked -p demiurge-lumen-host
    cargo build --release --offline --locked -p demiurge-lumen-host
    target="${CARGO_TARGET_DIR:-target}/release"
    corelib="$(find "$target" -name 'libdemiurge_core*.rlib' -print -quit)"
    rustc --edition 2024 -C opt-level=2 verification/meadow-ridges/probe.rs \
      --extern demiurge_lumen_host="$target/libdemiurge_lumen_host.rlib" \
      -L "dependency=$target/deps" -L "dependency=$(dirname "$corelib")" -o /tmp/meadow-probe
    /tmp/meadow-probe /tmp/meadow-native
    /tmp/meadow-probe /tmp/meadow-repeat
    python3 verification/meadow-ridges/compare.py --baseline baseline.rgba \
      --probe /tmp/meadow-native --repeat /tmp/meadow-repeat --out NEW-proof

The before and after panels use the same naturally generated WorldView packet excerpt, sampled from seed 4507. Actual FFI atlas texels are directly composed at 1× scale; lower swatches are nearest-neighbor enlarged. The validator rejects any change outside IDs 35 and 37, any alpha or gutter differences, and output/packet differences across repeated native runs. Neither panel is an Android screenshot.
