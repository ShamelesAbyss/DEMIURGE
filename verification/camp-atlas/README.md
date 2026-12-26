# Settlement atlas asset comparison

The camp uses lit honey-toned canvas, a warm shadowed side, and its own fire. The timber shelter uses a moss roof, deeper roof and plank seams, and a contrasting lit window. Palette/texel changes only: exact pre-existing alpha footprints, baseline, atlas IDs 60/61, interior UVs, gutters, and texture selector 1. No Android binaries, package version, resources, terrain, simulation, or saves changed.

## Regenerate

In baseline checkout `25dcc65ec3fbea8b1900b66bd3ccc2d99981ce7f` and the revised checkout, respectively build and dump the native atlas:

```sh
# Use a separate CARGO_TARGET_DIR for each source checkout.
cargo build --release --offline --locked -p demiurge-lumen-host
c++ -std=c++17 -O2 /path/to/revised/verification/camp-atlas/dump.cpp \
    "${CARGO_TARGET_DIR:-target}/release/libdemiurge_lumen_host.a" \
    -lpthread -lm -ldl -o /tmp/dem-atlas-dump
/tmp/dem-atlas-dump > dump.rgba
```

Dump revised output a second time to `repeat.rgba`, then invoke:

```sh
python3 verification/camp-atlas/compare.py --before baseline.rgba --after revised.rgba \
  --repeat repeat.rgba --out NEW-compare-folder
cargo test --release --offline --locked -p demiurge-lumen-host settlement_atlas
```

The comparison decodes real `dm_make_world_atlas` output, composites the structures over dark water and grass tiles from the same atlas, and magnifies the already-decoded texels without repainting. The ponds/grass are contrasting test beds, not proof of legal in-game placement. No performance or physical-phone pixels are represented.
