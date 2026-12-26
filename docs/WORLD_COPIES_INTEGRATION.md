# World Copies · internal build 27

`0.1.25-world-copies` combines [Waterlines](https://github.com/ShamelesAbyss/DEMIURGE/pull/23), [named-copy storage](https://github.com/ShamelesAbyss/DEMIURGE/pull/22), its [Android file controls](https://github.com/ShamelesAbyss/DEMIURGE/pull/25), and a new meadow and hills atlas.

- **World copies** lets you explicitly save up to eight named private copies, then list and inspect them. The inspector reads detached save bytes with the native DME decoder. Copies cannot be loaded, switched to, renamed, replaced, or deleted in this build. Duplicate names are refused without overwriting. The primary save, recovery save, Android document picker and confirmed backup restore are separate and unchanged.
- **Meadow and hills** have distinct texture and relief on the existing terrain IDs. The update changes art, not movement or elevation. The new world copy workflow does not affect simulation.
- **Qualification scope:** JVM storage, picker guards and layout boundaries; Rust and native packet checks; CPU atlas comparison; and static Android ARM64 packaging if produced. Dialog usability, Android disk behavior, visible Android pixels and Fold performance are not implied by these tests.
