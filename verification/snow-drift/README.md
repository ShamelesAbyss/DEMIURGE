# Snow drift native terrain proof

DEMIURGE mixes its original snow surface with three procedurally painted winter
details: icy wind lips, sheltered blue bowls, and intermittent slate shoulders.
The choices use the world seed and tile coordinates. Panning leaves the pattern
anchored to the map; no extra quads or texture resources are requested. All
variants preserve the base's two edge rings and the two-pixel atlas extrusion.
IDs 107–109 are presentation-only, outside AION's full-bright interval.
No physical terrain, time, lighting, or save format changes.

Run at repository root (use Rust from the build instructions and Pillow):

```sh
cargo test --release --locked --offline -p demiurge-lumen-host
cargo run --release --locked --offline -p demiurge-lumen-host \
  --example verify_snow_drift -- /tmp/new-snow-view
python3 verification/snow-drift/compare.py /tmp/new-snow-view /tmp/snow-drift-proof.png
```

The probe uses the Android host's actual Rust atlas export and a naturally
snowy region from its camera/viewport path. The before panel maps just the new
snow IDs back to the unchanged base atlas cell. This is an offline comparison
of native payloads, not a Vulkan capture, APK test, or performance measurement.

![Before and after from the native terrain payload](native-snow-comparison.png)
