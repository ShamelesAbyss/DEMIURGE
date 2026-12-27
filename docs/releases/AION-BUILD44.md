# DEMIURGE · AION Android build 44

**Release candidate notes.** Build 44 is unsigned. The public installable release is still [First Life v0.0.1](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.1).

## Shape the land. Watch it respond.

**Call down a Meteor, or stop a fire with Quench.** Meteor deposits real lava and can ignite nearby dry fuel. Quench puts out nearby flames inside the Surface Lab without flooding the ground or advancing the clock. Nearby fire can spread back. Rain and Drain outline the exact tiles they changed.

**A world that pushes back.** Forest patches look less like a grid of repeating tiles. Settlers prioritize usable timber before fire reaches it, and flooded camps can report a surviving food route separately from timber work. Wildlife travels away from fire and lava edges while still responding to immediate predators.

**More control when experimenting.** Pick the size and shape of terrain brushes and the speed of the Surface Lab. Create separate seeded world copies and inspect the previous world without changing your active save.

## Engine and verification

- **Renderer:** [EIDOLITH v0.6.0 AION](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.6.0), using the released native Vulkan code and exact bundled shaders. The source pin does not enable AION's population, freeze/thaw, profiling, or other experimental systems in player worlds.
- **Source:** [exact merged build tree](https://github.com/ShamelesAbyss/DEMIURGE/commit/988511824518ae25d2709b4a50c03adf9a3a2bb7) / [#111](https://github.com/ShamelesAbyss/DEMIURGE/pull/111). The later wildlife heat and forage readouts are not in build 44.
- **Checks:** 204 Rust tests, seven engine provenance checks, unsigned ARM64 packaging and 16 KiB alignment. The archived First Life fixture reopened byte-for-byte and matched the next native Step. Signed Android installation and physical Fold behavior remain unverified.
- **Package identity:** `com.shamelessabyss.demiurge`, Android `0.1.42-aion`, build code `44`. The internal Android version is not a GitHub release tag.
