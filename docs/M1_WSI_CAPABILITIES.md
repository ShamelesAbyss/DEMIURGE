# Vulkan WSI capability diagnostics

DEMIURGE uses the pinned EIDOLITH v0.3.0 Android worker, not an independent
Vulkan device. The worker deliberately gates Vulkan calls away from the
[Activity thread][api] and exposes `backendInfoJson()`, not the instance or
physical device handle. A separate probe could inspect the wrong adapter or
layer stack; it cannot establish what the active renderer enabled.

## What the pin actually reports

- The worker selects `devices[0]` and reads that device's name and API version
  in [device setup][device]. Its [cached status][status] reports that identity,
  request epoch, surface/proven generations, accepted presents, retirement
  uncertainty and `fallback_reason`. A current request can temporarily return
  only `surface_epoch_pending` until the worker [publishes status][epoch].
- `present_fence_ext=true` is the actual enabled EXT path, not a bare
  advertisement: the worker needs surface-capabilities2 and EXT surface
  maintenance on the instance, EXT swapchain maintenance on the selected
  device, a successful feature query with the maintenance bit set, and
  successful logical-device creation ([instance][instance], [feature][feature]).
  False does not say which dependency was missing. The pin does not attempt
  KHR maintenance activation and exposes no EXT or KHR advertisement list.
- The [acquire][acquire] and [present][present] calls branch on `VkResult`, but
  the exact results are local variables and are not serialized. Timing fields
  such as `acquire_us` and `present_us` measure call duration, not return codes.
  Some fallback labels distinguish a source, but can be overwritten by
  retirement handling. Log the Activity's bounded surface/focus event sequence
  with the latest complete backend snapshot to narrow the order, not to claim
  a precise Vulkan call result.

In the [code 3 smoke test](../verification/m3-terrain/README.md), SwiftShader
took the unfenced route and its new generation never presented after Home.
The last result was retirement uncertainty, not proof of which earlier call
triggered it. A separate fenced Fold run from a different app cannot qualify
DEMIURGE on that device or disprove the SwiftShader failure.

## Additive upstream telemetry proposal

In EIDOLITH's worker, capture once per Vulkan device:

1. Instance-level advertised EXT/KHR surface maintenance and surface-capabilities2.
2. Selected-device EXT/KHR swapchain-maintenance advertisements, whether a
   feature query was possible, the queried feature bit (unknown when not
   queried), and the enabled extension/path. Legacy NDKs can compare extension
   name strings; diagnostic reporting need not use new KHR structs or enable
   new functionality.
3. Last acquire/present result (nullable until called), with worker operation,
   request epoch and swapchain generation. Latch the most recent failure
   separately so later calls or a generic retirement label do not erase it.

Append these as bounded fields to the worker's current-epoch status cache.
Disclose unavailable values instead of reporting false. No UI-thread Vulkan
calls, extra device, engine fork, or changes to fence/retirement behavior.
Consume the fields after a tested upstream pin update. Retain fail-closed on
unproven retirement; neither queue acceptance nor a submit fence is proof of
WSI retirement or of displayed pixels.

[api]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.hpp#L5-L15
[status]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.cpp#L374-L426
[instance]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.cpp#L632-L650
[device]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.cpp#L670-L684
[feature]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.cpp#L710-L751
[acquire]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.cpp#L1665-L1696
[present]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.cpp#L1891-L1920
[epoch]: https://github.com/ShamelesAbyss/EIDOLITH/blob/1d0e71641841c39c2efc0eaaed67ca17fe3d1433/native/lumen/eidolith_lumen_vk.cpp#L2474-L2481

The diagnostic Activity retains at most 32 deduplicated lifecycle entries and
dumps them on timeout. A native terminal retirement reason now shows a visible
restart instruction rather than a blank screen. Ordinary timeouts are not
labeled terminal. Neither recovery nor data clearing is automatic; this is a
diagnostic and safe failure state, not a fix for Home return.

Local verification: 101 Rust tests passed (51 core, 50 host). The ARM64
unsigned code 8 `0.1.7-lifecycle-trace` passed static Vulkan and 16 KiB
packaging inspection. Size: 2,468,428 bytes. SHA-256:
`4f331b084948bab6b6ba6698423c4c43dcd85336bf28d0e4bae16e868793e52c`.
No Android runtime test was performed for this candidate.
