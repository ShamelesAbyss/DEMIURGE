# Terrain Tools · first editable Android sandbox candidate

The four-button Vulkan toolbar is generated in Rust and rendered as EIDOLITH
foreground quads. Choose **Pan**, **Water**, **Forest**, or **Lava**. Pan
is the default; drag and pinch move the camera. A one-finger map tap with
a paint tool applies a radius-one stroke (up to five tiles). The tool
changes biome data, not a screen overlay; heat, fluid and fire simulation
are not implemented by these brushes.

Rendering and toolbar/picker geometry share physical-pixel coordinates.
Android suppresses painting during a drag, pinch, canceled gesture, stale
surface, or pending frame. The Rust edit increments a revision and the same
viewport sends the changed atlas IDs back to EIDOLITH. Duplicate/no-op
strokes do not advance the revision.

The DME1 save contains world seed, generator version, terrain overrides and
revision. Rust validates bounds, exact lengths, checksum and canonical order
before replacing state. Android uses app-private atomic writes; invalid saves
are not silently overwritten. The edition does not currently store camera
position or simulate resource growth. App-private data is not a substitute
for a portable export or long-term backup.

## Device gate

Install only a separately authorized exact signed test candidate. Verify
visible terrain and toolbar, pan/pinch where available, select a brush, and
compare the actual target/neighbor crop before and after. Confirm a drag or
pinch did not paint. Press Home and return, observe fresh native proof and
new pixels, then reopen the game cold and check that the edit survived.
A build with these paths compiled but not device-tested is a candidate,
not a playable release or a successful restoration claim.

## Build evidence

Android ARM64 `0.1.2-tools` (code 3) built with the pinned SDK/NDK, Rust 1.100.1
and actual LUMEN. Unsigned APK: 2,384,380 bytes, SHA-256
`03d4c425192e6fbb9cd9aa0d9dea0994eef869b1828585b7f89bcb920f7dc74e`.
Input file hashes matched before and after the build. Static gate verified
the Vulkan symbols, 16 KiB native alignment and absence of external visual
assets. 58 Rust tests and 12 packaging-verifier fixture tests passed.
Java host compiled against API 35. These checks do not prove device
presentation, a successful resume or Android save/reopen.
