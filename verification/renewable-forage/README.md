# Optional renewable-forage witness

Run `bash verification/renewable-forage/run.sh` with local Rust 1.100.1 and
the exact Git object `a3966fd9e7d1ac0f57920fa688c8f3935e4e0926`.
The script archives that revision, adds one test in temporary files, and
runs it offline. It does not test or change shipping forage generation,
save formats, input, Android builds, or user saves.

The QA fixture sets depth 3 once on a seeded low point (not the Rain tool,
which normally adds 32). Native Steps must retain that shallow water
without replenishing it. Dry depth 0 and flooded depth 32 receive no
credit. A 15-unit **QA** cap accepts 1 when stock is 14 and does not lower
existing stock 50. This is neither a new cap in the game nor tree recovery.

The fixture manually stages up to four forage units through the existing
wildlife checkpoint. The verifier checks that this staging changes exactly
the single forage field, preserves all physical fuel, terrain, camp state,
and actor IDs, and yields valid DME3. A real native Grazer action is used
once. Three actual native Steps absorb each measured credit as four units
of grazing, with no new actor, and preserve the forage and energy ledgers.
An unstaged native control loses one energy and cannot eat empty forage.
The native DME3 reopens exactly; ordinary Steps from continuous and
interrupted hosts are compared again after the last staged credit.

This establishes a viable input-and-accounting seam for future work. It
does not implement autonomous forage regeneration, restore forest fuel, or
credit camp timber or food.
