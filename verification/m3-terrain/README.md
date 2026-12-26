# Android terrain sandbox smoke result

Tested 2026-12-25 Pacific on one standard cloud Android 15 device (588×1278,
SwiftShader Vulkan). Stopped the device approximately 82 seconds after starting
the run. No further device was opened. This is not Pixel Fold qualification.

- Candidate: 0.1.2-tools, code 3, ARM64, test-only signer.
- Source: `32246a27c39f4e2e7b91cb66106f7318d708362b`.
- Installed SHA-256: `dc5d7686b9634d55939aa8cfd0ab5709386646027e70bcaf606a243ebff34877`.
- Native EIDOLITH Vulkan drew the seeded map. Selecting Lava at (496,1201)
  and tapping the sand landmark at (296,641) painted the expected five-tile
  cross. The fixed board crop (0,30)-(588,1175) had exactly 1,185 changed RGB
  pixels, all inside the brush crop. The neighboring control had none.
- Home then reopening without force-stop left the board black through the
  fresh-present deadline. The renderer reported `SURFACE_UNAVAILABLE`,
  `retirement_uncertain_fail_closed`, one quarantined generation, no present
  fence extension, and zero presents in the new generation.
- Force-stop and cold launch without clearing data reported
  `Terrain edits restored` and a fresh Vulkan present (epoch 2, generation 2).
  The board crop matched the painted frame pixel-for-pixel. The toolbar had
  reset to Pan; the world data itself was preserved.

| Before | Lava painted | Home return | Cold restart |
|---|---|---|---|
| ![Original sand](evidence/before.png) | ![Painted lava cross](evidence/painted.png) | ![Black viewport](evidence/home_return.png) | ![Restored lava cross](evidence/cold_reopen.png) |

Images are identical crops of actual device screenshots, with Android chrome
omitted. These are verification artifacts only, not game assets.

**Release blocked:** Home/return fails on the tested driver. Do not bypass
swapchain retirement or treat a queue-accepted present as new-generation pixel
proof. No claim about pinch, rotation, physical Fold, or newer binaries.
