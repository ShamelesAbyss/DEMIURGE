# Run unsigned Android ARM64 static verification

Use **Actions → Android ARM64 static verification → Run workflow** on
`main` in the canonical public DEMIURGE repository. This is a manual-only
check. It uses the standard public GitHub-hosted `ubuntu-24.04` runner, not a
self-hosted or larger runner. There is no cache or artifact upload.

The job builds the exact dispatched commit with the project's pinned Android
SDK/NDK, Rust and public EIDOLITH engine. It uses the runner's official
Android SDK Manager; if the required packages or already-accepted licenses
aren't available, it fails rather than silently changing versions. If the
engine pin advances, update this workflow's engine pin alongside the build
recipe.

A pass means an unsigned, non-debug ARM64 APK was built and checked for 16 KiB
ZIP and ELF segment alignment and exact shader provenance. The job summary
records the source, engine, and unsigned APK SHA-256. The temporary APK is
deleted, not retained as an Actions artifact or published. The result does
not imply signing, install/upgrade compatibility, on-device rendering,
performance, Fold qualification, or a new release.

The workflow must be present on the default branch before GitHub exposes the
manual Run workflow button. See the [Android build instructions](README.md)
and [release gate](../../docs/RELEASE_GATE.md) for separate delivery steps.
