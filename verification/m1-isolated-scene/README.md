# Vulkan surface lifecycle verification

## Current combined source

The standard launcher uses the :lumen renderer process on Android API 30+
and the existing in-process EIDOLITH Vulkan renderer on API 26–29.
No intent extra is needed. Build with the pinned SDK/NDK using
`bash android/tools/build-arm64.sh`. The ordinary APK is not debuggable.
Edge-to-edge system bars and cutouts are excluded from the playable surface;
native rendering and touch input share the same resized viewport.

Exercise the exact candidate: cold launch, paint Lava, press Home, reopen
without force stop, compare the same terrain area, select Water and paint
a second area. Then verify bottom-row controls, repeated orientation/
size changes and fresh input, dropped child-service recovery, and a true
cold reopen (as a distinct save test). Do not count host stubs or an earlier
APK as successful current-device evidence.

## Historical code-13 test

The opt-in developer-only procedure below applies only to the immutable
[code-13 test source](https://github.com/ShamelesAbyss/DEMIURGE/tree/7b8804acf6199691d8a8778b6f884cb66f402dfd).
The [one-cycle cloud result](home-smoke) is historical evidence for that
APK, not qualification of the combined source.

This is an explicit developer-only startup path, not the default renderer
and not a verified Home-return fix. Build with a pinned local SDK/NDK using
`DEMIURGE_TEST_DEBUGGABLE=1 bash android/tools/build-arm64.sh`. The ordinary
build is not debuggable. The opt-in requires Android API 30 or newer, an
explicitly debuggable APK, and the following developer/test-runner launch:

```sh
am start -n com.shamelessabyss.demiurge/.DemiurgeActivity \
    --ez demiurge.experimental_isolated_renderer true
```

A device runner that can launch only by package can use
`DEMIURGE_TEST_DEBUGGABLE=1 DEMIURGE_TEST_ISOLATED_LAUNCHER=1` at build time.
This explicitly opts its normal launcher into isolation on API 30+. The
flag is rejected without the debug build switch; ordinary APKs contain no
trial metadata. Use this exact test variant for both legs of Home/return.

Keep the exact candidate and test signer outside the repo. Do not upload this
test APK as an owner release. Do not use a clean install, clear data, or restart
the game process as evidence of correct foreground recovery.

Local tests: `verification/m1-isolated-scene/run.sh`, frame mailbox, recovery
gate, and static manifest/native checks. Before promotion, verify initial pixels,
one painted tile, Home/return with a live world, one new touch after current
proof, exact renderer death before reuse, repeated Home, and true cold save
reopen separately. Test touch delivery, display rotation, and physical Fold
transitions separately; record actual test environment and outcome, not hints.
