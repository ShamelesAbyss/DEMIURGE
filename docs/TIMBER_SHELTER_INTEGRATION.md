# Timber Shelter · source checkpoint

This source-only development checkpoint builds on [Living Observatory](https://github.com/ShamelesAbyss/DEMIURGE/pull/31). It is not a numbered Android build or release.

- The camp's live timber ledger shows the wood shortfall for the next home. In the native packet check, a real harvest of four wood reduces the deficit from twelve to eight. **HOME WOOD READY** only identifies the timber threshold; food, working access and camp conditions still matter. Construction rules and save formats do not change.
- Existing timber shelters receive a clearer eave, chimney and supporting posts. This is procedural art confined to the existing timber shelter atlas slot, not a new structure or collision change.
- The [wet-camp replay](https://github.com/ShamelesAbyss/DEMIURGE/pull/29) adds checks for clock rates, pause/suspend, and reopening. It is test-only; after reopen it allows the documented transient wildlife animation UV differences without excusing simulation or terrain differences.

Host packet and CPU atlas checks do not measure device rendering, thermal behavior, or frame rate.
