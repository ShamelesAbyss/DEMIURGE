# Trail Kitchen: experimental checkpoint

Source-only continuation of #30 (`8eff325`). **DMTK v1 is opt-in** and not Android's production save. There is no active-world migration, UI, APK or EIDOLITH change. The ordinary DME writers/readers are unchanged, and an unbuilt Trail Kitchen wrapper returns the exact original DME3 bytes. The new reader also accepts unchanged DME1/2/3 without inventing a worksite.

A built kitchen stores an existing authoritative DME3 payload unchanged. The added fixed 16-byte record stores the actual global worksite coordinates, settled build tick, and food-used counter immediately after the one-time charge. It does **not** store a second forage counter. Remaining forage comes from the ordinary validated DMC1 per-cell stock and remains finite. The outer versioned envelope checks lengths/CRC before nested restore and validates the site against the restored camp's represented territory, baseline grass stock, tick and ledger. Current flood, depleted stock, or population loss does not erase a previously valid site. CRC is corruption detection, not authentication or evidence that a valid-looking file reflects historical gameplay.

Run the Rust 1.100.1 tests with `CARGO_INCREMENTAL=0 cargo test --offline -p demiurge-core --lib`. For a real terminal write/reopen in two independent invocations:

```sh
cargo run --offline -p demiurge-core --example trail_kitchen_checkpoint -- record /tmp/new-trial.dmtk
cargo run --offline -p demiurge-core --example trail_kitchen_checkpoint -- inspect /tmp/new-trial.dmtk
```

The recorder creates a new file only, never overwriting an existing path. The inspector reads bounded bytes without writes or simulation ticks. Unit tests separately sync, close, reopen, restore and compare the original and restored next 12 tick receipts and full checkpoint bytes; they also exercise a depleted workshop, a flooded valid workshop, and rejection of valid-CRC malformed metadata.
