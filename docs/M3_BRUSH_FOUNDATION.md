# God tools · Rust groundwork

- Brush footprints support single tile, filled circle and repeatable seeded
  scatter. Radius is bounded to 12 cells. Footprints are clipped, deduplicated
  and world-coordinate stable, including at map edges.
- Biome changes are sparse, atomic strokes over seeded terrain. Invalid
  coordinates and over-budget edits fail without partially changing the world.
  Painting the base biome clears the override. A no-op leaves revision alone.
- The viewport cache notices a terrain edit without any camera movement and
  emits the changed EIDOLITH tile ID. A tested pixel picker matches the
  pinned Vulkan renderer's floored cell boundaries, including fractional
  pitch and no selection outside the board.
- This groundwork has not yet been connected to Android touch controls,
  published, or signed. It did not replace the separately frozen world-view
  device test. Terrain painting, autosave and simulated fire/water are distinct
  upcoming integration milestones.
