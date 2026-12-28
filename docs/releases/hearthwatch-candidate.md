# Hearthwatch · Android code 47 candidate

Pantheon v0.0.3 (code 46) remains the signed release. This candidate uses
the same package ID and the same pinned EIDOLITH 0.6.0 AION Vulkan renderer.
There is no new save format.

## Changes

- **Settlement finder:** World Controls lists current population and map coordinates.
  Selecting a town centers it at existing zoom and opens its Observatory.
  Works for both a single legacy Camp and a multi-settlement Pantheon lab.
- **Survival:** A critically hungry resident can interrupt ordinary work to
  take a safe step toward a stocked pantry. The resident must actually enter
  meal range before eating; caravans and relocation keep their priorities.
  A meal cannot revive a resident whose health has already reached zero.
- **Firefighting:** Quench offers a single cell, five-cell cross, or 13-cell
  brush. Violet outlines mark actual extinguished cells, not the whole
  painted area. The tool does not advance the simulation, refill fuel, or
  change water or lava.
- **Winter terrain:** Snow mixes icy wind lips, blue ice bowls and slate
  shoulders. Variations stay in place when panning and reuse the existing
  Vulkan atlas/draw lane. The world seed and terrain state still own what is snow.
- **Release continuity:** The optional signing preflight checks that the
  returned signed APK contains the exact approved unsigned payload, in
  addition to package ID, monotonically increasing version, and certificate.

## Verification and limits

- [Host tests](../../verification/pantheon-release-replay) compare native
  DME4 save/restore and next-Step output with the pinned Pantheon release source.
- [Snow proof](../../verification/snow-drift) uses real generated atlas
  bytes and viewport IDs offline. It is not a Vulkan screenshot.
- Android install/update, physical Fold behavior, and visual performance
  are separate gates. An unsigned candidate is not an APK release.

The local integrated build passed 255 Rust tests and six APK-preflight tests.
The two-town Pantheon DME4 fixture reopened byte-identically in the candidate
and produced the same bytes after its next Step. The ARM64 package is
non-debug, unsigned, and passed 16 KiB ZIP and ELF checks. Pinned AION
Vulkan shader modules were verified in the native library.

Unsigned APK SHA-256:
`672535844c3042158d732837abc4f7b664fcbd98a7e41528d096f02b81af3647`.
