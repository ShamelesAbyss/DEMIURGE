# Surface Lab wet glints (local preflight)

1. Select **Step** and tap the world once to activate the real Surface Lab.
2. Select **Rain**, then tap dry terrain inside the active Lab.
3. The renderer packet can now carry up to six cyan untextured glint quads, anchored to visible cells with at least twelve more water units than their activation baseline. They are static wetness markers, not a rain emitter or weather simulation. Tiny/distant cells and full foreground/HUD budgets suppress the optional markers.
4. The new Rust and native packet tests prove the actual toolbar/tap action emits valid quads, with no persisted change caused by rendering. They do not prove GPU output or how the effect reads on a phone.

Only untextured particle flag `0x1000` is newly allowed in DMR1. Invalid selectors, textured particles, other effects, raw critical flags and corrupted packets are rejected, as before. Engine-internal CPU critical priority is still counted and removed before shader dispatch. Detached provenance carries the exact downstream patch and its before/after digests; the engine pin and embedded vertex/fragment shader payload remain the original v0.4.0 bytes. The build stages a clean engine and never patches the upstream checkout. No Rust simulation or save schema changes.

Local checks:

```sh
cargo test --locked --offline
bash verification/m1-renderer-packet/run.sh
# After running android/tools/stage-lumen-particle.py against the pinned upstream:
c++ -std=c++17 -Wall -Wextra -Werror -fsanitize=address,undefined \
  -I android/native -I "$STAGED_EIDOLITH/native/lumen" \
  verification/m1-renderer-packet/foreground_fx_test.cpp -o /tmp/dm-fx-test
/tmp/dm-fx-test
```

For Android visual validation, compare a known dry control tile and a visibly changed wet tile at a fixed zoom. Capture both through SurfaceView PixelCopy in the same surface generation. Confirm glints appear only for the wetter cells and show rounded alpha falloff instead of square quads. A queued Vulkan present or host packet alone is not visual evidence.
