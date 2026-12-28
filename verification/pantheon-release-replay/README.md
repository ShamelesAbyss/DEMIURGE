# Pantheon two-settlement release replay

This host-only test rebuilds the source tag behind the signed v0.0.3
(code 46) release and the target commit. It neither downloads nor runs the
Android APK and does not use player data.

```sh
bash verification/pantheon-release-replay/run.sh b3f40f04f83252fa8f9f06da5bab29b52d1d463f
```

The stable tag resolves to `03a5db9c71f3507c78fd4c589a0747768b7b52f5`.
With Rust 1.100.1, the actual native Camp UI tap path founds (256,256),
rejects a too-near camp unchanged, then founds (262,256) and saves DME4
after one Step. The target rejects a corrupted staged restore without
changing the current world, opens the valid save while paused, and
reproduces the bytes. The next Step keeps both settlement IDs and matches
the release's bytes exactly.

Observed SHA-256:
- Saved at Step 1: `61dcd2a71a26d7cb8f8a2903d742df1bf2a55a93361518158d6b4595b72bbc08`
- Next Step: `a3dc5ed341b88b05ae329acf15f35dbb86156e82828beee772a65ec1198b36bf`

This covers migration through player input and one synthetic world. It is
not Android in-place installation, SAF picker, physical Fold, or universal
save proof.
