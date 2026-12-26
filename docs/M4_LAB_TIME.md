# Surface Lab time controls

A lab still starts paused. Tap **Step** and the board to create a seeded lab,
or place a **Grazer** or **Prowler** to start one yourself. Once the amber
boundary exists, use the time button to cycle **Pause → 1× → 2× → 5× → Fast**.
Fast is 10×. The time button is separate from the selected brush. Step can
advance the simulation one tick at a time when paused.

At 1×, Rust schedules five fixed ticks per second. Its monotonic clock caps
catch-up at eight steps and drops excess elapsed time rather than blocking
input to catch up. The Android host polls without tying the simulation rate
to screen refresh. It discards elapsed time on background or touch and does
not resubmit a full frame on every clock poll. Automatic rendering stops on
a presentation timeout rather than retrying indefinitely. No automatic
simulation runs before a lab exists.

Lab animals and physical changes still live only for the current session.
DME1 terrain paint persistence is unchanged. This is not a fix for the
[separately reproduced Home-return blocker](../verification/m3-terrain/README.md).

## Local verification

95 Rust tests passed (45 core, 50 host), including the native ABI for cycling
time, actual lab ticks and frame revision, suspend reset and unchanged terrain
save. ARM64 unsigned code 7 `0.1.6-lab-time` compiled; Vulkan linkage, clock JNI
exports and 16 KiB packaging passed static inspection. Size: 2,451,708 bytes.
SHA-256: `9fd5d0c62b15d972d8965e37ff60e9e09640493b30087a00ce0ed80bee8973f2`.
Android runtime timing and controls have not been device-tested.
