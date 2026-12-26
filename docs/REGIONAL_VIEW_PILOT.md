# Regional View Pilot

This is a default-off headless Rust integration, not an Android feature or an
additional rendering backend. Enable it with `cargo test --workspace --offline
--features regional-pilot`. The option exposes the existing regional registry
to the native host and projects its borrowed tile samples into the same terrain
atlas IDs and shoreline rules as the current one-region game. It does not
expose a menu option, JNI entry point, save format, or Vulkan pass.

The seeded regression deliberately places the donor outside the real
`WorldCamera` window. A loaded neighbouring region supplies 32 units to the
receiving tile; its display progresses from Sand, to a wet edge, to Shallows,
and an
inland control remains Sand. Freezing the donor instead leaves the receiving
tile dry. Reopening the typed regional checkpoint produces the same results.
This is evidence of off-camera simulation for **resident regions only** and
CPU-side viewport projection. It is not evidence of device presentation,
simulation of unloaded worlds, or Android storage compatibility.

Legacy mode still owns its single surface, save buffers, JNI interface and
camera state. The next bridge step is an explicit checkpoint format with tested
limits and rollback, a real DMR submission and a verified device render.
