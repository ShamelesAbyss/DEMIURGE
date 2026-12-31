#!/usr/bin/env python3
"""Bake two seam-safe 4x4 terrain families into DEMIURGE's existing atlas.

Run: python3 tools/bake-world-aligned-materials.py
The original in-house ground sheet remains the only artwork input. Re-baking
a previously packed atlas is supported; any different layout fails closed.
"""
import hashlib
import io
import json
from pathlib import Path

from PIL import Image, ImageEnhance

ROOT = Path(__file__).resolve().parents[1]
GROUND = "assets/art/demiurge_painterly_ground_sheet.jpg"
GROUND_SHA = "1ebf6b9c8cf08cdb9823e896a6e31de29b5f382b8afbcaac1d7f0d80cce5bac2"
ATLAS = "assets/runtime/terrain_painterly_448.png"
LEGACY_RGBA_SHA = "d2d173575fe8c26df17abec4f53655012b6780d4c3dcb0905d00c3b200df214a"
LEDGER = "assets/manifest.json"
RAW = "crates/lumen_host/assets/world-aligned-terrain-96.rgba"
FAMILIES = (("meadow", 208, (0, 0)), ("woodland", 224, (1, 1)))
WIDTH, HEIGHT, STRIDE, TILE, GUARD = 448, 420, 28, 24, 2
LAYOUT_COLUMNS = 16


def digest(data):
    return hashlib.sha256(data).hexdigest()


def weights(coord):
    """Crossfade across the torus wrap without smoothing internal tile joins."""
    def smoother(step):
        t = step / 12.0
        return 0.5 + 0.5 * t*t*(3.0 - 2.0*t)

    if coord < 12:
        weight = smoother(coord)
        return ((coord+12, weight), (coord+108, 1.0-weight))
    if coord >= 84:
        weight = smoother(95-coord)
        return ((coord+12, weight), (coord-84, 1.0-weight))
    return ((coord+12, 1.0),)


def pigment(sheet, col, row):
    w, h = sheet.width // 4, sheet.height // 2
    layer = sheet.crop((col*w+10, row*h+10, (col+1)*w-10, (row+1)*h-10))
    layer = ImageEnhance.Color(layer.resize((120, 120), Image.Resampling.LANCZOS)).enhance(0.91)
    result = Image.new("RGBA", (TILE*4, TILE*4))
    for y in range(TILE*4):
        for x in range(TILE*4):
            rgb = [0.0] * 3
            for sx, wx in weights(x):
                for sy, wy in weights(y):
                    for channel, value in enumerate(layer.getpixel((sx, sy))):
                        rgb[channel] += value * wx * wy
            result.putpixel((x, y), (*map(round, rgb), 255))
    return result


def slot_origin(id):
    return ((id % LAYOUT_COLUMNS)*STRIDE, (id // LAYOUT_COLUMNS)*STRIDE)


def paste_slot(atlas, swatch, id, x, y):
    ox, oy = slot_origin(id)
    for ty in range(STRIDE):
        sy = y + max(0, min(TILE-1, ty-GUARD))
        for tx in range(STRIDE):
            sx = x + max(0, min(TILE-1, tx-GUARD))
            atlas.putpixel((ox+tx, oy+ty), swatch.getpixel((sx, sy)))


def bake():
    atlas_path = ROOT / ATLAS
    ledger_path = ROOT / LEDGER
    old = atlas_path.read_bytes()
    terrain = Image.open(io.BytesIO(old)).convert("RGBA")
    if terrain.size != (WIDTH, HEIGHT):
        raise ValueError("unexpected atlas size; not DEMIURGE LUMEN terrain")
    art_bytes = (ROOT / GROUND).read_bytes()
    if digest(art_bytes) != GROUND_SHA:
        raise ValueError("artwork does not match the original DEMIURGE ground sheet")
    art = Image.open(io.BytesIO(art_bytes)).convert("RGB")
    ledger = json.loads(ledger_path.read_bytes())
    rows = ledger["runtime_gpu_atlases"]
    terrain_rows = [row for row in rows if row["path"] == ATLAS]
    if len(terrain_rows) != 1:
        raise ValueError("expected one terrain atlas entry")
    terrain_row = terrain_rows[0]
    if terrain_row["bytes"] != len(old) or terrain_row["sha256"] != digest(old):
        raise ValueError("terrain atlas input disagrees with the provenance ledger")
    swatches = [pigment(art, *coords) for _, _, coords in FAMILIES]
    raw = b"".join(swatch.tobytes() for swatch in swatches)
    if len(raw) != 73728:
        raise ValueError("invalid raw terrain size")
    metadata = {
        "version": 1,
        "source": GROUND,
        "source_sha256": GROUND_SHA,
        "forge": "tools/bake-world-aligned-materials.py",
        "prior_rgba_sha256": LEGACY_RGBA_SHA,
        "addressing": "stride-one world tile: family base + (x & 3) + 4*(y & 3)",
        "tile_px": TILE,
        "gutter_px": GUARD,
        "raw_layout": "two 96x96 packed row-major RGBA8 sheets (meadow then woodland)",
        "raw_path": RAW,
        "raw_bytes": len(raw),
        "raw_sha256": digest(raw),
        "materials": [{"id": name, "base_slot": base, "tile_count": 16, "source_sheet_col_row": list(coords)}
                      for name, base, coords in FAMILIES],
    }
    previous = terrain_row.get("world_aligned_materials")
    if previous is None:
        if digest(terrain.tobytes()) != LEGACY_RGBA_SHA:
            raise ValueError("would overwrite an unknown terrain layout; inspect slots 208..239 first")
    elif previous != metadata:
        raise ValueError("world-aligned layout changed; plan the atlas migration explicitly")

    for (_, base, _), swatch in zip(FAMILIES, swatches):
        for i in range(16):
            paste_slot(terrain, swatch, base+i, (i%4)*TILE, (i//4)*TILE)
    encoded = io.BytesIO()
    terrain.save(encoded, format="PNG", compress_level=9)
    data = encoded.getvalue()
    terrain_row.update(bytes=len(data), sha256=digest(data), world_aligned_materials=metadata)
    banner = ROOT / "assets/art/demiurge_key_art_banner.jpg"
    ledger["packaged_external_media_bytes"] = sum(row["bytes"] for row in rows) + banner.stat().st_size
    raw_path = ROOT / RAW
    raw_path.parent.mkdir(parents=True, exist_ok=True)
    raw_path.write_bytes(raw)
    atlas_path.write_bytes(data)
    ledger_path.write_bytes((json.dumps(ledger, indent=2, ensure_ascii=False) + "\n").encode("utf-8"))
    print(f"Baked 32 world-aligned terrain tiles from original pigment ({digest(data)}).")


if __name__ == "__main__":
    bake()
