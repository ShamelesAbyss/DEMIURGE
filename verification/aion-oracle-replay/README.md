# AION ORACLE game replay witness

Run `verification/aion-oracle-replay/run.sh /path/to/EIDOLITH-v0.6.0` on
a Linux host with the DEMIURGE Rust toolchain. The harness checks the exact Rust
crate tree from official AION release commit
`2fd856309ec4ab59da8cbd4d62896404790d1c62` and builds offline in temporary
storage. It does not edit DEMIURGE or EIDOLITH build manifests.

One ordinary DEMIURGE world per replay owns all state and time. Actual native
Step, Rain, clock, save and restore drive the replay. ORACLE receives only
completed tick observations and a non-cryptographic checkpoint fingerprint.
It never steps or creates an engine world. The replay runs independently with
the observer on and off and compares all captured save bytes exactly.

Only host CPU command duration is sampled, excluding snapshot work. This is
not an Android performance result. GPU timestamps and delivered FPS are
unavailable. The harness neither wires the shipping game nor changes gameplay,
Android packaging, saves or renderer state.
