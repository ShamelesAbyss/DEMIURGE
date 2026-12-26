# DEMIURGE v0.0.2 · Clockwork

**Release candidate notes.** This is not a download announcement. The signed Android update is not published yet.

Shape the world with a meteor, watch the land react, and keep separate worlds for experiments.

## What’s new since First Life

- **Meteor is a real god power.** It adds lava and can ignite nearby dry fuel. A successful first strike can start a paused Surface Lab; use **Step** to watch what follows. It does not make a crater.
- **Paint with more control.** Pick circle or square brushes at multiple sizes. The map has nine visually distinct procedural terrain types, from deep ocean and shallows to snow and lava.
- **Run the Lab at your pace.** Pick its speed directly, pause it, or advance one step at a time.
- **Keep experiments separate.** Create a detached copy from a name and seed; it does not replace your active world until you separately confirm activation. Inspect the previous world without replacing the current one.
- **Native EIDOLITH v0.5.0 NOOSPHERE.** Clockwork uses the released engine revision and the direct Vulkan renderer. The game does not enable adaptive villagers or world-scale civilizations.

## Android verification

This candidate targets Android ARM64, requires Vulkan, and was built from the [exact source tree merged in #41](https://github.com/ShamelesAbyss/DEMIURGE/commit/ccc5a0b4780ed96ad50b6a035e6c85d51b3629b4). [197 Rust tests passed](https://github.com/ShamelesAbyss/DEMIURGE/actions/runs/51997208364), the package passed native and 16 KiB alignment checks, and the archived First Life save reopened and matched the next native simulation step byte-for-byte. The signed in-place Android upgrade is still unverified. No physical Fold performance claims.

The public release tag is `v0.0.2`; Android identifies this package as `0.1.39-clockwork` (version code `41`). To reproduce the candidate, use the released EIDOLITH commit `8be5e885e94770352b965be508c9e097e6425de0` in the Android build instructions. The older engine hash still written in the source snapshot’s setup guide is not accepted by its build script.

Later work such as Unlit Shelters and the optional NOOSPHERE water-audit experiment is not in this candidate.
