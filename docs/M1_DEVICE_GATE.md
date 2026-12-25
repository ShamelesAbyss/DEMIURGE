# Milestone 1 · Android device gate

Do not distribute the unsigned integration APK. The first paid run of this
new game needs approval tied to the exact signed candidate. No approval or
artifact from the retired game applies.

1. Record candidate SHA-256, package/version, ARM64, public signing-certificate
   fingerprint and pinned engine revision; lease only the approved device time.
2. Launch the actual app. Capture the rendered EIDOLITH test marker and a
   current-generation native proof record. A successful queue present is not
   sufficient if the marker is missing or replaced with a fallback.
3. Drag the marker and inspect a second capture. Pinch about an off-center
   point and inspect changed size/placement. Keep view dimensions and same
   generation in evidence unless changing display is the test.
4. Rotate or resize if supported, then background and return. Require new
   proof for the active epoch, visible marker and live pan/zoom. Test physical
   Fold separately; emulator rotation cannot prove fold/unfold continuity.
5. Report exactly which legs passed. Stop a metered device before the approved
   cap even if checks remain. A visible test marker qualifies only the renderer
   milestone, not yet a playable sandbox release.
