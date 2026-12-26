# Divinity: private named world copies

The Android storage layer now has an additive store for immutable named
copies of validated worlds. It does **not** add a world picker, change the
active world, write the existing Primary or Previous World files, or change
DME1/DME2/DME3 and the confirmed restore transaction. A named copy can
be inspected and then explicitly activated through that same transaction.

The Android UI captures bytes from the active Rust host and calls
`TerrainStore.appendNamedWorld`, then lists metadata or requests a detached
native summary by stable ID through `listNamedWorlds` and `describeNamedWorld`.
All three use the strict native decoder.
The four-job queue uses the existing serial disk worker; stale Activity
callbacks are ignored. Appending is blocked while a confirmed restore is
in progress. Returning named bytes never applies them to a live world.

## Recovery and bounds

- Eight append-only slots; IDs increase from 1 and are never reused in this
  format. No delete, rename or overwrite in this checkpoint.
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
  and a validator stand-in. Android filesystem/crash behavior and dialog usability still require
  device qualification. Android activation remains untested on a physical device.

## Android: World copies

The existing file-control row shows **World copies** alongside **Inspect backup** when that row fits.
Open it to list up to eight copies. **Save a copy…** opens a name prompt; only
**Save copy** captures the current world, once. Select a saved label to view its native
format, seed, dimensions and lab/camp information. Inspection by itself cannot activate a copy or write either live save slot.
To switch deliberately, select **Activate copy…**, compare the current and saved seed, dimensions, Lab tick and camp in the preview,
then select **Replace world**. Identical bytes or failure to validate either world
leave no replace button. The actual recovery copy captures live state at confirmation,
not the possibly earlier preview tick. The existing
recovery-first restore transaction validates and preserves the prior live world
before installing this exact inspected snapshot. It opens paused; the catalog
record is unchanged. Canceling or leaving the app before confirmation drops
that activation choice.

Validation and inspection use the same detached native DME decoder as **Inspect backup**,
on the bounded serial storage worker. Canceling read dialogs or leaving the Activity
dismisses the result; hiding an explicitly queued save does not undo it. The existing
Android document picker, export, autosave and confirmed restore flows are unchanged.
