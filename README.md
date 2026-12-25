# DEMIURGE

An original private god sandbox: shape a seeded world and watch life respond.
The target is native Android gameplay on the EIDOLITH Vulkan renderer.

## Rebuild checkpoint

This repository tracks the separately restarted source, not a restoration of the
original cloud checkout. The original signed First Life APK is not included.
This milestone is a Rust simulation library, tested atlas-ID projection, and
a validated portable terrain snapshot,
not an executable game or an Android release. No renderer fallback is supplied.

EIDOLITH is pinned to
[INFINITUM v0.3.0](https://github.com/ShamelesAbyss/EIDOLITH/tree/1d0e71641841c39c2efc0eaaed67ca17fe3d1433).
The private game owns the water depth; the engine receives projected atlas IDs.
The next runtime work is real ecology, atomic host saves, and an Android Vulkan host.
Existing save compatibility has not been established.

With Rust 1.100.1:

```sh
cargo test --locked --offline --manifest-path core/Cargo.toml
```

## Development safeguards

- Push each tested milestone to this owner-private repository and verify the
  branch by independent readback. Do not rely on a cloud-local copy.
- Keep recovery of the original checkout separate. Never force-push or
  overwrite recovered history. Never commit signing keys or credentials.
- Attach verified signed release artifacts and checksums to private releases
  once available. Keep an owner-private backup independent of the workspace.
