# Hearth Routes · internal Android candidate

Android `0.1.33-hearth-routes` (code 35) packages the
[Hearth Routes source checkpoint](https://github.com/ShamelesAbyss/DEMIURGE/pull/55)
with direct access to the previous world on both Android layouts:

- Choose **Recovery…** in **World copies**, or **Previous world (recovery)**
  in the compact **Backup** menu.
- The automatic copy is separate from the copies you name. Opening it only
  inspects it. Restoring still requires confirmation.
- Camps feed residents before gathering construction timber or building.
  Grazers lower their heads during a real forage tick when standing still.

First Life remains the signed release. This internal ARM64 candidate is
unsigned. Host tests and package verification do not qualify device rendering,
an in-place Android upgrade, or physical Fold behavior.
