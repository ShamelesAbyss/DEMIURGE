# Engine provenance

[ShamelesAbyss/EIDOLITH](https://github.com/ShamelesAbyss/EIDOLITH) is
used at revision `df648a1e032a4903f7773ceb5f142f5d1baca695` under
[Apache License 2.0](licenses/EIDOLITH-APACHE-2.0.txt).
The Android build compiles its unmodified LUMEN renderer and uses the
checked-in SPIR-V headers produced from its GLSL vertex and fragment sources.
DEMIURGE generates its own visual data. Android and Rust build tools are not
distributed as game assets. Do not imply the original shader compiler build
is reproducible from version-agnostic source alone.
