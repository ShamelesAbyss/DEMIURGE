# Milestone 1 · Build evidence

**Source integration compiled; physical rendering not tested.** The artifact
below is an unsigned, renderer-only candidate, not an installable release.

| Field | Observed |
| --- | --- |
| Version | 0.1.0-foundation, Android version code 1 |
| Package | com.shamelessabyss.demiurge |
| ABI | arm64-v8a only |
| Android | API 26 minimum, API 35 target |
| Unsigned APK | 673,396 bytes |
| SHA-256 | `49d4d56197007995375e16b361ae940a4a874ece98dabe5b35c707d0e5e9141f` |
| Rebuild | Two separate output directories produced identical APK bytes |
| Native payload | 16 KiB ZIP entry alignment and all four ELF load segments 16 KiB aligned |
| Renderer link | Real EIDOLITH LUMEN methods and Vulkan draw/queue/present imports |
| Asset gate | No bundled visual assets or direct game DEX Canvas/WebView references |
| Offline tests | 12 Rust workspace tests, 12 independent APK-qualification fixture tests |

See [build instructions](../android/tools/README.md), the
[static verifier](../verification/m1-vulkan/README.md), and the
[device gate](M1_DEVICE_GATE.md). Accepted Vulkan presents, pixels, gestures,
surface recreation and thermal performance have not been tested on Android.
