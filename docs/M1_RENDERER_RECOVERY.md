# Restartable renderer after terminal surface retirement

Status: design and an isolated JVM policy test only. The Activity and JNI bridge
do not use this policy yet. No new Android recovery or performance claim.

## What failed

The tested build returned from Home with a black Vulkan surface. Pinned EIDOLITH
reported `retirement_uncertain_fail_closed`, one quarantined generation, and
`present_fence_ext:false` on SwiftShader. Cold launch with the existing app data
did present. See [device evidence](../verification/m3-terrain/README.md) and
[WSI capabilities](M1_WSI_CAPABILITIES.md). In the pin, the detach acknowledgement
only means the worker handled a request. It does not establish that every
presentation is retired. If a present remains pending without an applicable
fence, retirement transfers its objects (including the native window and
surface) into quarantine; subsequent attach refuses to replace that generation.
The app already retains the holder across visibility-only changes where
available and suppresses unnecessary native pause/resume. That does not cover
a destroyed or replaced holder.

Never clear the latch, manually destroy the quarantined objects, replace an
unretired renderer in the same process, or use a submit fence or device idle as
presentation-retirement evidence. An acquire-fence chain for a maintained
swapchain on the same live surface isn't a proof for a destroyed Android
producer. A device-advertised, enabled present-fence path may avoid the
uncertainty; measure that path on the actual device before relying on it.

## Integration boundary

Use one app-private bound Android service from the **first** renderer creation,
with `android:process=":lumen"` and `android:exported="false"`. The service alone
owns DirectVulkanRenderer, its worker, atlas upload and Vulkan resources. Main
process owns the existing Rust world, camera, projection, input, checkpoint and
clock. Split the JNI bridge's current Host at the `dm_world_frame` and
`dm_world_toolbar` boundary. Generate the procedural atlas independently in the
renderer process once; do not send atlas pixels over Binder. Control-thread
commands marshal render snapshots, never Rust pointers; retain the existing
renderer mailbox semantics. Current maximum full frame arrays are about 116
KiB: 128² × 3 bytes for terrain plus light, 1024 × 68 bytes for foreground
records. Validate counts, dimensions, byte lengths and finite dimensions in
the receiver before native copies. Use one in-flight frame with newest-pending
coalescing and a finite byte limit; don't enqueue each Choreographer callback.
No simulation work in the service.

Surface delivery needs an explicit stop-use contract. Android expects no
rendering use after `surfaceDestroyed` returns. A fire-and-forget remote detach
is not sufficient. Close intake immediately; make the renderer control path
acknowledge stopping use on the outgoing holder within a bounded deadline and
retire the child on failure. If a reliable callback contract cannot be met
with a Surface transferred from main, evaluate a service-owned SurfaceView
hosted using SurfaceControlViewHost on supported Android APIs. Neither Binder
ordering nor a detached window reference proves presentation retirement.

## Recovery behavior

1. Gate input and simulation on foreground, live holder, and current
   presentation proof. Attach/resize commands capture a service-session nonce
   and a surface ticket; all replies and timeouts carry these same tokens.
   Increment the ticket on holder replacement, invalidation, or size changes.
2. On a recognized, current terminal retirement diagnostic, stop accepting
   frame and touch requests and request one child self-exit. Keep the Rust
   world, camera and app-private checkpoint in main; do not load a possibly
   older asynchronous checkpoint to recover graphics. An exit request or a
   service disconnect is not an exact Binder death check.
3. Await the old Binder's DeathRecipient before rebinding. Rotate the
   service-session token and use the current valid holder, or recreate the
   SurfaceView if its prior producer remains unusable. Never schedule a
   replacement bind while backgrounded. Permit at most one automatic replacement
   per foreground transition. Failure after a replacement or timeout stops
   automatic recovery and shows a clear status, not a restart loop.
4. Capture the worker's frame count baseline before submitting the first
   frame for the new current attachment. Arm again on a retained-surface
   foreground return using a fresh count baseline. Require proven current
   epoch/generation and a strictly advanced count; never count a callback from
   a previous session or attachment. Do not replay stale user input. An
   accepted present is not a pixel or panel timing proof.

`RendererRecoveryGate` provides the local token and proof transitions only.
The transport must tag callbacks when requests are made, require the matching
native epoch/generation, supply strictly increasing counters within one
renderer lifetime, and signal verified Binder death through its exact
recipient. The gate does not make IPC, manage Vulkan, or implement the Android
lifecycle.

## Verification

Run `verification/m1-renderer-recovery/run.sh`. It tests stale and duplicate
callbacks, retained-surface proof arming, exact death before connecting a
replacement, counter baseline, one attempt per foreground, and timeout.

When integrated, verify a retained holder does **not** restart, then force a
real holder replacement after an accepted present and verify new Vulkan
pixels without force-stopping the app. Verify timeout and a second failure are
bounded, no interaction is admitted before the new proof, and a recognizable
live lab and camera (plus unchanged terrain control) survive renderer process
death. On-device evidence must identify the driver and the active fence path.
Check physical Fold transitions separately; no metered run without approval.
