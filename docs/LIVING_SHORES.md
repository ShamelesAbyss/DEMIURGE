# Living Shores · source checkpoint

This source-only checkpoint stacks on [Timber Shelter](https://github.com/ShamelesAbyss/DEMIURGE/pull/32). It is not a new Android build or release.

- The camp panel shows the site condition separately from lumber and supply-route status. Rain can make the actual site **WET** without moving the timber ledger or advancing a tick. **SITE OPEN** is not a construction promise; supplies, workers and construction rules still matter.
- Prowlers stretch forward and gather their weight through the existing sprite loop. The artwork changes only the five Prowler slots; the game has no new predator behavior, timing or locomotion.
- An ebb-line sediment band refines existing wet sand tiles along actual shallows. This is seeded shoreline art, not animated water or a change to depths, material IDs or shoreline simulation.
- Native regression coverage now follows an animal selection through camera motion, death, discarded restore and explicit restore commit. The panel clears upon a successful replacement before a stable ID can refer to a different world.

Host and CPU comparisons are not device screenshots or evidence of runtime performance on Android.
