# Watershed · internal Android development checkpoint

This combines [Surface Lab Drain · PR #10](https://github.com/ShamelesAbyss/DEMIURGE/pull/10)
at `840436306f476630d98f5330819b2430ba9097c4` and the
[forest and cooled crust atlas · PR #11](https://github.com/ShamelesAbyss/DEMIURGE/pull/11)
at `fb8c65a972eacc0c4793eae6535ab9842da520c0`. It is built on published
First Life main `ed4c1e13a379bcd714fef90ff076f8314fdf65a2`.
The released tag and its signed APK do not change.

- In the active Surface Lab, **Drain** removes bounded water from the tapped
  tile and its four neighbors without stepping time. Water added by Rain can
  be drained immediately; step once before draining original pools. A live
  flooded camp can become safe again. See [the Drain behavior](M9_SURFACE_DRAIN.md).
- The game startup atlas paints softer forest foliage, warmer ash, and slate
  cooled lava crust. These are the existing IDs 36, 42 and 43 and retain their
  alpha, borders and atlas ABI. See [the actual decoded atlas evidence](../verification/biome-atlas/README.md).

No backup format or save codec is changed. The existing EIDOLITH v0.4.0 pin,
exact compiled shader requirement, and validated downstream foreground
provenance are unchanged. Android code **24**, version **0.1.22-watershed**, is
an internal development build, not a signed update or an installable release.

Host qualification uses actual Rain/Drain toolbar taps and checks a changed
wet-to-dry terrain packet, the neighboring control, paused camp recovery,
restored checkpoint state, and subsequent work. It also compares the actual
native startup atlas byte-for-byte to an independently reviewed atlas and
runs the existing backup safety tests. Android rendering, touch, rotation,
Home return and physical Fold performance remain to be tested on these exact
candidate bytes. A host render-packet change is not proof of phone pixels.
