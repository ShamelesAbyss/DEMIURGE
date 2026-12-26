# Portable world backup

**BACKUP** in the in-game toolbar captures the current native world without
advancing time. Android asks where to create a document and defaults to
`DEMIURGE-world.dme`. Cancelling creates no backup. The game does not pick a
storage service, request broad filesystem access, or replace its live world
or autosave as part of export.

The resulting file is an exact raw Rust DME1, DME2 or DME3 checkpoint. DME2
includes the current Surface Lab and wildlife; DME3 also includes the camp and
its economy. It is not the Android private autosave wrapper. Use a private
location if you do not want others to see your world. A provider write
failure can leave an incomplete destination file, which is reported without
modifying the world.

Use the engine itself to validate a downloaded file without modifying it:

```sh
cargo run --locked --offline -p demiurge-core --example verify_world_export -- your-world.dme
```

No in-game import in this version. Backup does not depend on a signing-key
change, but is not yet qualified on a physical Android device. Native tool
dispatch, read-only world state, exact bytes, and provider write failures are
covered by host tests. A separate device test must select a location in the
real picker, reopen the exported file through the desktop validator, cancel a
second export, and return to the same world.

See also: [M8 read-only backup inspection](M8_BACKUP_INSPECTION.md).
