# Surface Lab weather tools

Select **Rain** and tap the map to start a paused Surface Lab at tick zero,
already wet where the rain landed. Step and valid wildlife placement can
also start a Lab. Rain adds water in a five-cell cross, clipped at the
Lab's edges; each tile accepts up to 32 added units per tap. The outline
marks only cells that accepted water. **Ignite** lights one dry, fueled
tile. Once a Lab is active, outside taps cannot move or replace it. Rejected
ignition and fully saturated rain do not count as changes or queue a save.

These actions do not advance time. Use Step or Time to watch water spread,
fire consume fuel, and wildlife react to the changed terrain. Rain on burning
ground affects the next simulation tick; it is not an instant erase. As with
the earlier Water and Lava tools, the lab uses finite local physics, not
whole-world weather. The brush edits real Rust state. Visible terrain IDs
are derived from that state, and successful actions use the existing DME2
checkpoint path (DME2 for a Lab without a camp).

The host tests exercise the actual toolbar/tile hit coordinates, native
brush results, updated Vulkan submission IDs, and a Rust save round-trip.
Device pixels, gesture behavior and cold reopen are still separate tests.

See [Drain a Surface Lab](M9_SURFACE_DRAIN.md) for controlled water removal.
