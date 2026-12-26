# Surface simulation · deterministic CPU groundwork

A separate small-grid Rust automaton models flowing water and lava, rain,
evaporation, fuel, and fire. It accepts up to 64×64 row-major cells and uses
closed boundaries. Flow is strictly downhill, capacity-bounded, and applied
from snapshot proposals, so content does not cascade across multiple cells
in a single tick. A water/lava reaction consumes one unit of each liquid and
accounts for one unit of steam and one unit of solid stone. Rain rejected at
capacity is detectable; dry neighboring fuel can ignite, consume energy
and burn out, while water puts out fire.

Tests cover identical replay, mass accounting and flow contention, closed
edges, post-flow quenching and no same-tick fire cascade. The module is not
yet connected to the 512×512 Android world, game saves or Vulkan effects.
The older frozen APK still paints biome appearances only. Do not claim that
fire or fluid behavior is already visible or installed, or that the stand-alone
tick establishes full-world Android performance.
