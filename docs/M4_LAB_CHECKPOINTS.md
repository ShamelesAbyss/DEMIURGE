# Bounded Surface Lab checkpoint foundation

The core now encodes a complete 32×32 Surface Lab experiment in a versioned
`DME2` checkpoint of at most 97,100 bytes. This contains the original validated
`DME1` terrain paint, the activation biome of every lab cell, physical state,
ordered wildlife IDs, energy and forage. The seed and tick agree between
the surface and its wildlife. Renderer, camera, time-speed selection, and
temporary animation state are not serialized.

The little-endian envelope has a 16-byte header (magic, rules version, flags,
embedded DME1 length and experiment length), complete DME1 bytes, a fixed
10,252-byte surface block, a fixed 12-byte wildlife header, 1,024 forage bytes
and up to 256 fifteen-byte actor records. An outer CRC32 checks accidental
corruption, not authenticity.

Restore rejects corrupt or unsupported data before publishing a new state.
Old `DME1` snapshots decode with no lab; no existing save is rewritten just
by loading it. Scratch occupancy is derived from saved actor positions, and
climate elevation is derived from the saved world seed and origin. A post-
activation biome edit must not redefine an already active lab's baseline.
A creature on a newly flooded or burning tile is legitimate until its next
turn and is not rejected just for that reason.

## Android save path

The host now saves the active lab and terrain together. Manual edits checkpoint
immediately; automatic running can queue at most one periodic checkpoint every
two seconds. Pausing time, leaving the Activity, or hitting a terminal render
failure queues any remaining dirty state. Android writes app-private bytes
in order with AtomicFile and reads them back after writing. If a write fails,
a new Activity in the same process is warned and autosave stays off. A queued
save is not yet durable, especially if the process is force-stopped right away.

There is one existing app-private filename. A terrain-only DME1 still loads
exactly as before; starting an experiment permits the next successful save to
write DME2. A DME2 restores the actual experiment paused, with no wall-clock
catch-up, and centers a fresh view on it so a distant lab can be found. Old builds do not understand the new format; do not downgrade to
read lab saves.

A native ABI test places a grazer, pours lava onto the live lab, restores
the exact checkpoint, and steps both copies eight times to compare canonical
bytes. A desktop [fault test](../verification/m4-save/README.md) runs the real
Android store code against I/O stubs to test write failure across recreation.

This path has been tested locally. A device must still demonstrate a true cold
reopen with the same experiment and unchanged control terrain. It does not
fix the separate Vulkan Home-return failure.

102 Rust tests passed (51 core, 51 host) and the JVM store fault test passed.
Unsigned code 9 `0.1.8-lab-save` passed ARM64 Vulkan and 16 KiB package
inspection. Size: 2,470,612 bytes. SHA-256:
`dd1b592fdb194882bdd6a0c2c0d7ab888054373e55ac4d8275d2b5bb988cda5b`.
