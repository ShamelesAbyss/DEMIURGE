# Wildlife Trails · internal Android candidate

Android `0.1.32-wildlife-trails` (code 34) packages
[Wildlife Trails](https://github.com/ShamelesAbyss/DEMIURGE/pull/51)
without adding runtime changes:

- Prowlers sense reachable prey and can take a short detour around lava.
- A ground ring follows the animal selected in the inspector.
- Resize and surface recovery cancel stale touches before input resumes.

The source checkpoint passed 177 Rust tests and two First Life native save
probes: the reopened paused save and the next simulated step matched exactly.
The launcher remains non-debug Android ARM64 with EIDOLITH v0.4.0 LEVIATHAN
Direct Vulkan. This unsigned candidate is not a release or device validation.
The signed First Life release remains unchanged.
