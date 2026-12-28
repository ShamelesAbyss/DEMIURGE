# DEMIURGE — Persistence & Migration Guide (`DME1..DME5`)

## Compatibility Guarantee
Operation Apotheosis **never overwrites or discards** existing First Life (`DME1`/`DME2`), AION (`DME3`), or Pantheon (`DME4`) player worlds.

- **`DME4`** remains fully supported through the intact `dm_world_*` / `civilization_snapshot::restore_any` path.
- **`DME5`** (`core/src/omnisphere/persistence.rs`) is the new chunked modular persistence format for massive `OmnisphereWorld` saves (`256²`..`8192²`):
  - **`RGN5` chunk**: Independently encoded `32×32` region (`14 B/cell`, header + CRC-32 IEEE). Only modified/dirty regions are written!
  - **`DME5` portable bundle**: Manifest header + `WorldGenSettings` + tick + dirty `RGN5` chunks + optional **embedded verbatim `DME4` civilization payload** + **`ANT1` neural brain/memory blob** (`BRN1` weight deltas + `MNM1` episodic/spatial memories, resolving AION's documented `GNS2` checkpoint gap!).

## Transactional Integrity & Corruption Handling
- `write_atomic_verified(path, payload)` writes to `.dme5.tmp`, calls `sync_all()`, re-reads and checks CRC-32, then atomically renames into place.
- `decode_dme5_bundle` and `decode_region_chunk` validate magic bytes, schema version, exact lengths, biome enum bounds, and CRC-32 before returning any state. Single-bit flips, truncation, and trailing junk fail closed immediately.
