# Android release gate

A source preview, an internal Android candidate, and a public APK release are
different deliverables. A PR can contain validated source and build notes
without publishing an installer. Never publish an APK that is unsigned, a debug
build, signed with a disposable identity, or otherwise unqualified.

## Upgrade baseline

[AION v0.0.2](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.2)
is the current production upgrade baseline. Its tag points to
`988511824518ae25d2709b4a50c03adf9a3a2bb7`, its package is
`com.shamelessabyss.demiurge`, and its Android version is
`0.1.42-aion` (versionCode `44`). The
[published ARM64 APK](https://github.com/ShamelesAbyss/DEMIURGE/releases/download/v0.0.2/DEMIURGE-AION-code44-arm64.apk)
has SHA-256 `9de85bd0cbd225b6f2de59514ba97121a55c84477c854480ede8abfab2743361`.
Android Build-Tools verified its v2 and v3 signatures and the same public
signer certificate SHA-256 as First Life:
`c34da0bc6293cba1f8a46fb43c5ab5a926af270405f0b7b832f06a9fc9cf1877`.
This is package and signing evidence, not a phone upgrade or Fold test.

[First Life v0.0.1](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.1)
remains an archived regression baseline, not a substitute for AION in upgrade
qualification. Preserve its native save replay fixture. Its original archive
is source `136ba41f99d16ba7664c9253dd153839cdda248a`, versionCode `22`,
2,589,267 bytes, APK SHA-256
`16733cf12f3680d7c939ff738d08691def8d875169d2b111ee0f116f2a25f9c4`.

Recheck the production release and update baseline before every subsequent
release. Do not generate a new identity for a normal update.

## 1. Qualify the exact source and package

- Record the tested commit and tree. Run the [host checks](../.github/workflows/host-checks.yml):
  locked, offline Rust workspace and export tests, JVM save and renderer tests,
  APK engine-provenance regression tests, and native render packet round-trip.
  The standard public Ubuntu PR runner does not build or sign the APK. A green
  run from an earlier or different tree does not qualify this source. The separate
  [manual Android check](../android/tools/STATIC_CI.md) verifies unsigned
  packaging on the exact selected source; it does not retain an installer.
- Build from that exact source via [the ARM64 build instructions](../android/tools/README.md).
  Verify package, version name and a version code greater than the current
  production release, non-debug manifest, ARM64 ELF and 16 KiB alignment,
  pinned EIDOLITH provenance and embedded shaders. Record the build checksum.
  These checks do not launch Android or verify presented pixels.
- Sign the approved APK locally with the [durable owner-controlled identity](../android/tools/SIGNING.md).
  Keep key material and credentials in protected storage independent of the
  build computer, with verified recovery. Verify the signed bytes and
  alignment using Android Build-Tools (`apksigner verify --verbose --print-certs`
  and `zipalign -c -P 16 4`). Require v2/v3 and the compatible release
  certificate. Run the [static upgrade preflight](../verification/android-upgrade-preflight)
  on the exact published AION v0.0.2 APK and exact signed candidate. Match their
  reported SHA-256 digests to the release/build receipts. The preflight checks
  same application ID, strictly increasing versionCode and the same single
  signer; it does not exercise Android installation. If only a disposable
  identity is available, hold the release.

## 2. Test the signed candidate in place

Use a disposable **world**, not a disposable signer. Start with the verified
AION v0.0.2 APK installed under its normal package:

1. Start a Lab and create a recognizable fluid footprint, leave adjacent
   control terrain unchanged, place wildlife, and pause. Let the checkpoint
   finish. Export it with **Backup** through Android's file picker and open
   **Inspect Backup** to verify readable metadata without replacing the world.
2. Install the signed candidate **over** the public app. Do not uninstall,
   clear app data, downgrade, or restore a different save to make an upgrade
   test pass. Cold-launch and confirm the same world, paused Lab, terrain
   footprint and control tile, wildlife, and camp if present. Resume and step
   to verify that the loaded state still responds.
3. For world replacement, use distinguishable disposable snapshots A and B.
   While A is active, use **Inspect Backup** or **World Copies** to preview B
   and cancel once, then check that A stays active. Repeat and explicitly
   confirm the replacement; cold-reopen paused and verify B. Open **Previous
   world** from **Backup**, or **Recovery…** from **World Copies**, and verify
   that it describes A without activating it or replacing B. If testing the
   return to A, choose **Restore…** and confirm separately, then verify active
   A and that Previous World now describes B. Run rollback/failure cases in the
   save harness; don't induce storage failures with an owner's only copy.
   First Life supports export and inspection, but not import.
4. Test **Home → return** separately from cold launch. Verify real EIDOLITH
   Vulkan output, touch edits affecting the intended cell and not its control,
   and pinch/rotation on the target layouts. For new tile effects, collect
   before/after captured pixels of the target and an unchanged neighbor;
   renderer acceptance or CPU packet replay alone is insufficient.

A hosted SwiftShader device qualifies only the observed Android smoke cases for
that exact signed build. Log physical Fold inner/outer transitions, rotation,
touch and sustained performance separately when actually measured; mark the
unmeasured items explicitly. A device session requires its own approved scope.
App-private saves do not use Android automatic backup. A world exported via
**Backup** is a copy of game data; GitHub or Drive copies of the APK are not.

## 3. Publish and verify

Record the exact source commit, pinned engine, package, version name/code,
signed APK size and SHA-256, public certificate SHA-256, tested scenarios and
device/render backend, and known limits. Write release notes that say what
players can do, not what an unmerged preview or host test demonstrates. Publish
only the exact qualified signed APK and its checksum in GitHub Releases.
Re-download and compare those published bytes with the tested artifact before
announcing it.
