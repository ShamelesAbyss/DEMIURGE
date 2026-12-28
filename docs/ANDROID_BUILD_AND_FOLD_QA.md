# Android ARM64 Build & Physical Pixel 10 Pro Fold QA Guide (For Ash)

> **Security & Release Policy:** Antigravity did **not** create signing keys, sign an APK, or publish a GitHub release. Ash owns final Android compilation, signing, and release packaging.

## Build Requirements (Pinned)
- **Rust**: `1.100.1` with target `aarch64-linux-android`
- **JDK**: Java 21 (`JAVA_HOME`)
- **Android SDK**: `platforms/android-35`, `build-tools/35.0.0`, `ndk/27.2.12479018`
- **EIDOLITH Checkout**: clean exact commit `2fd856309ec4ab59da8cbd4d62896404790d1c62` (`v0.6.0 AION`)
- **Package Identity**: `com.shamelessabyss.demiurge` · `versionCode 48` · `versionName 0.2.0-apotheosis`

## Build Command (Unsigned ARM64 Candidate)
```bash
git checkout ag/operation-apotheosis
cargo +1.100.1 fetch --locked --manifest-path Cargo.toml
bash android/tools/build-arm64.sh /path/to/EIDOLITH /tmp/demiurge-out
```
Note: `build-arm64.sh` automatically enforces:
- Java 8 bytecode + D8 dexing against `android-35`
- Exact pinned LUMEN II staging & SPIR-V verification (`verify-engine-apk.py`)
- ARM64 NDK C++17 link with `-Wl,-z,max-page-size=16384,-z,common-page-size=16384`
- 16 KiB ZIP alignment (`zipalign -c -P 16 4`)

## Physical Pixel 10 Pro Fold Qualification Checklist (Currently `UNMEASURED`)
1. **In-Place Upgrade**: Install over signed Pantheon `v0.0.3` (`code 46`) and confirm existing worlds reopen intact.
2. **Display Transitions**: Fold closed (cover display) ↔ unfolded inner display ↔ split screen ↔ rotation; confirm Vulkan swapchain recreation with zero UI-thread stalls.
3. **4-Atlas Vulkan Residency**: Verify `u_terrain_atlas`, `u_surveyor_atlas` (`2048×2048`), `u_ui_atlas` (`1024×1024`), and `u_scene_atlas` (`512×512`) upload cleanly with zero OOM or black sprites.
4. **Refresh Rate & Thermals**: Record real `ORACLE` `present_fps` & `gpu_timestamp_us` across 60 Hz / 120 Hz and all 5 `AEGIS` modes (`Efficiency`..`AutoAdaptive`) during 10-minute sustained play.
5. **Euphonia Audio**: Verify background `AudioTrack` playback, smooth pause/resume on backgrounding, and mute/volume controls.
6. **Sovereign UI**: Open Cosmogenesis Creator (verify live preview bitmap), Searchable Power Library, Neural Observatory, and `DME5` backup/restore.
