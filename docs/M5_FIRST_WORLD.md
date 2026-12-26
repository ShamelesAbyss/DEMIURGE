# First World: combined Android development candidate

Code 16 (0.1.15-first-world) combines the Home-return work with the
camp economy, inspector, and DME3 save. Android 30 and newer uses the
separate Vulkan rendering process by default, with the Rust game and save
state remaining in the Activity process. API 26–29 keeps its existing
in-process Vulkan path. This is not a graphics fallback or a new renderer.

- The world surface is constrained by navigation, status and cutout safe
  areas; native rendering and touch use the same view-local coordinates.
- Ordinary size changes have their own renderer retirement path. An
  unexpected renderer failure can still consume only one recovery per
  foreground session. Exact Binder death is required before replacement.
- Camp and wildlife features use the same Rust simulation in either mode.
  Persisted DME1 and DME2 remain readable; camps use DME3.

## Release gates

The Home test for code 13 proves behavior for that earlier executable
only. For this executable, verify cold launch, Home/return, new touches
after return, lower-toolbar access, repeated size changes without a
recovery lockout, and a cold save reopen. Do not claim Fold performance
without measuring that phone. A durable owner-controlled signing identity
and exact-signed-APK validation are required before private delivery.
