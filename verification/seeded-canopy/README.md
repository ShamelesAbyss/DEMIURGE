# Seeded canopy proof

Forest keeps semantic atlas ID 36. Only the final render packet, after active Lab tiles are applied, may substitute 44, 45 or 46 for forest. Selection uses the complete world seed and world-space tile coordinates, never viewport-relative coordinates. New sprites have independently placed native pixel crowns and preserve two edge-content pixels and the original padding contract. Climate biome sampling, physical edits, reactions, snapshots and save encoding stay unchanged. A viewport overlap-and-reopen Rust test guards the actual WorldView path.

Atlas audit: 32–40 base terrain, 41–43 observed Lab states, 48–57 fauna, 60–61 settlements, and the old marker elsewhere. Exact original native atlas bytes had slots 44–46 entirely transparent. The validator requires every other slot to remain byte-for-byte identical.

## Reproducible host proof

Use exact source base fb8c65a972eacc0c4793eae6535ab9842da520c0 (procedural polish draft #11 atop canonical ed4c1e13). First build host release and dump its actual 448×420 atlas with the helper in verification/biome-atlas. Then on this branch:

    cargo test --release --locked --offline -p demiurge-lumen-host
    cargo build --release --locked --offline -p demiurge-lumen-host
    corelib="$(find "${CARGO_TARGET_DIR:-target}/release" -name 'libdemiurge_core*.rlib' -print -quit)"
    rustc --edition=2024 -C opt-level=2 verification/seeded-canopy/probe.rs \
      --extern demiurge_lumen_host="${CARGO_TARGET_DIR:-target}/release/libdemiurge_lumen_host.rlib" \
      -L "dependency=${CARGO_TARGET_DIR:-target}/release/deps" -L "dependency=$(dirname "$corelib")" -o /tmp/canopy-probe
    /tmp/canopy-probe /tmp/canopy-first
    /tmp/canopy-probe /tmp/canopy-repeat
    python3 verification/seeded-canopy/compare.py --baseline baseline.rgba \
      --probe /tmp/canopy-first --repeat /tmp/canopy-repeat --out new-canvas-proof

The probe reads the production Rust atlas and a natural 12×8 excerpt of the seed-4507 terrain from the actual WorldView packet. The offline comparison draws the same cells and swaps only forest variants back to ID 36 on the before panel. No vignette, interpolation, generated overlay art, mobile screenshot, Vulkan verification or performance claim.
