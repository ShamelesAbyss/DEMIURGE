# Sparse forest saplings, native asset proof

The new shape is printed into sparse visibly forested terrain cells by the existing world-coordinate canopy render pass. IDs 70–73 pair exactly with forest textures 36/44/45/46. Four placements preserve the paired canopy's pixels everywhere outside a small hand-authored pine needle/trunk stamp. A full-world-seed coordinate hash uses one branch in eight; a pan, camera size, or reload does not change selection. Floods, lava, fire and ash still override forest first. This is decorative art tied to the true final material, not a spawned unit, growth simulation, resource or gameplay blocker. As terrain it always stays behind actors and the toolbar.

The baseline is World Waypoints code28 adf2ff69a75c5af3bee9bc0c92e2be57e8913ec0. Its atlas fills terrain 32–40, reactions 41–43, forest variants 44–46, fauna 48–57, settlements 60–61, and wet shore 62–69. Atlas inspection confirms candidate slots 70–73 were genuinely empty before, and every prior tile byte stays identical including water IDs and their palettes.

## Reproduce

In the exact baseline checkout, build the Rust host in release mode and dump its RGBA atlas with verification/biome-atlas/dump.cpp. Retain baseline.rgba. In this checkout:

    cargo test --release --offline --locked -p demiurge-lumen-host
    cargo build --release --offline --locked -p demiurge-lumen-host
    target="${CARGO_TARGET_DIR:-target}/release"
    corelib="$(find "$target" -name 'libdemiurge_core*.rlib' -print -quit)"
    rustc --edition 2024 -C opt-level=2 verification/forest-saplings/probe.rs \
       --extern demiurge_lumen_host="$target/libdemiurge_lumen_host.rlib" \
       -L "dependency=$target/deps" -L "dependency=$(dirname "$corelib")" -o /tmp/forest-sapling-probe
    /tmp/forest-sapling-probe /tmp/forest-sapling-first
    /tmp/forest-sapling-probe /tmp/forest-sapling-repeat
    python3 verification/forest-saplings/compare.py --baseline baseline.rgba \
      --probe /tmp/forest-sapling-first --repeat /tmp/forest-sapling-repeat --out NEW-proof

The two native-size panels use the same natural viewport tiles sampled from WorldView. The before panel restores the precise paired canopy ID wherever a sapling appears; the lower swatches are nearest-neighbor enlargements. This is CPU atlas/readback evidence, not an Android screenshot, animation, performance claim, or permission to infer unseen saplings elsewhere.
