# DEMIURGE development builds

**Source candidate: Operation Apotheosis (`0.2.0-apotheosis`, code 48).** Full living-world transformation on top of Pantheon v0.0.3 + Hearthwatch PR #143: pinned `EIDOLITH v0.6.0 AION` (`engine_bridge.rs`), **COSMOGENESIS** (`256²..8192²`, 8 archetypes, 16 biomes), **OMNISPHERE** sparse LRU regions + `DME5` chunked persistence, **ANTHROPOS** (`CORTEX` + `HEREDITAS` + `MNEMOSYNE` + `ANT1`/`BRN1`/`MNM1`), **BIOSPHERE** (16 species), **DIVINITY** (48 god powers), **PANTHEON ASCENDANT** (7 eras, 4 cultures, 26 structures, 4 Wonders), **EUPHONIA** (24 kHz stereo PCM adaptive audio), **AESTHERA** (`2048×2048` atlas + original key art & 8 studio transparent sprites + sunlit diorama compositor), **MORPHOS**, **CELESTIAL**, **SOVEREIGN** UI & `DMR3` 4-atlas Vulkan bridge. Source handoff only — not a signed APK release. See [`docs/APOTHEOSIS_HANDOFF.md`](docs/APOTHEOSIS_HANDOFF.md).

This is the index of saved source checkpoints, not a list of APK downloads.
Every row links to the exact source commit. Source previews are labeled
separately from installers. Installable APKs belong under [GitHub Releases](https://github.com/ShamelesAbyss/DEMIURGE/releases) only after signing and device verification.

**Android candidate: [0.1.45 · Hearthwatch](docs/releases/hearthwatch-candidate.md), code 47.** Find settlements directly, put out fires with three brush sizes, and explore more varied snowy ground. This is not a signed release.

**Source preview: [River Signs](docs/RIVER_SIGNS.md).** Terrain renders seed-locked hill terraces without changing biome rules. Rain and Ignite report when an action has no effect. This is a source checkpoint, not an Android release.

**Source preview: [Timber Ledger](docs/TIMBER_LEDGER.md).** A real stockpile shows beside the camp only while it holds timber. Camps stop harvesting when the remaining homes are fully funded, leaving the surplus in the forest. No new APK or Android version.

**Source preview: [Wildlife Trails](docs/WILDLIFE_TRAILS.md).** A ground ring follows the inspected animal, nearby wildlife no longer senses targets through an impassable short route, and a gesture started before a surface resize cannot edit the new view. No new APK or Android version.

**Source preview: [Hearth Routes](docs/HEARTH_ROUTES.md).** Camps feed residents before committing timber to shelters; backup inspection and world copies remain reachable when the Android header is hidden. Grazers lower their heads on real forage ticks.

**Source preview: [World Signs](docs/WORLD_SIGNS.md).** Camps explain when food takes priority over timber; the live-world inspector shows the seed, Surface Lab, and camp without touching backups. Quenched lava has a more distinct cooled-stone texture.

**Source preview: [Second Hearth](docs/SECOND_HEARTH.md).** Safely reopen an abandoned camp by paying two real meals; tool receipt and Android surface evidence are visible without touching saves. Burn scars use seeded bare ash and broken stems.

**Source preview: [Floodwatch](docs/FLOODWATCH.md).** A shelter can keep food reachable through shallow flooding, and a contextual prompt shows new players how to start their first Lab. Active fire reads as staggered flames before the existing ash stage.

**Source preview: [Starfall](docs/STARFALL.md).** Meteor drops real lava and ignites nearby dry fuel, named worlds can be generated from a seed, and camps salvage threatened food before fire spreads.

**Source preview: [Wild Frontiers](docs/WILD_FRONTIERS.md).** Paint radius can be adjusted without moving existing toolbar targets. Joined wet-sand bands follow every real shallow edge, without changing water or terrain rules. No new APK or Android version.

**Internal Android candidate: [0.1.30 · River Signs](docs/RIVER_SIGNS_ANDROID.md), code 32.** Seed-locked hill terraces refine the view without changing biome rules. Rain and Ignite report when an action has no effect. This candidate is unsigned and unreleased.

**Internal Android candidate: [0.1.31 · Wild Frontiers](docs/WILD_FRONTIERS_ANDROID.md), code 33.** Adjustable terrain brush sizes keep their native touch targets, while wet-sand bands follow shallow corners and opposite edges. This candidate is unsigned and unreleased.

**Internal Android candidate: [0.1.32 · Wildlife Trails](docs/WILDLIFE_TRAILS_ANDROID.md), code 34.** Prowlers find a short way around lava, a ground ring tracks the inspected animal, and resize cancels old gestures. Unsigned; no new device verification or public release.

**Internal Android candidate: [0.1.33 · Hearth Routes](docs/HEARTH_ROUTES_ANDROID.md), code 35.** Food-first camps, real browsing poses, and direct read-only access to the automatic recovery copy. Unsigned and unreleased.

**Internal Android candidate: [0.1.34 · World Signs](docs/WORLD_SIGNS_ANDROID.md), code 36.** Food holds are visible on camp timber routes, the active world can be inspected without writes, and quenched lava uses distinctive stone art. Unsigned and unreleased.

**Internal Android candidate: [0.1.35 · Second Hearth](docs/SECOND_HEARTH_ANDROID.md), code 37.** Restore access to food, reopen an abandoned camp, and read the aftermath of fire. Unsigned and unreleased.

**Internal Android candidate: [0.1.36 · Floodwatch](docs/FLOODWATCH_ANDROID.md), code 38.** Sheltered camps can ration food through shallow flooding, new players get contextual Lab help, and active fires use staggered flames. Unsigned and unreleased.

**Internal Android candidate: [0.1.38 · Biomecraft](docs/BIOMECRAFT_ANDROID.md), code 40.** Distinct procedural coastlines and land materials refine world readability without changing simulation. Unsigned and unreleased.

**Internal Android candidate: [0.1.39 · Clockwork](docs/CLOCKWORK_ANDROID.md), code 41.** Choose pause, 1×, 2×, 5× or 10× directly on the native Lab clock. Unsigned and unreleased.

**Internal Android candidate: [0.1.28 · Living Shores](docs/LIVING_SHORES.md), code 30.** Camp site conditions now sit beside timber and route status; Prowler sprites and wet shoreline art are refined. Not a signed or published release.

**Source preview: [Settlement Signals](docs/SETTLEMENT_SIGNALS.md).** Camps budget food for the household after a birth; native toolbar labels fit each tool without changing tap targets. No new APK or Android version.

| Android code | Source checkpoint | What changed | Verification |
| ---: | --- | --- | --- |
| 22 | [v0.0.1 · First Life](https://github.com/ShamelesAbyss/DEMIURGE/commit/136ba41f99d16ba7664c9253dd153839cdda248a) | [Signed GitHub release](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.1): native Android sandbox on EIDOLITH LEVIATHAN with Surface Lab, wildlife, camps, backup and inspection. | Signed ARM64; Android 15 hosted SwiftShader smoke passed for launch, visible lava edit, Home return, cold reopen, backup/inspection, camp and wet cells. Physical Fold, FPS and isolated wet-glint pixels untested. |
| 21 | [0.1.20 · Canvas and Timber](https://github.com/ShamelesAbyss/DEMIURGE/commit/1209838fbd32875a115d2f523d02b1544a169cb5) | Warm camp canvas and moss-roofed timber shelters; original silhouette, alpha footprint and atlas references preserved. [Atlas comparison](https://github.com/ShamelesAbyss/DEMIURGE/blob/1209838fbd32875a115d2f523d02b1544a169cb5/verification/camp-atlas/README.md) | Native atlas decode and repeatability verified; not a separately released APK. |
| 20 | [Backup Inspection](https://github.com/ShamelesAbyss/DEMIURGE/commit/329ed1fcf53372369118f70db1cf1e7fe54777ee) | [PR #8](https://github.com/ShamelesAbyss/DEMIURGE/pull/8): inspect DME1/2/3 backups without replacing the active world. [Build notes](https://github.com/ShamelesAbyss/DEMIURGE/blob/329ed1fcf53372369118f70db1cf1e7fe54777ee/docs/M8_BACKUP_INSPECTION.md) | 129 workspace Rust tests, three desktop Rust tests, JVM safeguards and unsigned ARM64 static checks passed locally. Android picker, fold and pixels untested. |
| 19 | [0.1.18 · Wet Glints](https://github.com/ShamelesAbyss/DEMIURGE/commit/25dcc65ec3fbea8b1900b66bd3ccc2d99981ce7f) | [PR #7](https://github.com/ShamelesAbyss/DEMIURGE/pull/7): rain-wetted Surface Lab tiles can emit bounded LUMEN II glint markers. [Build notes](https://github.com/ShamelesAbyss/DEMIURGE/blob/25dcc65ec3fbea8b1900b66bd3ccc2d99981ce7f/docs/M7_WET_GLINTS.md) | 128 Rust tests and unsigned ARM64 static checks passed locally. Android launch and glint pixels untested. |
| 18 | [0.1.17 · LEVIATHAN](https://github.com/ShamelesAbyss/DEMIURGE/commit/390e1d11e673c9c7612a87e2d8144ff366fa2ac0) | [PR #5](https://github.com/ShamelesAbyss/DEMIURGE/pull/5): links EIDOLITH v0.4.0 and verifies both embedded Vulkan shaders. [Build notes](https://github.com/ShamelesAbyss/DEMIURGE/blob/390e1d11e673c9c7612a87e2d8144ff366fa2ac0/docs/M6_LEVIATHAN.md) | [Host CI passed](https://github.com/ShamelesAbyss/DEMIURGE/actions/runs/51932876498); unsigned ARM64 package passed static checks. App startup and physical-device performance untested. |
| 17 | [0.1.16 · World Backup](https://github.com/ShamelesAbyss/DEMIURGE/commit/f63a3f71b942387cde13047c722b43ea0fec85ac) | [PR #4](https://github.com/ShamelesAbyss/DEMIURGE/pull/4): export via Android file picker and verify DME1/2/3 on desktop | 131 Rust tests and JVM I/O checks; unsigned ARM64 static pass; Android picker untested |
| 16 | [0.1.15 · First World](https://github.com/ShamelesAbyss/DEMIURGE/commit/0b8aefe3ab671c7c6c454186f3aee46b35b0e2c3) | [PR #3](https://github.com/ShamelesAbyss/DEMIURGE/pull/3): camp gameplay, safe-area layout and normal isolated Vulkan startup | 125 Rust tests plus JVM/native checks; unsigned ARM64 package passes static checks; device verification pending |
| 15 | [0.1.14 · Camp inspector](https://github.com/ShamelesAbyss/DEMIURGE/commit/0710383730b70a4ffb9febaaab7ee9bf14d29522) | [PR #2](https://github.com/ShamelesAbyss/DEMIURGE/pull/2): live camp conditions, population, shelters and supplies | 125 Rust tests and unsigned ARM64 static pass; [hosted checks](https://github.com/ShamelesAbyss/DEMIURGE/actions/runs/51910389782); no device test |
| 14 | [0.1.13 · First Camp](https://github.com/ShamelesAbyss/DEMIURGE/commit/14707f45865718e61f9c1b054e1cd06a82be0875) | [PR #2](https://github.com/ShamelesAbyss/DEMIURGE/pull/2): CAMP, shelter construction, flood effects, durable camp save | 120 Rust tests, JVM storage testing, unsigned ARM64 static pass; no device test |
| 13 | [0.1.12 · Isolated trial](https://github.com/ShamelesAbyss/DEMIURGE/commit/7b8804acf6199691d8a8778b6f884cb66f402dfd) | [PR #1](https://github.com/ShamelesAbyss/DEMIURGE/pull/1): trial renderer process and foreground recovery | [Hosted checks passed](https://github.com/ShamelesAbyss/DEMIURGE/actions/runs/51900942481); [one cloud Android Home return passed](https://github.com/ShamelesAbyss/DEMIURGE/tree/f7af513c23dd358d698a3e9fdbedf2ce9f909e3e/verification/m1-isolated-scene/home-smoke) |
| 12 | [0.1.11 · Lumen service](https://github.com/ShamelesAbyss/DEMIURGE/commit/b26f6ef7eb7d7f90977ded1f428d736c95e2b601) | Separate renderer service and native world/renderer interfaces | ARM64 package and local tests; service not yet connected to game screen |
| 11 | [0.1.10 · Renderer boundary](https://github.com/ShamelesAbyss/DEMIURGE/commit/7490c223183568432c772c13991ae5a4159a9b6c) | Separate native owners, frame protocol, and mailbox | ARM64 package and local transport tests |
| 10 | [0.1.9 · Lab weather](https://github.com/ShamelesAbyss/DEMIURGE/commit/238fa66e8235359145e184e3ec12b01f7066d572) | Rain and Ignite in Surface Lab | 107 Rust tests and ARM64 package |
| 9 | [0.1.8 · Lab save](https://github.com/ShamelesAbyss/DEMIURGE/commit/97a11670c76279dbf9bfd8ca67a5e1133d51070c) | Autosave stores terrain, fluids, and wildlife; restores paused | Rust replay, JVM save-failure test, ARM64 package |
| 8 | [0.1.7 · Lifecycle trace](https://github.com/ShamelesAbyss/DEMIURGE/commit/8e755d35109e2a991daa9d47fba5b54bc7cbfb58) | Lifecycle diagnostics and visible fail-closed notice | Local tests and ARM64 package; not a recovery fix |
| 7 | [0.1.6 · Lab time](https://github.com/ShamelesAbyss/DEMIURGE/commit/5e4d9e4bab8f6d8ca97124b07a7b4102bf5bd33c) | Pause, Step, and simulation speeds | Local tests and ARM64 package |
| 6 | [0.1.5 · Wildlife tools](https://github.com/ShamelesAbyss/DEMIURGE/commit/c08279204671cb3d1e371615d72b481c180221ff) | Place grazers and prowlers | Local tests and ARM64 package |
| 5 | [Wildlife](https://github.com/ShamelesAbyss/DEMIURGE/commit/047aaff57c256ba6f219c6743928ca90c660fa9a) | Wildlife forage, hunting, and procedural movement | Local tests and ARM64 package |
| 4 | [Surface Lab](https://github.com/ShamelesAbyss/DEMIURGE/commit/37be20aacc06f5042494a411148f45f7deac94b8) | 32×32 local simulation for water, lava, and fire | Local tests and ARM64 package |
| 3 | [0.1.2 · Terrain tools](https://github.com/ShamelesAbyss/DEMIURGE/commit/32246a27c39f4e2e7b91cb66106f7318d708362b) | Real terrain brush and terrain saves | [Android evidence](verification/m3-terrain/README.md): real Vulkan pixels and cold reopen passed; Home return failed |
| 2 | [Native seeded world](https://github.com/ShamelesAbyss/DEMIURGE/commit/ff4baba5ee8ee53aebe58bde5b649ff0222a16b8) | Seeded terrain drawn through EIDOLITH Vulkan | Local tests and ARM64 package |
| 1 | [Vulkan foundation](https://github.com/ShamelesAbyss/DEMIURGE/commit/3f6aaf2e311471f2de6b2dfd7f721d5ca2aed564) | Corrected first native draw and pan build | [Android evidence](verification/m1-vulkan/README.md): cold draw and pan passed; Home return failed |

First Life is the first publicly signed installable release. The runtime checks above used hosted Android, not a physical Fold. Development checkpoints are not downloads.
