# World Signs · internal Android candidate

Android `0.1.34-world-signs` (code 36) packages
[World Signs](WORLD_SIGNS.md) without adding runtime changes.

- Camps explain when feeding residents takes priority over gathering timber.
- **Active world info** shows the current seed, Surface Lab and camp, without
  saving or restoring the world.
- Freshly quenched lava leaves visibly fractured stone. The simulation
  and renderer packet are unchanged by the art refresh.

First Life remains the signed release. This internal ARM64 candidate is
unsigned. Static checks do not qualify Android startup, an in-place
upgrade, physical Fold handling, or frame pacing.
