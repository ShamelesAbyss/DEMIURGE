# Milestone 1 · Build evidence

**Source integration compiled; physical rendering not tested.** The artifact
below is an unsigned, renderer-only candidate, not an installable release.

| Field | Observed |
| --- | --- |
| Version | 0.1.0-foundation, Android version code 1 |
| Package | com.shamelessabyss.demiurge |
| ABI | arm64-v8a only |
| Android | API 26 minimum, API 35 target |
| Unsigned APK | 673,428 bytes |
| SHA-256 | `8c38eda42d55bc7d4f0f61b723ec72e044f903e4dcbcd78b6f3c418148823ade` |
| Rebuild | Two separate output directories produced identical APK bytes |
| Native payload | 16 KiB ZIP entry alignment and all four ELF load segments 16 KiB aligned |
| Renderer link | Real EIDOLITH LUMEN methods and Vulkan draw/queue/present imports |
| Asset gate | No bundled visual assets or direct game DEX Canvas/WebView references |
| Offline tests | 12 Rust workspace tests, 12 independent APK-qualification fixture tests |

See [build instructions](../android/tools/README.md), the
[static verifier](../verification/m1-vulkan/README.md), and the
[device gate](M1_DEVICE_GATE.md). Accepted Vulkan presents, pixels, gestures,
surface recreation and thermal performance have not been tested on Android.

The pre-device review caught an initialization mismatch at the C++/Rust atlas
boundary. The bridge now zero-initializes the input allocation before Rust
borrows it. Do not use the superseded smoke build for device testing.
