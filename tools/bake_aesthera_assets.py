#!/usr/bin/env python3
"""Verify & bake DEMIURGE AESTHERA studio art assets and update assets/manifest.json.

- Computes exact SHA-256 checksums for every packaged original art file.
- Slices 2x4 sprite sheets into transparent-background PNG cells using flood-fill
  keying against the solid dark slate background (#1B2430) with soft edge feathering.
- Never modifies copyrighted assets or upstream EIDOLITH files.
"""
import hashlib
import json
from collections import deque
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ART_DIR = ROOT / "assets" / "art"
SLICED_DIR = ART_DIR / "sprites"
MANIFEST = ROOT / "assets" / "manifest.json"

CITADEL_NAMES = [
    "walled_citadel", "cliff_castle", "terracotta_cottage", "cobalt_cottage",
    "stone_bridge", "marble_ruins", "watchtower", "sun_spire_wonder",
]
FAUNA_NAMES = [
    "stone_colossus", "horned_titan", "crimson_drake", "sapphire_wyvern",
    "tundra_mammoth", "canopy_stag", "dusk_prowler", "villagers",
]
FLORA_NAMES = [
    "oak_grove", "alpine_spruce", "cliff_waterfall", "snow_peaks",
    "marble_obelisk", "aether_crystal", "fallen_log", "coastal_palms",
]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def remove_bg_floodfill(img, tol=36):
    rgba = img.convert("RGBA")
    px = rgba.load()
    w, h = rgba.size
    # Sample corner average as background color
    samples = [px[0, 0], px[w - 1, 0], px[0, h - 1], px[w - 1, h - 1]]
    br = sum(s[0] for s in samples) // 4
    bg = sum(s[1] for s in samples) // 4
    bb = sum(s[2] for s in samples) // 4

    visited = bytearray(w * h)
    q = deque()
    for x in range(w):
        q.append((x, 0))
        q.append((x, h - 1))
    for y in range(h):
        q.append((0, y))
        q.append((w - 1, y))

    while q:
        x, y = q.popleft()
        idx = y * w + x
        if visited[idx]:
            continue
        r, g, b, _ = px[x, y]
        dist = abs(r - br) + abs(g - bg) + abs(b - bb)
        if dist <= tol * 3:
            visited[idx] = 1
            px[x, y] = (r, g, b, 0)
            if x > 0: q.append((x - 1, y))
            if x + 1 < w: q.append((x + 1, y))
            if y > 0: q.append((x, y - 1))
            if y + 1 < h: q.append((x, y + 1))
        elif dist <= tol * 4:
            visited[idx] = 1
            alpha = int(255 * (dist - tol * 3) / max(tol, 1))
            px[x, y] = (r, g, b, max(0, min(255, alpha)))
    return rgba


def slice_sheet(sheet_path: Path, names: list[str], out_entries: list[dict]):
    try:
        from PIL import Image
    except ImportError:
        print(f"[bake] Pillow not installed; skipping PNG slicing for {sheet_path.name}")
        return
    if not sheet_path.exists():
        return
    img = Image.open(sheet_path)
    w, h = img.size
    cw, ch = w // 4, h // 2
    SLICED_DIR.mkdir(parents=True, exist_ok=True)
    for i, name in enumerate(names):
        col, row = i % 4, i // 4
        crop = img.crop((col * cw, row * ch, (col + 1) * cw, (row + 1) * ch))
        cut = remove_bg_floodfill(crop)
        dst = SLICED_DIR / f"{name}.png"
        cut.save(dst, "PNG", optimize=True)
        out_entries.append({
            "id": name,
            "path": str(dst.relative_to(ROOT)).replace("\\", "/"),
            "width": cut.width,
            "height": cut.height,
            "bytes": dst.stat().st_size,
            "sha256": sha256_file(dst),
            "source_sheet": str(sheet_path.relative_to(ROOT)).replace("\\", "/"),
            "origin": "Original DEMIURGE generated diorama art",
        })
    print(f"[bake] Sliced {len(names)} transparent sprites from {sheet_path.name}")


def main():
    baked_sprites = []
    source_art = []
    for name in sorted(ART_DIR.glob("*.jpg")):
        source_art.append({
            "path": str(name.relative_to(ROOT)).replace("\\", "/"),
            "bytes": name.stat().st_size,
            "sha256": sha256_file(name),
            "origin": "Original DEMIURGE generated art (Operation Apotheosis)",
        })

    slice_sheet(ART_DIR / "demiurge_citadel_architecture_sheet.jpg", CITADEL_NAMES, baked_sprites)
    slice_sheet(ART_DIR / "demiurge_mythic_fauna_sheet.jpg", FAUNA_NAMES, baked_sprites)
    slice_sheet(ART_DIR / "demiurge_flora_terrain_sheet.jpg", FLORA_NAMES, baked_sprites)

    if MANIFEST.exists():
        data = json.loads(MANIFEST.read_text(encoding="utf-8"))
        data["generated_source_art"] = source_art
        data["baked_sprites"] = baked_sprites
        data["packaged_external_media_bytes"] = sum(e["bytes"] for e in source_art) + sum(e["bytes"] for e in baked_sprites)
        MANIFEST.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        print(f"[bake] Updated {MANIFEST} ({len(source_art)} sheets, {len(baked_sprites)} sprites)")


if __name__ == "__main__":
    main()
