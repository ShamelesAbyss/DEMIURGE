# Camp supply traces

Open the Camp inspector to see green food and amber wood traces, with a square marking each selected supplier. Paths attach to world tiles while panning and zooming. At distant zoom they are hidden rather than reduced to subpixel noise. Close the inspector to clear the overlay.

The trace represents the **first reachable tile with available stock** for each resource, in the same row-major order as gathering. If more sources are needed to meet the tick's quota, they may still contribute. This is an inspection trace, not a unit animation, claim that a unit traveled, or forecast of terrain after the next tick. Paths use the existing safe cardinal traversal and use a deterministic shortest path to that first supplier, not necessarily the closest supplier in the patch.

Resource labels distinguish:
- **NO STOCK:** no remaining productive stock for this resource.
- **FLOOD CUT:** none currently reachable, but at least one live supplier would be reachable if water depth alone were ignored; fire and lava still block the diagnostic.
- **ROUTE CUT:** no reachable live supplier even if water were ignored.
- **HOMES FULL:** no new shelter can be built, so wood is not gathered.
- **UNSAFE** and **NO PEOPLE:** no paths are shown for an invalid site or an empty population.

The diagnostic observes paused terrain changes without consuming supplies or advancing simulation. Foreground paths use existing solid Vulkan quads, not a save field or a new texture. No change to DME, engine dependency, terrain rules, camp economics, or per-unit AI. Verification is host-side; no Android or physical Fold run is implied.
