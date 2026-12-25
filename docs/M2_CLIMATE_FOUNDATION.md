# Milestone 2 · Climate and terrain inputs

This is preparatory simulation and render input, not yet the Android world map.
It does not change the frozen Milestone 1 device-smoke binary.

- Fixed-point, four-octave climate sampling preserves global coordinates across
  viewports and deterministically supplies elevation, moisture and temperature.
- Nine original Rust-generated RGBA tile patterns use EIDOLITH atlas IDs 32–40.
  The composer clamps 2 px gutters and does not touch unrelated atlas slots.
- A bounded 128×128 render-input window maps every sampled biome to its
  matching atlas ID. Overlapping windows agree exactly; malformed windows
  leave the caller's output unchanged.
- In the seeded regression sample (64 seeds, 262,144 samples), all nine
  categories occurred and about 97.3% of sampled neighboring pairs shared a
  category. This checks spatial coherence, not ecosystem balance or frame rate.

Run `cargo test --workspace --locked --offline`: 22 Rust tests including the
new climate, atlas and viewport coverage. The next step is wiring this input
to the pinned native renderer while respecting the Android device gate.
