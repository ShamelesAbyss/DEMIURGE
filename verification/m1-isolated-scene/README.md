# Isolated renderer trial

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
