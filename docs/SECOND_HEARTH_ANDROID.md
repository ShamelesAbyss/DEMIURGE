# Second Hearth · internal Android candidate

Android `0.1.35-second-hearth` (code 37) packages
[Second Hearth](SECOND_HEARTH.md) without adding runtime changes.

- The **Camp** tool can reopen an abandoned site on safe ground with two
  reachable meals. Existing shelters, wood, and the simulation clock stay put.
- After a fire, seeded ash variants leave broken stems in the scorched ground.
- **Active world info** separates a tool result from the Android surface and
  Vulkan acceptance it observed. This does not verify pixels or frame rate.

First Life remains the signed release. This internal ARM64 candidate is
unsigned. Static checks do not qualify Android startup, an in-place
upgrade, physical Fold handling, or frame pacing.
