# NOOSPHERE Water Audit

Host-only consumer proof for EIDOLITH v0.5.0 NOOSPHERE (official release commit
`8be5e885e94770352b965be508c9e097e6425de0`). Point the script at a local checkout
or unpacked release:

```sh
verification/noosphere-water-audit/run.sh /path/to/eidolith-v0.5.0
```

The script verifies the released Rust crate's Git tree and uses local,
offline dependencies. The actual DEMIURGE Surface Lab owns state and ticks.
Its ordinary weather receipt feeds the released BIOSPHERE II
`ConservationLedger::expected_water()` without creating a parallel EIDOLITH
world. The audit compares expected water to the observed authoritative total.
It detects a deliberately wrong receipt and rejects malformed bounds.

Accounting is **one closed Lab tick**, in DEMIURGE's existing integer water
units; it is not a whole-world water total. Rain overflow is rejected input
and never included in the water added. Evaporation and quenching are sinks;
cross-cell moves are transfers, not gains/losses. Manual Rain, Water, or Drain
between ticks changes the next tick's starting mass; do not apply those
effects a second time. Tests include cap saturation and exact Drain receipts.

No game and save change, device/Android test, or production inspector is
included. The resulting readout is a consumer proof, not a diagnosis of any
unexplained discrepancy outside the verified receipt semantics.
