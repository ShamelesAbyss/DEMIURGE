# GENESIS shadow habitat probe (host only)

This deliberately does **not** enable GENESIS in DEMIURGE. It uses a disposable
headless world and read-side snapshots from the production native input path.
No file from a player world is needed. No player save, game/renderer dependency,
Android build, or engine source is written.

## Run

Check out official [AION v0.6.0](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.6.0)
at `2fd856309ec4ab59da8cbd4d62896404790d1c62`. From this game checkout run
`verification/aion-genesis-shadow/run.sh /path/to/eidolith` with Rust 1.100.1
and Python 3 available. Cargo uses only those local sources, offline, inside a
disposable build directory. It builds neither the Android app nor the renderer.

The scratch manifest disables engine defaults and explicitly enables both
`genesis-alife` and `legacy-subsystems`. On this pinned release,
`genesis-alife` alone fails to compile: CORTEX, HEREDITAS and MNEMOSYNE are
gated separately. No Cargo feature change is made in either source tree.

## Observed trace

Replayed at game `7e2037c3b7c29b30e05668aff0265687c103ad77` and
`64e8a1145e089cdbf5264ccfe05ef93a25e2064d`. Seed 4507: native Step starts
the Lab; then the real Rain, Drain and Meteor tools act at tile (261,261).
Each read covers the same 5×5 area. DEMIURGE foliage stock on currently
passable cells is the shadow's food observation. Standing water is a moisture
proxy; flooded cells and fire/lava contribute to aggregate hazard. Temperature
is held at 20°C rather than represented as a game observation.

| Native phase | Passable cells | Accessible game forage | Flooded / burning / lava | Shadow suitability | Shadow energy after 8 ticks |
| --- | ---: | ---: | --- | ---: | ---: |
| Initial | 25 | 1250 | 0 / 0 / 0 | 0.800 | 405 |
| Rain | 20 | 1000 | 5 / 0 / 0 | 0.640 | 405 |
| Drain | 25 | 1250 | 0 / 0 / 0 | 0.800 | 405 |
| Meteor | 20 | 1000 | 0 / 4 / 1 | 0.500 | 381 |

GENESIS is initialized independently for each observed phase, with the same
seed and three synthetic herbivores. Three remained alive in each run. The
short experiment freezes learning and suppresses births to isolate the habitat
input. It asserts deterministic duplicate runs, exactly matching dry/Drain
traces, and unchanged game wildlife checkpoints through no-step weather.
Another assertion compares the exact in-memory game snapshot before and after
the GENESIS run. Rain changed suitability and exposed forage, not the final
energy for this food-rich sample. These local proxies are not balance defaults,
temperature sensing, a demo of evolution, or visible production behavior.

## Why this is not wildlife migration

DEMIURGE owns per-tile occupancy, routes, heat, conserved forage, actor IDs,
native quads, and DME2/DME3 state. GENESIS owns habitat-level movement, food,
age, breeding, and lineage. Whole habitats cannot tell it whether a route is
passable or two animals are adjacent. A read-side diagnostic is safe; using
GENESIS movement, births, or food withdrawals to control these game actors
would require an explicit authority/validation contract rather than running
both simulations over the same resources.

The separate codec witness is an intentional **gap check**, not a save feature.
In AION's GNS2 v1, custom life-stage/reproduction configuration isn't fully
encoded. The readback produces the same `state_hash` immediately but can
continue differently: the pinned witness reopens ages 2/4/6 as 8/55/80, and
after four more ticks has 0 live organisms on the direct path and 2 on the
restored path. Source inspection also shows learned/recurrent controller state
and episodic/spatial memory aren't serialized by this codec. The hash does not
cover them. Do not substitute GNS2 for a DEMIURGE save or rely on it for
behavioral continuation.
