# Biomecraft · internal Android candidate

Android `0.1.38-biomecraft` (code 40) packages the
[Biomecraft procedural atlas checkpoint](https://github.com/ShamelesAbyss/DEMIURGE/pull/78).
Coastal tiles retain the prior shoreline refinement, while 16 existing
land and hazard tile slots receive original procedural artwork. The tested
native terrain and light packets and checkpoint behavior are unchanged.

The package is non-debug ARM64 with the existing EIDOLITH v0.4.0 LEVIATHAN
renderer. Static packaging and host atlas tests are not Android pixels,
upgrade, Fold, or performance evidence. This is unsigned and unreleased;
First Life remains the signed distribution.
