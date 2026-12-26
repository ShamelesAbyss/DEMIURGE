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

**Not wired into Android autosave yet.** The app still uses the original
DME1 terrain-only path. A follow-up must connect the host and platform save
bounds, schedule writes without one disk operation per tick, and verify actual
cold reopen with the same experiment before claiming in-game lab persistence.
