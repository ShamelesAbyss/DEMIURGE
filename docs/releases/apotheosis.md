## DEMIURGE | APOTHEOSIS
*The Ascension of Worlds*

A seed becomes a coastline. A brush stroke cuts a lake into the earth. Call rain, bring wildlife to the valley, or start a wildfire and watch the land respond. Apotheosis is a separate playable realm alongside Pantheon, with a new painterly look and more ways to shape a living world.

### Build your realm

- **Choose the world.** Select a seed, geographic archetype, and map size. Shape it from above, then zoom in to see the terrain and wildlife.
- **Wield 29 playable powers.** Sculpt rivers and lakes, paint biomes, place wildlife, freeze or quench parts of the map, and trigger larger events such as meteor showers and volcanic eruptions. Pick from five brush sizes.
- **Set the pace.** Play, pause, or advance the simulation one step at a time. Drag to pan and pinch to zoom.
- **Keep your changes.** Save the Apotheosis realm and return to it through a separate DME5 checkpoint. Entering Apotheosis does not import, replace, or convert Pantheon worlds.

### A new look, in the real renderer

Both painterly atlases are packaged and used by the new realm. Scenery follows seeded geography and live terrain instead of a fixed gallery composition. Authored stag, prowler, and drake sprites appear in the world alongside native fallback art. Live Rust scene data reaches EIDOLITH AION through the DMR3 Android Vulkan path.

The [AESTHERA III gallery](https://github.com/ShamelesAbyss/DEMIURGE/tree/main/docs/media/apotheosis) is a studio showcase, not a phone capture. The animated README banner uses existing DEMIURGE key art.

### Android upgrade

**Version:** `0.2.0-apotheosis` · **Android code:** `48` · **ABI:** ARM64 · **Android:** 8.0+ on a compatible Vulkan device.

Back up your existing world, then install the production-signed APK over the prior official build. Do not uninstall or clear app data to update. Open **Apotheosis** from the main screen or **World Files**. Return to Pantheon to continue your existing world.

### Verification and limits

- 277 locked Rust tests passed.
- The Android packet decoder accepted real Rust DMR3 packets at three viewport shapes. A screen-position cast changed live terrain; a DME5 cold reopen preserved it. Malformed DMR3 was rejected.
- Legacy AION save migration and replay were tested separately on the Pantheon path.
- Non-debug ARM64 package passed 16 KiB ZIP/ELF and pinned Vulkan shader checks. Packaged painterly assets matched their SHA-256 ledger.
- Physical Fold launch, rotation, fold transitions, sustained FPS, and thermals are unverified. There is no 120 Hz performance claim.
- The full civilization progression, adaptive audio, and complete Sovereign UI are not exposed in this Android realm. The source contains a wider powers catalog; only the 29 shown in the realm picker are enabled there.

**Build source:** [`93eec59`](https://github.com/ShamelesAbyss/DEMIURGE/commit/93eec5952c1da91b6ceca8178e27e714e712c7be)  
**Engine:** [EIDOLITH v0.6.0 AION](https://github.com/ShamelesAbyss/EIDOLITH/tree/2fd856309ec4ab59da8cbd4d62896404790d1c62)  
**Integration:** [Apotheosis #144](https://github.com/ShamelesAbyss/DEMIURGE/pull/144), [Android realm #145](https://github.com/ShamelesAbyss/DEMIURGE/pull/145)
