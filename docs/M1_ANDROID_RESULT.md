# Android 15 Vulkan smoke · 2026-12-25

Tested the exact corrected internal APK, SHA-256
`0afbe1f06786474164e9b289bb842a5f0ad0fe810d51ff09ea88d872a1ac7fc1`,
built from [3f6aaf2](https://github.com/ShamelesAbyss/DEMIURGE/commit/3f6aaf2e311471f2de6b2dfd7f721d5ca2aed564).
One approved standard cloud Android device, 588×1278 screenshot; stopped
within the five-minute cap. Not a physical Fold or performance test.

| Test | Result |
| --- | --- |
| Install and launch | Pass; [actual Vulkan marker](../verification/m1-vulkan/evidence/initial.png) |
| One-finger drag | Pass; [actual marker moved](../verification/m1-vulkan/evidence/dragged.png) by +81 x and −126 y pixels, with unchanged colored pixel count |
| Home and return | Fail; [surface stayed black](../verification/m1-vulkan/evidence/resumed.png), timeout log below |
| Force-stop and cold launch | Pass; [marker reappeared](../verification/m1-vulkan/evidence/cold.png) and a fresh present was accepted |
| Two-finger pinch, rotation, physical fold | Untested; cloud driver offered single-point input only; no foldable hardware claim |

Observed logs:

```text
W DEMIURGE: No fresh EIDOLITH present proof before retry deadline
I DEMIURGE: EIDOLITH Vulkan present accepted: epoch=4 generation=2 count=2 (not panel timing or pixel proof)
```

The accepted present above was from the cold run. The captured pixels
independently establish rendering, not panel refresh rate. The screenshot
files are test evidence only and are not packaged in the app. The lifecycle
failure blocks shipment and M1 runtime sign-off. Pinned renderer retirement
is a hypothesis pending backend diagnostics, not a verified root cause.
