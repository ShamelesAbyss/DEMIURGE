# DEMIURGE development builds

This is the index of saved source checkpoints, not a list of APK downloads.
Every row links to the exact source commit. Source previews are labeled
separately from installers. Installable APKs belong under [GitHub Releases](https://github.com/ShamelesAbyss/DEMIURGE/releases) only after signing and device verification.

| Android code | Source checkpoint | What changed | Verification |
| ---: | --- | --- | --- |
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

The first installable handoff still needs an integrated release candidate, device verification and an
appropriate persistent signing identity. No claim of physical Fold coverage.
