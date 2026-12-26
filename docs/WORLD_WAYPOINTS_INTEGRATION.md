# World Waypoints · internal build 28

`0.1.26-world-waypoints` continues the [World Copies checkpoint](https://github.com/ShamelesAbyss/DEMIURGE/pull/26).

- Inspect a named copy, choose **Activate copy…**, and explicitly confirm **Replace world**. The app first verifies a recovery copy of the current world. If replacement succeeds, the named world opens paused. The original archive slot is not modified. The existing recovery-first backup import still uses the same strict Rust preparation and install path.
- The selected native toolbar tool can show its label at smaller screen widths, using only its own available button area. Icons and hit targets retain their existing layout rules; extremely narrow buttons can still be icon-only.
- JVM storage checks cover an injected primary readback failure, exact rollback, and a later successful activation without changing the named archive. Rust and native packet checks, plus static Android packaging if produced, do not establish device dialog, filesystem, rotation, Fold, or frame-rate behavior.
