# DEMIURGE forest, ash, and cooled crust asset proof

This is procedural palette and texture iteration in the existing native startup atlas. Forest foliage is less high-contrast, ash is warm smoke-gray rather than a flat charcoal checker, and cooled lava crust has cool slate plates and darker seams. Cells remain locked to IDs 36/42/43 and the existing 24x24 interiors with 2px edge padding. One repeated texture remains one texture; this is not a tile-variation system.

The only especially dark flat full-cell color in the old lab overlay path is ash ID 42 (chosen after fuel decreases and no higher-priority fire/wet/lava condition applies). ID 43 is exposed cooled stone. A raw screenshot without state or tile probes cannot establish which cell it shows. An active lab by itself does not substitute charcoal tiles. Water, active lava, fire, selector flags, thresholds, simulation, saved data, and world frame/toolbar contracts did not change.

## Reproduce

In baseline `ed4c1e13a379bcd714fef90ff076f8314fdf65a2` and the revised checkout, run:

```sh
cargo build --release --offline --locked -p demiurge-lumen-host
c++ -std=c++17 -O2 /path/to/revised/verification/biome-atlas/dump.cpp \
    "${CARGO_TARGET_DIR:-target}/release/libdemiurge_lumen_host.a" -lpthread -lm -ldl -o /tmp/dem-atlas
/tmp/dem-atlas > dump.rgba
```

Generate revised output twice. Then run:

```sh
python3 verification/biome-atlas/compare.py --before baseline.rgba --after revised.rgba \
    --repeat revised-repeat.rgba --out NEW-output-dir
cargo test --release --offline --locked -p demiurge-lumen-host
```

The Python comparator magnifies actual decoded Rust FFI atlas pixels, confirms source/decoded replay digests, and fails on edit outside the three cells, alpha drift, edge padding issue, or any hazard palette difference. The shown repeated swatches are not a rendered world, a device screenshot, or performance evidence.
