# Engine provenance

[ShamelesAbyss/EIDOLITH](https://github.com/ShamelesAbyss/EIDOLITH) is
used at revision `1d0e71641841c39c2efc0eaaed67ca17fe3d1433` under
[Apache License 2.0](licenses/EIDOLITH-APACHE-2.0.txt).
The Android build compiles its unmodified LUMEN renderer and uses the
checked-in SPIR-V headers produced from its GLSL vertex and fragment sources.
DEMIURGE generates its own visual data. Android and Rust build tools are not
distributed as game assets. Do not imply the original shader compiler build
is reproducible from version-agnostic source alone.
