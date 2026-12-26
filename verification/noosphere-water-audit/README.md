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

## Optional live-inspector build proof

`verification/noosphere-water-audit/run-live.sh /path/to/eidolith-v0.5.0`
verifies both the existing native player ingress and a separate, scoped
temporary build lane. This lane adds a **Water Audit · NOOSPHERE** readout to
Active World Info for combined and process-isolated renderer hosts. It reads
only the latest successful native Lab tick. No retained receipt (including
after restore or world change) displays an explicit absent message. Normal
builds do not expose this trailing section or its JNI symbol.

This test compiles a baseline and optional Rust host; executes real
Step, Camp, Rain, 5× clock, and world restore/switch ingress; checks exact
save parity; and verifies the Java formatter. For additional Android SDK35
and AArch64 component compilation, set `DEMIURGE_AUDIT_ANDROID_JAR` and
`DEMIURGE_AUDIT_NDK_BIN` to local toolchain paths; the Rust ARM64 target must
already be installed. No APK, signing, publication, device run, or online
dependency resolution is performed. The temporary overlay is removed.

On a Linux host with a full JDK (not a JRE), the same command also exercises
the production JNI receipt marshaler against the linked Rust world. The Java
test displays the real native readout after Step/Rain/clock, checks that Get
does not change checkpoint bytes, and verifies the section returns to absent
after both same-world restore and world replacement. Android Activity routing
is compiled, not exercised on a device.
