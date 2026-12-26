# Wildlife tools

Pick **Grazer** (horned silhouette) or **Prowler** (long tail), then tap safe,
unoccupied land. The first successful animal placement can start an empty
32×32 Surface Lab with just that animal. Starting the lab with **Step** still
chooses the seeded starter population. Once the lab exists, new animals can only
be placed inside its amber boundary. Move or zoom independently with the pan
gesture or select Pan. The toolbar wraps on narrow surfaces.

Rust validates passability, occupancy and population before committing a
spawn. A rejected first placement does not create a lab. Spawn edits the
same wildlife grid that Step advances; the Vulkan host draws the generated
sprite atlas. The toolbar and touch targets share one layout calculation.

The lab and wildlife are still session-only. Terrain paint persists through
the existing DME1 save. The Rust fixed-step clock has tested pause and bounded
1×/2×/5×/fast scheduling, but no Android control or automatic simulation is
wired to it yet.

No Android runtime, fold, pinch, or device performance claim is made for this
build. It does not replace the distinct frozen terrain-device candidate.

## Local verification

- 94 Rust tests passed (45 core, 49 host), including tool selection → spawn →
  actual textured quad and an unchanged terrain save.
- ARM64 unsigned code 6 `0.1.5-wildlife-tools`, 2,447,620 bytes, passed static
  Vulkan/16 KiB package inspection with no external images.
- Unsigned SHA-256: `8fbe51e10730fb7c40dd3ef15bea320e6f2a317bff78d6bac15308098973611a`.
