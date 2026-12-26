# Divinity: private named world copies

The Android storage layer now has an additive store for immutable named
copies of validated worlds. It does **not** add a world picker, change the
active world, write the existing Primary or Previous World files, or change
DME1/DME2/DME3 and the confirmed restore flow.

The future UI can capture bytes from the active Rust host and call
`TerrainStore.appendNamedWorld`, then list metadata or read back bytes by
stable ID through `listNamedWorlds` and `readNamedWorld`. All three require a
validator callback (the future app must supply the strict native decoder).
The four-job queue uses the existing serial disk worker; stale Activity
callbacks are ignored. Appending is blocked while a confirmed restore is
in progress. Returning named bytes never applies them to a live world.

## Recovery and bounds

- Eight append-only slots; IDs increase from 1 and are never reused in this
  format. No delete, rename, selection or overwrite in this checkpoint.
- Names are case-insensitively unique, 1–32 characters with ASCII letters,
  numbers, single internal spaces, period, hyphen or underscore. Names are
  display labels only; they never select or build a filesystem path.
- DWC1 is a private versioned index with its raw DME payloads, written
  together through one AtomicFile. It uses big-endian fixed widths and CRC32
  for accidental corruption. A full catalog occupies at most 785,268 bytes;
  a bad ID, name, length, CRC or domain-invalid payload fails closed. The
  checksum is not authentication. Only verified absence allows creation.
- A new slot is reported only after sync, atomic finish and exact byte
  readback. Uncertain write state blocks further catalog writes in that
  process, without disabling or changing the active world's existing save.
- The storage tests use JVM AtomicFile doubles, explicit corruption cases
  and a validator stand-in. Android filesystem/crash behavior, actual native
  validation through a picker, and switching between worlds still require
  integration and native device qualification.
