# Starfall · internal Android candidate

Android `0.1.37-starfall` (code 39) packages
[Starfall](STARFALL.md) without adding runtime changes.

- **Meteor** drops actual lava and can ignite nearby dry fuel. It does not
  deform elevation or advance time.
- **Create seeded copy** produces a separate world from an unsigned
  decimal seed. The active world changes only after confirmed activation.
- Camps prioritize threatened forage within their existing gathering quotas.

This is an unsigned internal ARM64 candidate, not a public release.
Package checks do not qualify installed Android behavior, physical Fold
handling or frame pacing.
