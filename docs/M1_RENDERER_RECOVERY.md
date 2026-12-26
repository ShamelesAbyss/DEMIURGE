# Restartable renderer after terminal surface retirement

Status: isolated JNI world and renderer endpoints and the API 30+ private
child service compile. The Activity still runs the old combined path and
does not bind the service. No new Android recovery or performance claim.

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
clock. The JNI bridge now separates
`WorldHost` and `RendererHost` at the `dm_world_frame` and `dm_world_toolbar`
boundary. The existing app path remains same-process and directly lends arrays
without serializing each frame. Generate the procedural atlas independently in the
renderer process once; do not send atlas pixels over Binder. Control-thread
commands marshal render snapshots, never Rust pointers; retain the existing
renderer mailbox semantics. Current maximum full frame arrays are about 116
KiB: 128² × 3 bytes for terrain plus light, 1024 × 68 bytes for foreground
records. Validate counts, dimensions, byte lengths and finite dimensions in
the receiver before native copies. Use one in-flight frame with newest-pending
coalescing and a finite byte limit; don't enqueue each Choreographer callback.
No simulation work in the service.

The local `DMR1` packet encodes dimensions, signed projection, revision,
terrain/light cells and foreground quads explicitly in little endian. Its
largest valid payload is 118,832 bytes. Decoder scratch is typed and aligned;
malformed lengths, non-finite geometry, unsupported atlas indices and invalid
color/texture selectors cannot publish a usable frame. Session and surface
tokens are transport metadata, not contents of the packet. A future service
must match the packet dimensions to its active validated attachment and reject
old or duplicate frame sequences. Packet revision controls terrain caching,
never proof of display. `RendererFrameMailbox` retains one pending frame and
one outstanding dispatch **across** ticket changes. Changing the ticket drops
pending work, not unresolved dispatched occupancy; exact completion or exact
old Binder death releases capacity. Saturating counters distinguish dispatch
attempts, attempt bytes, coalesced frames, stale completions, and peak bytes.
The Activity must connect these to the real send boundary and record actual
successful sends separately. A transport reply does not prove presentation. No transport copy or benchmark is claimed for the current app.

Surface delivery needs an explicit stop-use contract. Android expects no
rendering use after `surfaceDestroyed` returns. A fire-and-forget remote detach
is not sufficient. Close intake immediately; make the renderer control path
acknowledge stopping use on the outgoing holder within a bounded deadline and
retire the child on failure. If a reliable callback contract cannot be met
with a Surface transferred from main, evaluate a service-owned SurfaceView
hosted using SurfaceControlViewHost on supported Android APIs. Neither Binder
ordering nor a detached window reference proves presentation retirement.
In the pinned engine, even the return from the native void detach call is not
a reliable acknowledgement: the bounded wait's result is discarded. Do not
treat a Binder wrapper returning OK as a strengthened surface-use guarantee.

## Compiled child endpoint

The manifest declares `LumenService` only in the non-exported `:lumen`
process. It refuses binding if not running there or below API 30, and the
worker self-exit is guarded by that same process check. The service only uses
the renderer JNI endpoint, and owns the child `SurfaceView` in a
`SurfaceControlViewHost`; the world endpoint stays in the main process.
Binder messages are same-UID and exact client/session/ticket only, with a
single holder and size for each service instance. A client must attach the
returned SurfacePackage and handle window changes by retiring the child,
not treat a package receipt as current Vulkan pixels. A validated frame feeds
the worker; consumption, backend failure and advanced current-epoch Vulkan
proof are distinct replies. Failure, surface destruction, or confirmed client
death ends the child; only the main process's exact old Binder death can
release it for replacement. Host/camera code is real; the Activity-side
controller, timing and integrated device run are still outstanding.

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

- `verification/m1-renderer-recovery/run.sh`: stale and duplicate callbacks,
  retained-surface proof arming, exact death before reconnect, and timeout.
- `verification/m1-renderer-mailbox/run.sh`: coalescing, byte cap, ticket and
  sequence invalidation, strict owner thread, and no proof on transport ack.
- `verification/m1-renderer-packet/run.sh`: encodes actual Rust terrain,
  wildlife and HUD data, round-trips four compact/large viewports through unaligned storage,
  and rejects malformed input without publishing a frame.

When integrated, verify a retained holder does **not** restart, then force a
real holder replacement after an accepted present and verify new Vulkan
pixels without force-stopping the app. Verify timeout and a second failure are
bounded, no interaction is admitted before the new proof, and a recognizable
live lab and camera (plus unchanged terrain control) survive renderer process
death. On-device evidence must identify the driver and the active fence path.
Check physical Fold transitions separately; no metered run without approval.
