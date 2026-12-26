# Waterlines · internal build 26

`0.1.24-waterlines` is a development candidate over [Genesis Worlds code 25](https://github.com/ShamelesAbyss/DEMIURGE/pull/19). It does not replace the published First Life release.

- **Read the shoreline.** Sand beside actual shallow water uses deterministic, seed-and-coordinate-selected bank variants. The bank color is a presentation layer, not a hydraulic material or water animation. Deep-water tiles, lava and physical water depths are unchanged.
- **Know when to Drain.** A flooded camp can show **USE DRAIN**. A safe camp with a flooded food or wood route can show **DRAIN PATH**. These hints refer to the existing tool and reflect simulation status, not art; neither is an extra button or promises to fix another supply failure.
- World and backup formats, the EIDOLITH v0.4.0 pin and shader provenance are unchanged. No engine or experimental AI integration is included.

Review gates are host runtime tests, Vulkan packet round-trips/malformed packet rejection, shader/engine packaging validation and (if built) static Android ARM64 inspection. These do not prove Android shoreline pixels, fold transitions or device frame rate. There is no signed release or physical Fold qualification in this checkpoint.
