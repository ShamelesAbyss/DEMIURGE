# Engine provenance

[ShamelesAbyss/EIDOLITH](https://github.com/ShamelesAbyss/EIDOLITH) is used under the
[Apache License 2.0](licenses/EIDOLITH-APACHE-2.0.txt).

| DEMIURGE build | EIDOLITH source |
| :--- | :--- |
| First Life v0.0.1, signed archive | [v0.4.0 LEVIATHAN](https://github.com/ShamelesAbyss/EIDOLITH/tree/df648a1e032a4903f7773ceb5f142f5d1baca695) |
| Clockwork 41 and later pre-AION checkpoints | [v0.5.0 NOOSPHERE](https://github.com/ShamelesAbyss/EIDOLITH/tree/8be5e885e94770352b965be508c9e097e6425de0) |
| Main, starting at Android build 44 | [v0.6.0 AION](https://github.com/ShamelesAbyss/EIDOLITH/tree/2fd856309ec4ab59da8cbd4d62896404790d1c62) |

Current Android builds compile the tagged native LUMEN renderer with the
[documented foreground-particle flag patch](../android/native/patches/eidolith-foreground-particle.patch).
The build verifies the exact pre- and post-patch C++ bytes and embeds the
released vertex and fragment SPIR-V without editing them. It records the
engine release, exact commit, license, and patch in the APK. It does not link
AION’s Rust simulation modules or opt into its new shader effects.

DEMIURGE generates its own visual data. Android and Rust build tools are not
distributed as game assets. The original shader compiler build is not claimed
reproducible from version-agnostic source alone.
