# M8: Read-only backup inspection

Tap **Inspect backup** above the world, then choose a previously exported DME file
in Android's picker. The inspection reports the format, seed, world size, saved
lab tick, and camp state when present. It never loads or replaces the current
world. **BACKUP** still exports exactly as before.

Cancel or go back from the picker without opening a provider stream. Inspection
reads only the selected document and at most 98,117 bytes, one beyond the allowed
size to detect oversize. It requests no persistent grant. The regular Rust
DME1/DME2/DME3 decoder validates the full document before any facts are shown.
The inspector has no reference to the running world, save writer, or renderer.

The file button occupies its own safe-area row, separate from the Vulkan surface
and its touch coordinates. If a very short or narrow window cannot fit both the
row and a usable world, the row disappears rather than covering the game.

Host tests cover read failures, cancellation before reading, oversized inputs,
strict native save validation, and preserving the file and live world bytes.
The Android picker and fold/unfold interaction still need a device check.

See [Restore a portable world backup](GENESIS_WORLD_RESTORE.md) for the optional confirmed restore flow.
