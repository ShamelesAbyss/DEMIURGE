<p align="center">
  <img src="docs/media/genesis-ascendant.svg" alt="DEMIURGE · Genesis Ascendant — an original god sandbox" width="960">
</p>

# DEMIURGE

**Shape a world. See what lives.**

DEMIURGE is an original god sandbox for Android. Shape the terrain, put life into it, and see how water, fire, wildlife, and settlements respond. Rust owns the simulation and EIDOLITH draws the world through native Vulkan. The current signed Android release uses **EIDOLITH v0.6.0 AION** for its Vulkan renderer.

## Download Pantheon v0.0.3

> **In Review — Operation Apotheosis (`0.2.0-apotheosis`, code 48):** Source transformation branch `ag/operation-apotheosis` adds COSMOGENESIS (`256²..8192²`), OMNISPHERE + `DME5`, ANTHROPOS (`CORTEX`/`HEREDITAS`/`MNEMOSYNE`), 16-species BIOSPHERE, 48 DIVINITY powers, PANTHEON ASCENDANT, EUPHONIA stereo audio, **AESTHERA III painterly HD living-world diorama art** (32 baked studio sprites + 8 gouache terrain swatches in `assets/runtime/aesthera_painterly_2048.png` & `terrain_painterly_448.png`), CELESTIAL VFX, SOVEREIGN UI, and full `EIDOLITH v0.6.0 AION` integration. See [`docs/APOTHEOSIS_HANDOFF.md`](docs/APOTHEOSIS_HANDOFF.md) · [Visual Bible](docs/AESTHERA_VISUAL_BIBLE.md) · [Benchmarks](docs/APOTHEOSIS_BENCHMARKS.md) · [Asset Manifest](docs/ASSET_MANIFEST.md).
>
> <p align="center"><img src="docs/media/apotheosis/00_demiurge_painterly_hero_vista.png" width="840" alt="DEMIURGE AESTHERA III sunlit painterly living-world diorama — CPU-composited studio preview from 32 baked sprites and 8 gouache terrain swatches"><br><sub>AESTHERA III painterly diorama (CPU-composited studio preview; on-device Pixel 10 Pro Fold Vulkan <b>UNMEASURED</b>). Also see <a href="docs/media/apotheosis/01_before_pantheon_vs_after_painterly.png">Before vs After</a> · <a href="docs/media/apotheosis/02_painterly_lighting_moods.png">Lighting Moods</a> · <a href="docs/media/apotheosis/03_painterly_powers_and_weather.png">Powers &amp; Weather</a> · <a href="docs/media/apotheosis/04_painterly_atlas_2048_preview.png">2048² GPU Atlas</a>.</sub></p>

[**Download the signed Android ARM64 APK**](https://github.com/ShamelesAbyss/DEMIURGE/releases/download/v0.0.3/DEMIURGE-Pantheon-code46-arm64.apk) · [Release notes](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.3) · [Previous AION release](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.2)

- **Build:** `0.1.44-pantheon` (Android code 46) · [Released source](https://github.com/ShamelesAbyss/DEMIURGE/commit/03a5db9c71f3507c78fd4c589a0747768b7b52f5)
- **APK SHA-256:** `6e1dd8029055239deef29ccd73fe4a013763f6058b78dadca126dc0f2195d7fb`
- **Verification:** 251 Rust tests, archived AION save migration, unsigned ARM64 packaging, production signing continuity and public APK checksum. Physical Android/Fold testing is still unverified.
- **Upgrade:** Back up your AION world first and install over the existing app. Keep the old copy separately; worlds migrated to Pantheon's DME4 cannot reopen in AION.

## Start playing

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

**First Life v0.0.1 archive.** [ARM64 APK](https://github.com/ShamelesAbyss/DEMIURGE/releases/download/v0.0.1/DEMIURGE-v0.0.1-First-Life-arm64.apk) · [Release notes](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.1) · [SHA-256](https://github.com/ShamelesAbyss/DEMIURGE/releases/download/v0.0.1/DEMIURGE-v0.0.1-First-Life-SHA256.txt). The historical LEVIATHAN APK installed and rendered on hosted Android 15 using SwiftShader Vulkan. Lava edits survived Home and a cold reopen; Rain changed the terrain; a camp could be founded; and a backup exported through Android’s picker opened read-only. Physical Fold transition behavior, GPU performance, battery, and sustained frame rate have not been qualified.

**First Life limits.** The 32 × 32 Surface Lab is the active simulation, not the whole editable map. First Life does not have world import, multiple persistent settlements, kingdoms, neural inhabitants, or a finished world-management menu. The **Wet Glints** renderer path is for static markers, not animated rain.

## Genesis Ascendant

The goal is a world that keeps changing when you look away, with a visual identity of its own and inhabitants whose decisions can alter the course of a settlement.

| Workstream | Direction |
| :--- | :--- |
| **Omnisphere · World-scale simulation** | Persistent regions, cross-chunk water and migration, and deterministic updates off-camera. Larger maps and populations earn their place through benchmarks. |
| **Anthropos · The Awakening of Minds** | Distinct inhabitants with local senses, needs, memory, and compact, adaptive neural controllers written in Rust. The planned **Neural Observatory** will show their actual activations and decisions. Deterministic game rules still own movement, resources, and saves. |
| **Aesthera · Procedural art** | Less repetitive forests, distinct ash and basalt, more organic edges, readable settlements, and animation driven by what the simulation actually does. |
| **Titanheart · AION integration** | Extend the Vulkan path and evaluate engine terrain, ecology, particles, and scheduling against the game’s needs. Profile rather than assume foldable performance. |
| **Divinity · Interface and worlds** | A coherent game UI, more legible controls, safe confirmed restore, and eventually multiple worlds without silently overwriting a save. |

### Clockwork · earlier source checkpoint

| In current development source | What happens |
| :--- | :--- |
| **Meteor** | Lava enters the impact tile and eligible dry fuel on its four neighbors catches fire. **Step** advances lava flow, cooling and burning. The strike does not change elevation. |
| **Biome palette and Paint size** | Pick from nine terrain materials and adjust the brush footprint. Coastal transitions, varied meadows, forests and cooled stone use original procedural art. Paint respects the active Lab instead of overwriting its live terrain. |
| **Direct Lab speed** | Select pause, 1×, 2×, 5× or 10× without cycling through the other rates. The controls act on the native simulation clock. |
| **Named seeded worlds** | Generate a separate copy from a seed and inspect it before choosing to activate it. Opening **Previous World** is read-only; changing the active world requires confirmation. |
| **Live settlements and wildlife** | Camps explain when food is more urgent than timber and can salvage reachable crops threatened by fire. A selected animal has a ground marker. |

[Clockwork source](https://github.com/ShamelesAbyss/DEMIURGE/commit/ccc5a0b4780ed96ad50b6a035e6c85d51b3629b4)
passed **197 Rust tests** and hosted JVM, native packet and provenance checks.
A separate native fixture generated a genuine First Life save, reopened it
paused byte-for-byte, and matched the next simulation Step. These are host
results, not an Android in-place upgrade.

**Clockwork code 41** is an unsigned internal ARM64 build of this source tree.
Static packaging verified the exact NOOSPHERE renderer/shader provenance and
16 KiB alignment. Clockwork was not installed, signed, or released. It is a
historical checkpoint, not the current AION download.

This Clockwork checkpoint builds the NOOSPHERE LUMEN renderer from its official release.
DEMIURGE still owns gameplay state; neural inhabitants, the resident ledger,
and multi-region authority are not active in this build. The
[Omnisphere pilot](https://github.com/ShamelesAbyss/DEMIURGE/pull/58)
is a separate host experiment, not a game mode.

### From Canopy Weave to AION · in v0.0.2

| Change | What you can do |
| :--- | :--- |
| [Canopy Weave](https://github.com/ShamelesAbyss/DEMIURGE/pull/101) | Explore forests with softer tile seams and less repetitive canopy shapes. |
| [Meteor aiming guide](https://github.com/ShamelesAbyss/DEMIURGE/pull/102) | See where to strike before and after opening a Surface Lab. |
| [Timber Salvage](https://github.com/ShamelesAbyss/DEMIURGE/pull/103) | Watch settlers reroute to nearby timber threatened by fire, without increasing their harvest limit. |
| [Wet Rations](https://github.com/ShamelesAbyss/DEMIURGE/pull/105) and [water outlines](https://github.com/ShamelesAbyss/DEMIURGE/pull/106) | See exactly where Rain or Drain changed water; a flooded camp can show a usable food route while timber work remains blocked. |
| [Quench](https://github.com/ShamelesAbyss/DEMIURGE/pull/108) | Select the cyan **Q** and tap inside the Surface Lab to extinguish nearby flames without flooding the ground or advancing time. Fire can spread back. |
| [Wildlife heat avoidance](https://github.com/ShamelesAbyss/DEMIURGE/pull/109) | Watch animals choose routes farther from fire and lava; grazers still prioritize avoiding immediate threats from predators. |
### After AION · now in Pantheon

Development after the AION release source snapshot, starting with [#114](https://github.com/ShamelesAbyss/DEMIURGE/pull/114), is separate from the signed code 44 package. This includes the later work in [#126](https://github.com/ShamelesAbyss/DEMIURGE/pull/126) and [#127](https://github.com/ShamelesAbyss/DEMIURGE/pull/127).

| Change | What you can do in current source |
| :--- | :--- |
| [Terrain Survey](https://github.com/ShamelesAbyss/DEMIURGE/pull/118) | Tap vacant ground with Pan selected to see its base biome, coordinates and actual Lab water. |
| [Grazer forage](https://github.com/ShamelesAbyss/DEMIURGE/pull/117) and [shallow-forest recovery](https://github.com/ShamelesAbyss/DEMIURGE/pull/120) | Inspect forage on a grazer’s current tile. Intact forest with very shallow water can slowly replenish surviving wildlife food. That does not regrow trees, fuel or camp timber. |
| [Camp population change](https://github.com/ShamelesAbyss/DEMIURGE/pull/121) | Inspect a camp to see its real population gain or loss from the last completed turn. |
| [Center Lab](https://github.com/ShamelesAbyss/DEMIURGE/pull/122) | Open **Active World Info → Controls → Center Lab** to return the camera to the active Lab without changing zoom, speed, or the save. |

These changes are included in Pantheon, not the older AION APK. [Canopy Weave build 42](https://github.com/ShamelesAbyss/DEMIURGE/pull/104) is an earlier unsigned checkpoint, not an installer.

### Pantheon · code 46

Two settlements can now take root inside one active Surface Lab. Their people
burn through their own supplies, build, and trade. A caravan that reaches a full
warehouse keeps its goods until there is room. Use **Pan** to inspect a settlement
or citizen, then switch tabs in the Observatory to read what happened. **World
controls → Visual settings** lets you preview day/night and choose a graphics budget
without changing the saved world.

[Pantheon release notes](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.3) ·
[Integration PR](https://github.com/ShamelesAbyss/DEMIURGE/pull/142) ·
[Procedural settlement stages](docs/media/pantheon/settlement-progression-stages.png)

The gallery shows host-rendered output, not a phone screenshot.

### Hearthwatch · code 47 candidate

**World controls → Find a settlement** lists live settlements by name,
population and map position. Tap one to center it and open the Observatory
without changing zoom or the save. **Quench** supports a single tile, the
original cross, or a 13-tile brush. Snowy regions use world-anchored,
procedural wind lips, ice bowls, and slate ridges.

[Candidate notes and verification scope](docs/releases/hearthwatch-candidate.md).
The signed Android download above is still Pantheon v0.0.3.

### AION · what the engine upgrade changes

[Android build 44](https://github.com/ShamelesAbyss/DEMIURGE/pull/111) compiles the released AION Vulkan renderer and its exact bundled shaders. The archived First Life world reopened and replayed its next Step exactly in the native host test. This is save compatibility evidence on the host, not an Android in-place upgrade.

DEMIURGE still owns its simulation and saves. The renderer pin does not turn on AION's new population, streaming, scheduling, or other simulation modules, and the presence of new shader code does not activate new effects by itself.

## Build and verify

- **Engine:** [EIDOLITH v0.6.0 · AION](https://github.com/ShamelesAbyss/EIDOLITH/tree/2fd856309ec4ab59da8cbd4d62896404790d1c62) in v0.0.2 and on main; the archived First Life build uses LEVIATHAN
- **Runtime:** Rust owns world state and simulation; C++17 and JNI connect the Android host to the native Vulkan renderer. The package verifies the pinned LUMEN II shaders and a narrow, documented foreground-particle patch.
- **Art:** The game generates its terrain and sprites in code. See the [nine-biome art plan](docs/OBJECTIVE.md#nine-biome-art-plan). This README’s banner and release capture are documentation, not game assets.

With the pinned Rust 1.100.1 toolchain:

```sh
cargo test --locked --offline --workspace
cargo build --locked --offline --release -p demiurge-lumen-host --target aarch64-linux-android
```

For packaging, follow [Android ARM64 build instructions](android/tools/README.md). The build creates an **unsigned** APK; it is not a replacement for the release download. See the [release gates](docs/RELEASE_GATE.md), [engine provenance](docs/THIRD_PARTY.md), and [development objective](docs/OBJECTIVE.md).

[Changelog and exact checkpoints](CHANGELOG.md) · [Pull requests](https://github.com/ShamelesAbyss/DEMIURGE/pulls) · [All releases](https://github.com/ShamelesAbyss/DEMIURGE/releases)
