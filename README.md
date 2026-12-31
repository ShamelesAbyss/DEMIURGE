<p align="center">
  <img src="docs/media/branding/apotheosis-banner.gif" width="960" alt="DEMIURGE: Apotheosis — The Ascension of Worlds. A sunlit realm of rivers, mountain keeps, and a walled citadel.">
</p>

<h1 align="center">DEMIURGE</h1>
<p align="center"><strong>Raise the land. Let the world answer.</strong><br>
An original god sandbox for Android, built in Rust and rendered natively in Vulkan by EIDOLITH.</p>

<p align="center">
  <a href="https://github.com/ShamelesAbyss/DEMIURGE/releases/latest"><strong>Get the latest signed APK</strong></a> &nbsp;·&nbsp;
  <a href="docs/APOTHEOSIS_HANDOFF.md">Technical handoff</a> &nbsp;·&nbsp;
  <a href="docs/AESTHERA_VISUAL_BIBLE.md">Art direction</a> &nbsp;·&nbsp;
  <a href="docs/media/branding/apotheosis-banner.jpg">Still banner</a>
</p>

## Living Kingdoms · development track

One persistent realm connects rivers and wetlands, wildlife, six founder
cultures, caravans, flood refuge, negotiated truces and paid outpost
expeditions. It runs on [EIDOLITH v0.8.0 ETHELIA](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.8.0)
and keeps one authoritative Rust world behind the native Vulkan view.

| Try this | What the world does |
| :--- | :--- |
| **World → Places** | Open the full Atlas, visit a real town, or pinch back into any spot. **Return** restores your earlier view if you only looked. |
| **Chronicle** | Read actual deliveries, arrivals, births and accords, then visit an available site. |
| **Founders’ Road** | Send two existing adults with real food and timber. They cross on foot and build a paid outpost under their original polity. |
| **River Crossing** | Flood a live caravan route. Drain it and watch the same shipment finish. |
| **Watercourse / Wetland Nursery** | Send water downhill, or watch real forage keep a shoal alive until you drain its habitat. |
| **Life → Species / Dusk Prowler Den** | Place suitable wildlife or pay timber for one persistent hunter. A dead resident does not respawn. |

Close-up terrain uses continuous meadow and woodland pigment, softer shore
corners, foothill overlooks and footpaths from actual resident traffic.
The [Android test guide](docs/LIVING_KINGDOMS_QA.md) includes exact recipes,
save-reopen checks and limits for each sandbox.

**Availability:** this is the [development branch](https://github.com/ShamelesAbyss/DEMIURGE/pull/149),
not the latest signed public APK. Get signed installs from
[GitHub Releases](https://github.com/ShamelesAbyss/DEMIURGE/releases).
Host benchmarks and ARM64 package checks are not physical-device results.

## Apotheosis · The Ascension of Worlds

Start with a seed. Cut a river through a valley, call rain, bring in wildlife, or watch fire redraw the edge of a forest. Apotheosis gives that experiment its own playable Android realm, built around painterly terrain and sprites placed from live world state rather than a fixed illustration.

| What to try | Where to find it |
| :--- | :--- |
| **Make a realm** | Open **Apotheosis** from the main screen or **World Files**. Enter a seed and choose a size and world shape. |
| **Sculpt and intervene** | Tap **Powers** to pick from 29 actions, including **Generate lake**, **Paint forest**, **Rain**, **Quench**, and **Meteor shower**. Adjust the footprint under **Brush**. |
| **Explore the land** | Drag to pan or pinch to zoom. Painterly scenery follows the terrain; authored wildlife can appear in the live world. |
| **Watch or take a turn** | Use **Play**, **Pause**, or **Step** to see what changes. |
| **Return to your realm** | Tap **Save**, then open Apotheosis again. It has a separate DME5 file; it does not convert or overwrite your Pantheon world. |

**Availability:** code 48 is the Apotheosis Android build. Use [GitHub Releases](https://github.com/ShamelesAbyss/DEMIURGE/releases) for signed installs. The source tree may be ahead of the latest packaged release.

## The painterly world

<p align="center">
  <a href="docs/media/apotheosis/00_demiurge_painterly_hero_vista.png"><img src="docs/media/branding/aesthera-studio-preview.jpg" width="840" alt="Studio composition showing forest clusters, winding waterways and bridges, snow-capped peaks, and a walled town."></a><br>
  <sub>AESTHERA III studio composition from DEMIURGE's art library. Not an Android gameplay screenshot.</sub>
</p>

[Before and after](docs/media/apotheosis/01_before_pantheon_vs_after_painterly.png) · [Lighting studies](docs/media/apotheosis/02_painterly_lighting_moods.png) · [Weather and powers](docs/media/apotheosis/03_painterly_powers_and_weather.png) · [Atlas and provenance](docs/ASSET_MANIFEST.md)

- **Art:** eight gouache terrain swatches and a 32-sprite painterly atlas are packaged; the realm requires both terrain and sprite textures before it starts.
- **World:** seeded terrain and biome-driven props, changing surface conditions, and a Rust ecosystem. The painted stag, drake, and prowler have authored sprites; other species use the native fallback art.
- **Engine:** the Android host sends DMR3 terrain, lights, and layered quads to the pinned [EIDOLITH v0.6.0 AION](https://github.com/ShamelesAbyss/EIDOLITH/tree/2fd856309ec4ab59da8cbd4d62896404790d1c62) renderer. The scene is rendered in Vulkan, not shown as a pre-rendered map.

## Two ways to play

**Apotheosis** is the new painterly sandbox. **Pantheon** is still the established world mode, with Surface Lab weather, camps, settlements, trade, and its existing save and backup system. Back up an existing world before updating, and install over the previous signed build rather than uninstalling first.

The broader Apotheosis source includes deeper civilization, neural, audio, and interface systems. The new Android realm does **not** expose the full civilization progression, Sovereign panels, adaptive audio, or all 48 powers. The reference galleries show visual direction, not a promise that the game can reproduce every scene in them.

## What was verified for Apotheosis

| Check | Result |
| :--- | :--- |
| Locked Rust workspace | 277 tests passed |
| Real Android packet decoder | A screen-coordinate lake cast changed a DMR3 terrain tile; malformed packets rejected |
| Save and reopen | DME5 terrain and ecosystem replay passed; legacy AION save replay passed separately |
| Android release build | Non-debug ARM64; both painterly atlas hashes and embedded AION SPIR-V checked; 16 KiB ZIP and ELF alignment |
| Physical Fold | Unverified; no sustained frame-rate, battery, or thermal claims |

[Build Android from source](android/tools/README.md) · [Save and Android handoff](docs/APOTHEOSIS_HANDOFF.md) · [Benchmark methods and limits](docs/APOTHEOSIS_BENCHMARKS.md)

## Project history

[Full changelog](CHANGELOG.md) · [Pantheon](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.3) · [AION](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.2) · [First Life](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.1)

<details>
<summary>Earlier test builds, features, and engine checkpoints</summary>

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


</details>
