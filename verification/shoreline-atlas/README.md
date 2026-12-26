# Seeded wet shoreline, native asset proof

The optional wet band is painted into existing-style sand display tiles, not into the shallow or deep hydraulic IDs. Only sand next to a real cardinal shallow neighbor gets a seeded directional display option (62–69). If several edges touch water, a seed/coordinate-selected priority picks one cardinal edge. Outside-viewport neighbors use the same authoritative climate/edit/Lab condition as visible neighbors, so scrolling does not add or remove the band. Water, lava, simulation, persistence, selectors and sampling thresholds are unchanged; this is not wave animation, geometry, or a fluid expansion.

Use baseline commit 3639bd448b3b5ffe6e572636df3d64a6be19c5d2 and dump the real atlas with verification/biome-atlas/dump.cpp. In the modified checkout:

    cargo test --release --offline --locked -p demiurge-lumen-host
    cargo build --release --offline --locked -p demiurge-lumen-host
    target="${CARGO_TARGET_DIR:-target}/release"
    corelib="$(find "$target" -name 'libdemiurge_core*.rlib' -print -quit)"
    rustc --edition 2024 -C opt-level=2 verification/shoreline-atlas/probe.rs \
      --extern demiurge_lumen_host="$target/libdemiurge_lumen_host.rlib" \
      -L "dependency=$target/deps" -L "dependency=$(dirname "$corelib")" -o /tmp/shore-probe
    /tmp/shore-probe /tmp/shore-native
    /tmp/shore-probe /tmp/shore-repeat
    python3 verification/shoreline-atlas/compare.py --baseline baseline.rgba \
      --probe /tmp/shore-native --repeat /tmp/shore-repeat --out NEW-proof

The proof compares the exact same natural viewport cells with presentation-only sand aliases collapsed in the before panel. The shown terrain IDs are from WorldView; no Android, GPU, device, frame-rate or new APK claim. It independently checks old atlas cells, extruded gutters, opaque new slots, route adjacency, and byte-identical reruns.
