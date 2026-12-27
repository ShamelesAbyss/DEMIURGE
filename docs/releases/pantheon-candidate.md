# Pantheon integration candidate · Android code 46

**Not released.** The latest signed release is [v0.0.2 AION](https://github.com/ShamelesAbyss/DEMIURGE/releases/tag/v0.0.2), Android code 44. Tidal Shelf code 45 is a separate, earlier unsigned source cut. Neither code 45 nor code 46 is a signed update.

## What this candidate adds

- Place a second Camp at a valid site in the same active Surface Lab. Both settlements retain their own people, resources, and records. A rejected placement leaves the old save untouched.
- Tap settlements and inhabitants with Pan to see their stock, history, and activity in the Observatory. Compact cards leave the god-tool toolbar accessible.
- World controls → Visual settings lets you switch the day/night cycle and choose Efficiency, Balanced, Performance, or Overdrive for the current session. These controls do not alter the world save.
- Civilization sprites and building stages use the in-house procedural Aurelia atlas; terrain and effects use EIDOLITH v0.6.0 AION.
- Older AION saves can still reopen and advance as before. Pantheon saves persist both settlements; migration preserves old harvest capacities instead of granting new food. Flooded or unloaded cells cannot produce the same activity as dry, active land.

The shipped host uses one active Surface Lab. Multi-region engine adapters and desktop population benchmarks do not establish cross-region Android gameplay, phone FPS, thermals, or a 10,000-citizen production budget. The four profiles are fixed game-side budgets, not an adaptive performance guarantee.

## Verification before release

- Run exact-current-main host tests and the official AION native save migration replay.
- Verify unsigned ARM64 packaging and native provenance on the same integration tree.
- On Android, upgrade the signed AION build with a representative save; exercise Camp, Step, save/reopen, Observatory tabs, compact/unfolded layouts, and Vulkan sprite/lighting output. Record actual device results separately.
- Use the existing verified release identity, then verify the published APK and exact source tag. Never substitute a debug APK or present a static package as device-tested.
