# Genesis Worlds · internal combination checkpoint

Code 25 (`0.1.23-genesis-worlds`) combines the already built
[Watershed code 24](https://github.com/ShamelesAbyss/DEMIURGE/pull/13)
with [camp supply traces](https://github.com/ShamelesAbyss/DEMIURGE/pull/12),
[seeded canopy](https://github.com/ShamelesAbyss/DEMIURGE/pull/15), and
[confirmed world backup restore](https://github.com/ShamelesAbyss/DEMIURGE/pull/18).
Each reviewed source is kept as an ancestor. The canonical First Life README
and gallery are preserved.

- The camp inspector marks actual accessible food and timber suppliers.
  Flooding the site closes its routes; Drain can restore the original routes
  without advancing time or changing stock.
- Forest display IDs 44–46 vary by world seed and position after physical Lab
  overlays. They are visual only; world tile type, save formats and older atlas
  cells are unchanged.
- Backup inspection is still read-only. Restoring needs separate confirmation
  and a verified previous-world copy; a failed primary write triggers rollback.
  The selected document is never modified. See [the restore contract](GENESIS_WORLD_RESTORE.md).

Qualification covers the real native Rain/Drain toolbar and camp state,
seeded viewport overlap and replay, original backup codec and read-only
inspection, and JVM restore/pre-write/rollback checks. The atlas proof is
decoded CPU output. Vulkan shader and downstream-patch identity stay pinned
to the same verified EIDOLITH LEVIATHAN revision.

This is not a signed Android release. The picker, actual Android filesystem,
fold/rotate lifecycle, GPU pixels and device performance are separate gates.
The signed First Life release is unchanged. Neural decision experiments and
standalone chunk fixtures are not used by this build.
