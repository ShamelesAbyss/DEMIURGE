# Quench Chamber

This is a terminal-testable DEMIURGE experiment, not a feature in the Android
APK. It runs EIDOLITH v0.4.0 Living Terrain in a one-chunk (16×16) closed,
side-view stone chamber. The regular top-down Surface Lab is unchanged.
No files are loaded or saved by the experiment; DEMIURGE's DME formats and
game worlds are untouched.

From this repository's root, place a clean checkout of EIDOLITH commit
`df648a1e032a4903f7773ceb5f142f5d1baca695` in `upstream/`. Then run:

```sh
experiments/quench/run.sh test
experiments/quench/run.sh run -- water lava-full step
experiments/quench/run.sh run -- water lava-low step
```

Water goes into the left inlet. Lava goes into the adjacent right inlet.
Only `step` advances the matter simulation. Low lava plus water creates
stone and steam; a full charge creates obsidian and steam. Either fluid
alone is a negative control. A pour into an occupied inlet is rejected.

The chamber accepts at most 192 actions and 128 manual steps per run.
Its Rust API supports exact same-build in-memory replay by rebuilding the
initial chamber and rerunning the accepted actions, not by loading ELT1.
The engine's ELT1 format does not preserve every continuation field.
No Android controls, graphics, save import/export or shared-world physics
are claimed by this checkpoint.
