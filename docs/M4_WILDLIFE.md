# Fauna in the Surface Lab

Start a bounded experiment with **STEP**. On ordinary seeded land, the
experiment can include up to four grazers and one prowler. Fully flooded or
otherwise inhospitable patches can start without land animals. Use STEP again
to advance terrain and fauna together. Grazers consume finite local forage,
and prowlers can gain energy only from a confirmed kill. The experiment uses
the current terrain for passability: deep water, lava, and burning cells
block land animals. No world-time or simulation work is inferred from frame
callbacks. Animal positions and the active physics patch remain temporary;
persisted biome painting is unchanged.

EIDOLITH draws transparent Rust-generated sprites as terrain-atlas overlay
quads, not screen-space substitutes or imported art. Two original species
each have four walking poses and a separate idle cell. The selected pose is
derived from actual tile movement; the camera/atlas pipeline does not steer
fauna. This edition advances discrete poses on STEP. It does not claim
real-time interpolated walking, breeding, villages, or full-map ecology.

The Rust tests cover deterministic replay, bounded population, changing
ford passability, finite forage, energy, hunts that cannot double-count
prey, wildlife in the real starting patch, visible-quad placement, atlas
gutter and alpha integrity, and absence of land animals in a completely
flooded patch. The Android candidate remains device-untested.

## Build evidence

The Rust workspace passed 86 tests. The ARM64 `0.1.4-wildlife` code 5 package
linked pinned EIDOLITH LUMEN and passed independent static Vulkan, ABI, 16 KiB
alignment and no bundled visual asset checks. Unsigned APK: 2,443,492 bytes,
SHA-256 `c74764eb0609e030dfa76ab945c1edc4520cf3eecc935a705ba001971cff03ff`.
It was not installed or run, and does not replace the approved-artifact gate
for any older candidate.
