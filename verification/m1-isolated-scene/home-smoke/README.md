# Isolated Vulkan Home-return smoke test

**Result: PASS for one Home cycle**, Dec. 25 Pacific, cloud Android 15,
588×1278; not a physical Fold, sustained test, or release qualification.
The signed test candidate was Android code 13, version 0.1.12-isolated-trial,
built from [7b8804a](https://github.com/ShamelesAbyss/DEMIURGE/commit/7b8804acf6199691d8a8778b6f884cb66f402dfd).
APK SHA-256: `0b826da2339d9cb3c942ffd9556ad0164695da5b06cafdb788e8e8cb24150130`.
The temporary test signing identity is not the release identity.

1. Cold launch rendered the playable world. A normal LAVA tool tap followed
   by a world tap changed 1,217 pixels in the cropped terrain region.
2. Pressed Home and observed Android Launcher in focus. Reopened DEMIURGE
   using its installed launcher activity without a force-stop or data clear.
3. The current surface description reported “Isolated EIDOLITH Vulkan
   present accepted.” The exact same 192×146 terrain area matched the
   pre-Home edited image with **zero differing RGB pixels**.
4. Selecting WATER and touching a different world tile changed 1,280
   pixels in a disjoint area; the original lava remained unchanged.

Crops omit Android status, navigation and the launcher. These are actual
captured pixels, not a render or mockup.

| Baseline | Lava before Home | After Home | Water after Home |
| --- | --- | --- | --- |
| ![Before](terrain-before.png) | ![Edited](terrain-edited.png) | ![Returned](terrain-return.png) | ![Water](terrain-post.png) |

The session was stopped and termination confirmed about 93 seconds after
the start request. No force-stop/reboot, service-death injection, fold/rotation,
hardware performance, or camp build verification was attempted. Surface
proof is a presentation acceptance signal, not panel scanout timing.

**Separate issue:** on this device configuration, the system navigation bar
overlapped the second tool row. LAVA and WATER on the top row were accessible.
Safe-area placement needs fixing before the owner handoff.
