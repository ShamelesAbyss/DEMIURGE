<p align="center">
  <img src="docs/media/genesis-ascendant.svg" alt="DEMIURGE · Genesis Ascendant — an original god sandbox" width="960">
</p>

# DEMIURGE

**Shape a world. See what lives.**

DEMIURGE is an original god sandbox for Android. Shape the terrain, put life into it, and see how water, fire, wildlife, and settlements respond. It runs on our **EIDOLITH v0.4.0 LEVIATHAN** engine with a native Vulkan renderer and a Rust simulation.

**First Life is the first playable release, not the finished civilization simulator.** Genesis Ascendant is the work to take it from one active patch of terrain to an evolving world.

[**Download First Life for Android ARM64**](https://github.com/ShamelesAbyss/DEMIURGE/releases/download/v0.0.1/DEMIURGE-v0.0.1-First-Life-arm64.apk) · [Release notes](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.1) · [SHA-256](https://github.com/ShamelesAbyss/DEMIURGE/releases/download/v0.0.1/DEMIURGE-v0.0.1-First-Life-SHA256.txt)

## Play First Life

| Try this | What happens |
| :--- | :--- |
| **Pan, zoom, and paint** | Shape a seeded **512 × 512** map with water, forest, and lava. |
| **Start the Surface Lab** | Choose **Step** and tap the map to start a **32 × 32** local simulation. Use **Rain**, **Ignite**, and the time controls to see how it reacts. |
| **Place wildlife and found a camp** | Place grazers or prowlers. Inspect a camp’s residents, shelters, food, wood, and current conditions. |
| **Protect your world** | **Backup** exports the current world. **Inspect Backup** validates and describes a selected file without loading it or replacing the active world. |

<p align="center">
  <img src="docs/media/first-life-android-camp.png" width="280" alt="Actual DEMIURGE v0.0.1 Android gameplay showing a new camp, two inhabitants in the population counter, wildlife, lava tiles and the game toolbar">
  <br><sub>First Life v0.0.1 on the hosted Android 15 test device. Actual game output, not a mockup.</sub>
</p>

**Release verification.** The production-signed APK installed and rendered on hosted Android 15 using SwiftShader Vulkan. Lava edits survived Home and a cold reopen; Rain changed the terrain; a camp could be founded; and a backup exported through Android’s picker opened read-only. Physical Fold transition behavior, GPU performance, battery, and sustained frame rate have not been qualified.

**Current limits.** The 32 × 32 Surface Lab is the active simulation, not the whole editable map. First Life does not have world import, multiple persistent settlements, kingdoms, neural inhabitants, or a finished world-management menu. The **Wet Glints** renderer path is for static markers, not animated rain.

## Genesis Ascendant

The goal is a world that keeps changing when you look away, with a visual identity of its own and inhabitants whose decisions can alter the course of a settlement.

| Workstream | Direction |
| :--- | :--- |
| **Omnisphere · World-scale simulation** | Persistent regions, cross-chunk water and migration, and deterministic updates off-camera. Larger maps and populations earn their place through benchmarks. |
| **Anthropos · The Awakening of Minds** | Distinct inhabitants with local senses, needs, memory, and compact, adaptive neural controllers written in Rust. The planned **Neural Observatory** will show their actual activations and decisions. Deterministic game rules still own movement, resources, and saves. |
| **Aesthera · Procedural art** | Less repetitive forests, distinct ash and basalt, more organic edges, readable settlements, and animation driven by what the simulation actually does. |
| **Titanheart · Deeper LEVIATHAN integration** | Extend the Vulkan path and evaluate engine terrain, ecology, particles, and scheduling against the game’s needs. Profile rather than assume foldable performance. |
| **Divinity · Interface and worlds** | A coherent game UI, more legible controls, safe confirmed restore, and eventually multiple worlds without silently overwriting a save. |

### Development previews, not in First Life

The signed download above is still **v0.0.1 First Life**. These checkpoints
show what has been tested in development, not what is in the public APK.

| Checkpoint | What changed |
| :--- | :--- |
| [Hearth Routes](https://github.com/ShamelesAbyss/DEMIURGE/pull/55) | Camps feed residents before committing work to timber or shelters. In a seeded replay, Drain reopened a food route and work resumed. Standing grazers lower their heads after actually eating. |
| [World Signs](https://github.com/ShamelesAbyss/DEMIURGE/pull/60) | **FOOD FIRST** explains why a timber route is idle. **Active world info** shows the current seed, Lab and camp without writing a save. Quenched lava leaves fractured stone, with no change to the simulation. 181 Rust tests passed, and a separate First Life save replay matched byte-for-byte. |
| [World Signs Android build 36](https://github.com/ShamelesAbyss/DEMIURGE/pull/61) | Includes the [Recovery shortcut](https://github.com/ShamelesAbyss/DEMIURGE/pull/57) to inspect the previous-world copy without restoring it. The internal ARM64 package passed static Vulkan checks. It is unsigned and was not installed on Android. The [upgrade preflight](https://github.com/ShamelesAbyss/DEMIURGE/pull/59) checks identity, version and signer; it does not install the game. |
| [Omnisphere pilot](https://github.com/ShamelesAbyss/DEMIURGE/pull/58) | An opt-in host experiment admits two explicitly selected neighboring regions. Panning does not activate or freeze anything, and frozen terrain does not tick. This is not an Android mode or disk-save feature. |

## Build and verify

- **Engine:** [EIDOLITH v0.4.0 · LEVIATHAN](https://github.com/ShamelesAbyss/EIDOLITH/tree/df648a1e032a4903f7773ceb5f142f5d1baca695)
- **Runtime:** Rust owns world state and simulation; C++17 and JNI connect the Android host to the native Vulkan renderer. First Life packages the pinned LUMEN II shaders and a narrow, documented foreground-particle patch.
- **Art:** The game generates its terrain and sprites in code. This README’s banner and release capture are documentation, not game assets.

With the pinned Rust 1.100.1 toolchain:

```sh
cargo test --locked --offline --workspace
cargo build --locked --offline --release -p demiurge-lumen-host --target aarch64-linux-android
```

For packaging, follow [Android ARM64 build instructions](android/tools/README.md). The build creates an **unsigned** APK; it is not a replacement for the release download. See the [release gates](docs/RELEASE_GATE.md), [engine provenance](docs/THIRD_PARTY.md), and [development objective](docs/OBJECTIVE.md).

[Changelog and exact checkpoints](CHANGELOG.md) · [Pull requests](https://github.com/ShamelesAbyss/DEMIURGE/pulls) · [All releases](https://github.com/ShamelesAbyss/DEMIURGE/releases)
