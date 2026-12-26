# Surface Lab weather tools

Start a lab with Step or a valid wildlife placement. While inside its amber
boundary, select **Rain** to add water on a five-cell cross, or **Ignite**
to light one dry, fueled tile. Rain clips at the lab's edges and each tile
accepts only the amount it can hold (up to 32 added units per tap). Outside the
lab neither tool starts, moves, nor mutates the experiment. Rejected ignition
and fully saturated rain do not count as changes or queue a save.

These actions do not advance time. Use Step or Time to watch water spread,
fire consume fuel, and wildlife react to the changed terrain. Rain on burning
ground affects the next simulation tick; it is not an instant erase. As with
the earlier Water and Lava tools, the lab uses finite local physics, not
whole-world weather. The brush edits real Rust state. Visible terrain IDs
are derived from that state, and successful actions use the existing DME2
checkpoint path.

The host tests exercise the actual toolbar/tile hit coordinates, native
brush results, updated Vulkan submission IDs, and a Rust save round-trip.
Device pixels, gesture behavior and cold reopen are still separate tests.

See [Drain a Surface Lab](M9_SURFACE_DRAIN.md) for controlled water removal.
