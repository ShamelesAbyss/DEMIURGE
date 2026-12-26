# Surface Lab · bounded in-world experiments

This follow-on candidate connects the Rust cellular automaton to the actual
EIDOLITH Vulkan terrain map. Select **STEP** and tap a world tile to start a
32×32 experiment around it. The amber boundary identifies the active patch.
Tap **STEP** and the map inside that patch to advance one deterministic tick.
A tap outside the patch does not relocate or alter the simulation.

- Water and Lava tools add a finite dose to the chosen tile **inside** the
  experiment. These liquids flow downhill on STEP, compete for finite capacity,
  and react into steam and solid stone. Lava can ignite dry fuel. Burning and
  cooled/scorched surfaces use separate generated atlas tiles, not reused files.
- Outside the active patch, the previous biome-painting brushes and autosave
  are unchanged. Forest paints a biome but does not reinitialize the fuel of
  an already running experiment.
- The experiment uses closed boundaries. It starts from the seeded/painted
  terrain and runs only on explicit taps; there is no full-map or background
  simulation. Wet physics, fuel, and step count are **temporary experiment
  state** and reset on process reopen. DME1 continues to save biome edits.
- Static offline evidence: 72 Rust tests, including terrain edits, active patch
  conservation, untouched cells outside the patch, and projected tile changes.
  The Android lifecycle workaround and this candidate's pixels and input still
  need device testing. The prior editable sandbox test binary is unchanged.

No owner-installable release. No measured Fold frame rate, full-world fluid
simulation, automatic rain control or civilizations in this slice.

Unsigned `0.1.3-surface` code 4 compiled for ARM64 with the pinned LUMEN
renderer, Android SDK 35, NDK r27c and Rust 1.100.1. Size: 2,411,292 bytes.
SHA-256: `f1e849274589f7bde59651cd1f9d3870037c673d43a6ca169130685f82ea01f6`.
The static verifier found the expected Vulkan renderer and 16 KiB alignment
with no bundled visual assets. This APK is unsigned and was not run.
