# Living Observatory · internal build 29

`0.1.27-living-observatory` builds on [World Waypoints](https://github.com/ShamelesAbyss/DEMIURGE/pull/27).

- Use **Pan** and tap an occupied tile to inspect a live animal's species, ID, energy and coordinates. Selection follows its stable ID as it moves. The read-only panel does not change the save, and a successful restore clears its selection. Camp selection keeps priority where applicable. No neural scores, AI training or new simulation are included.
- A named-copy replacement now previews summaries for both the current world and the copy. Identical bytes are not offered for replacement. Comparison itself never saves or changes a world; confirmed activation still uses the recovery-first transaction.
- Seeded forest saplings are art on some surviving forest tiles, not units or growth. Older atlas pixels are unchanged, and flood, fire, ash and lava still override the art.

Host tests exercise native taps and packets, deterministic world and restore behavior, atlas bytes, and JVM dialogs' input rules and storage fault handling. A static ARM64 package, if produced, is not proof of Android dialogs, device rendering or Fold performance.
