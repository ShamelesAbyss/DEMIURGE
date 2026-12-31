#!/usr/bin/env python3
"""Bake three original shoreline rounding masks into the existing AESTHERA texture.

Run: python3 tools/bake-rounded-shoreline.py
Uses only three pinned, already-authored cells of the DEMIURGE terrain atlas.
"""
import hashlib
import io
import json
import math
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ATLAS = "assets/runtime/aesthera_painterly_2048.png"
MANIFEST = "assets/runtime/aesthera_painterly_manifest.json"
TERRAIN = "assets/runtime/terrain_painterly_448.png"
LEDGER = "assets/manifest.json"
LAYOUT = (
    ("shallow", 33, 1512, "22fdf27cd7d7472de6be1739c30fcf30eb45e6b39890678720ae9eb5d8655ac8"),
    ("deep", 32, 1548, "8c0cc0c76048757f829536897be7d85ecbba84160838a64758b3fdcf5cb1f957"),
    ("silt", 62, 1584, "ed343ae60dd0959587df397bfae5bfd3f368e28064d4fb3d978b5b14cec0af24"),
)
SIZE = 32
PAD = 2
SLOT = SIZE + PAD * 2


def digest(payload):
    return hashlib.sha256(payload).hexdigest()


def blend(a, b, t):
    return tuple(round(v * (1 - t) + w * t) for v, w in zip(a, b))


def smooth(a, b, x):
    t = min(1, max(0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def paint_corner(terrain, style, source_id, expected):
    sx, sy = (source_id % 16) * 28 + 2, (source_id // 16) * 28 + 2
    source = terrain.crop((sx, sy, sx + 24, sy + 24))
    if digest(source.tobytes()) != expected:
        raise ValueError(f"original shoreline pigment changed: terrain tile {source_id}")
    source = source.resize((SIZE, SIZE), Image.Resampling.LANCZOS)
    sprite = Image.new("RGBA", (SIZE, SIZE))
    for y in range(SIZE):
        for x in range(SIZE):
            u, v = (x + 0.5) / SIZE, (y + 0.5) / SIZE
            ripple = 0.012 * math.sin((u + v) * 14) * (4 * u * v)
            sd = math.hypot(1 - u, 1 - v) - 1 + ripple
            coverage = smooth(-0.055, 0.045, sd)
            color = source.getpixel((x, y))[:3]
            band = (1 - smooth(0, 0.10, abs(sd - 0.025))) * (0.62 + 0.25 * math.sin((u - v) * 22))
            if style == "silt":
                color = blend(color, (195, 179, 109), 0.26)
                color = blend(color, (109, 161, 154), band * 0.65)
            else:
                color = blend(color, (29, 105, 116) if style == "shallow" else (27, 58, 82), 0.43)
                color = blend(color, (142, 199, 188), band * 0.48)
            sprite.putpixel((x, y), (*color, round(coverage * 255)))
    return sprite


def protected_rects(manifest):
    x, y, w, h = manifest["legacy_reserved_quadrant"]
    yield (x, y, x + w, y + h)
    for info in manifest["sprites"].values():
        x, y, w, h = [info[k] for k in ("px", "py", "pw", "ph")]
        yield (x - 4, y - 4, x + w + 4, y + h + 4)
    for group in ("ethelia_animation_sets", "living_kingdoms_sprite_sets", "ethelia_aquatic_sprite_sets"):
        for info in manifest.get(group, {}).values():
            frames = info["frames"]
            if isinstance(frames, dict):
                frames = [frame for clip in frames.values() for frame in clip]
            for frame in frames:
                x, y, w, h = frame["rect"]
                yield (x - 2, y - 2, x + w + 2, y + h + 2)


def overlap(a, b):
    return a[0] < b[2] and a[2] > b[0] and a[1] < b[3] and a[3] > b[1]


def bake():
    ledger = json.loads((ROOT / LEDGER).read_bytes())
    rows = ledger["runtime_gpu_atlases"]
    paths = (ATLAS, MANIFEST, TERRAIN)
    previous = {path: (ROOT / path).read_bytes() for path in paths}
    for path, data in previous.items():
        matching = [r for r in rows if r["path"] == path]
        if len(matching) != 1 or matching[0]["sha256"] != digest(data) or matching[0]["bytes"] != len(data):
            raise ValueError(f"input {path} differs from its provenance ledger")
    atlas = Image.open(io.BytesIO(previous[ATLAS])).convert("RGBA")
    terrain = Image.open(io.BytesIO(previous[TERRAIN])).convert("RGBA")
    manifest = json.loads(previous[MANIFEST])
    if atlas.size != (2048, 2048) or terrain.size != (448, 420):
        raise ValueError("unexpected AESTHERA or terrain atlas dimensions")
    prior = manifest.get("rounded_shoreline_sprites")
    protection = list(protected_rects(manifest))
    staged = {}
    for style, source_id, x, expected in LAYOUT:
        box = (x, 0, x + SLOT, SLOT)
        if any(overlap(box, other) for other in protection):
            raise ValueError(f"shoreline sprite intersects an existing allocation: {box}")
        if prior is None and atlas.crop(box).getbbox(alpha_only=False) is not None:
            raise ValueError(f"would overwrite an occupied allocation: {box}")
        frame = paint_corner(terrain, style, source_id, expected)
        for y in range(SLOT):
            sy = max(0, min(SIZE - 1, y - PAD))
            for ax in range(SLOT):
                sx = max(0, min(SIZE - 1, ax - PAD))
                atlas.putpixel((x + ax, y), frame.getpixel((sx, sy)))
        staged[style] = {
            "rect": [x + PAD, PAD, SIZE, SIZE],
            "guard_px": PAD,
            "source_terrain_slot": source_id,
            "source_tile_rgba_sha256": expected,
        }
    metadata = {
        "schema": "demiurge.shoreline_sprite_masks.v1",
        "origin": "top_left",
        "alpha_mode": "straight",
        "corner_anchor_px": [0, 0],
        "forge": "tools/bake-rounded-shoreline.py",
        "provenance": "Original DEMIURGE source pigment with authored quarter-arc wet banks",
        "sprites": staged,
    }
    if prior is not None and prior != metadata:
        raise ValueError("shoreline metadata changed; migrate the atlas layout explicitly")
    manifest["rounded_shoreline_sprites"] = metadata
    out = io.BytesIO()
    atlas.save(out, format="PNG", compress_level=9)
    payloads = {
        ATLAS: out.getvalue(),
        MANIFEST: (json.dumps(manifest, indent=2, ensure_ascii=False) + "\n").encode("utf-8"),
    }
    for row in rows:
        if row["path"] in payloads:
            data = payloads[row["path"]]
            row.update(bytes=len(data), sha256=digest(data))
    ledger["packaged_external_media_bytes"] = sum(row["bytes"] for row in rows) + (
        ROOT / "assets/art/demiurge_key_art_banner.jpg"
    ).stat().st_size
    for path, payload in payloads.items():
        (ROOT / path).write_bytes(payload)
    (ROOT / LEDGER).write_bytes((json.dumps(ledger, indent=2, ensure_ascii=False) + "\n").encode("utf-8"))
    print(f"Baked 3 guarded AESTHERA shore sprites, atlas {digest(payloads[ATLAS])}.")


if __name__ == "__main__":
    bake()
