# Native terrain view and foreground regression candidate

Seed 4507 now drives the Android world path. Java sends gestures and valid
surface transitions, Rust owns camera position and samples the 512×512
climate field, and the original EIDOLITH Vulkan renderer consumes row-major
atlas IDs and illumination. No Canvas/WebView, external sprites or bundled
fonts. The Android app is a native world viewer, not yet an interactive
ecology sandbox.

The viewport clips to the 512×512 map and at most 128×128 submitted cells.
Pan and focal zoom change the screen transform; Rust refills reusable atlas
IDs only when visible cell origin or shape changes. The renderer consumes
those arrays synchronously into its mailbox, then submits Vulkan work on
its existing native worker. An unchanged screen generation is not
pixel proof. There are 34 Rust tests, including focal behavior, clipping,
stable overlapping windows, cache revision and C ABI packet validation.

## Foreground retention fix

The [original device test](M1_ANDROID_RESULT.md) verified cold launch, pixels,
and drag but failed Home→return. On API 34+, keep a valid SurfaceView's surface
until it detaches instead of dropping it merely for visibility changes. Home
and focus loss gate Java submissions without forced native swapchain
recreation. Actual surface destruction still detaches. Failure diagnostics
print the renderer's own backend status rather than guessing. An upstream
retirement issue is a hypothesis; a retained surface does not prove that
true surface recreation or API 26–33 recovery is fixed.

To qualify the new candidate on a separately approved device: verify real
terrain pixels at cold launch; drag to a different screen pattern; press Home
and return; check renewed Vulkan present acceptance (counter must advance)
and visible terrain; drag again and verify the screen reacts. Test pinch only
with a driver or physical device that provides multitouch. No Fold, rotation,
GPU timing or gameplay claims from an unrun test.

## Packaging evidence

Unsigned `0.1.1-world` code 2: 2,322,916 bytes,
SHA-256 `393d11de6536db408ef93096fa1f4693692f819b6d6ef2a5409400b861c497b5`.
The APK passed the ARM64 ELF/ZIP 16 KiB checks, independent static Vulkan
gate and no-asset checks. It was built with NDK r27c, SDK 35 and Rust
1.100.1. The separately signed device-only candidate is not a release
signing identity. No Android installation or frame has been checked from
this version.
