# DEMIURGE · LEVIATHAN

**Android build 18 · 0.1.17-leviathan · Engine integration checkpoint**

DEMIURGE's Android package now links the unmodified Direct Vulkan LUMEN
renderer from [EIDOLITH v0.4.0 LEVIATHAN][engine]. The upstream released tag and
qualified main both resolve to
`df648a1e032a4903f7773ceb5f142f5d1baca695`. The renderer's public C++ header
matches v0.3.0, so the existing isolated-renderer service and frame protocol
continue without an ABI rewrite. Development continues from the code-17
world-backup checkpoint, retaining wildlife, camps, tools, saves and export.

| What changed | What did not |
| --- | --- |
| Fresh v0.4.0 Vulkan worker and vertex/fragment shaders are linked into the Android ARM64 ELF. | Simulation, world formats and checkpoint/save decoding did not change. |
| Build rejects a stale or dirty engine checkout, and verifies that the linked ELF contains both exact compiled shader modules. | New LUMEN II effects are not enabled in DEMIURGE. This host still uses the existing texture flags and legacy visual path. |
| APK notice and Rust revision identify the same immutable released engine source. | Upstream ecosystem, Living Terrain and other engine APIs are not wired to DEMIURGE's authoritative world yet. |

## Qualification

The normal Android package build completed, with embedded shader verification.
The candidate has Android code 18, target SDK 35, ARM64 only, required Vulkan
hardware, defined EIDOLITH LUMEN methods and Vulkan swapchain/draw imports.
All four ELF load segments and the uncompressed native ZIP entry pass the 16
KiB alignment checks. The actual code-17 native library failed the new
shader-byte gate even when paired with a correct v0.4.0 notice; the actual
code-17 notice also failed when paired with the new library.

Unsigned APK from the verification build: **2,572,428 bytes**,
SHA-256 `cadc344f424fb7ebea6b9090b342c557ddd1d4aecb70af52cbe3cd0499ffaa39`.
This is a local candidate identifier, not a public download or proof of
deterministic package reproduction across toolchains.

**Not verified:** install, Android startup, displayed pixels, Home-return
on the new engine, rotation, fold/unfold, or physical-device performance.
No signing, APK release, or device run was performed here.

Next device gate: launch a signed build, confirm one current-generation
Vulkan present, pan and paint, continue a camp, export and reopen the world,
then repeat Home/return and a size change before rechecking renderer proof
and the persisted edit.

[engine]: https://github.com/ShamelesAbyss/EIDOLITH/tree/df648a1e032a4903f7773ceb5f142f5d1baca695
