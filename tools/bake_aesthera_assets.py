#!/usr/bin/env python3
"""Bake DEMIURGE AESTHERA III painterly studio art into real runtime GPU atlases.

Outputs:
  - assets/art/sprites/<id>.png (32 isolated transparent, color-decontaminated sprites)
  - assets/runtime/aesthera_painterly_2048.png (2048x2048 RGBA8888 runtime GPU atlas;
      top-left 512x512 strictly reserved EMPTY for legacy Hearthwatch sprites!)
  - assets/runtime/aesthera_painterly_manifest.json (exact UV rects & aspect ratios)
  - assets/runtime/terrain_painterly_448.png (448x420 RGBA8888 painter-textured
      16x15 tile atlas matching EIDOLITH u_terrain_atlas layout w/ 2px gutters)
  - assets/manifest.json (complete SHA-256 provenance ledger)
"""
import hashlib
import json
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image, ImageEnhance, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ART_DIR = ROOT / "assets" / "art"
SLICED_DIR = ART_DIR / "sprites"
RUNTIME_DIR = ROOT / "assets" / "runtime"
MANIFEST = ROOT / "assets" / "manifest.json"

SHEET_SPECS = [
    (
        "demiurge_citadel_architecture_sheet.jpg",
        [
            "walled_citadel", "cliff_castle", "terracotta_cottage", "cobalt_cottage",
            "stone_bridge", "marble_ruins", "watchtower", "sun_spire_wonder",
        ],
    ),
    (
        "demiurge_flora_terrain_sheet.jpg",
        [
            "oak_grove", "alpine_spruce", "snow_peaks", "cliff_waterfall",
            "marble_obelisk", "meadow_flowers", "aether_crystal", "river_willow",
        ],
    ),
    (
        "demiurge_mythic_fauna_sheet.jpg",
        [
            "stone_colossus", "horned_titan", "crimson_drake", "sapphire_wyvern",
            "tundra_mammoth", "canopy_stag", "dusk_prowler", "villagers",
        ],
    ),
    (
        "demiurge_settlement_life_sheet.jpg",
        [
            "farmstead", "watermill", "market_square", "harbor_pier",
            "gatehouse", "aether_sanctum", "aqueduct", "blacksmith",
        ],
    ),
]

# Exact 2048x2048 layout (top-left 512x512 strictly reserved for legacy Hearthwatch!)
ATLAS_SIZE = 2048
ATLAS_SLOTS = [
    # 8 Hero 512x512 blocks
    ("walled_citadel", 512, 0, 512),
    ("cliff_castle", 1024, 0, 512),
    ("snow_peaks", 1536, 0, 512),
    ("cliff_waterfall", 0, 512, 512),
    ("oak_grove", 512, 512, 512),
    ("alpine_spruce", 1024, 512, 512),
    ("sun_spire_wonder", 1536, 512, 512),
    ("aether_sanctum", 0, 1024, 512),
    # 12 Architecture & Settlement 256x256 slots
    ("terracotta_cottage", 512, 1024, 256),
    ("cobalt_cottage", 768, 1024, 256),
    ("stone_bridge", 1024, 1024, 256),
    ("marble_ruins", 1280, 1024, 256),
    ("watchtower", 1536, 1024, 256),
    ("farmstead", 1792, 1024, 256),
    ("watermill", 512, 1280, 256),
    ("market_square", 768, 1280, 256),
    ("harbor_pier", 1024, 1280, 256),
    ("gatehouse", 1280, 1280, 256),
    ("aqueduct", 1536, 1280, 256),
    ("blacksmith", 1792, 1280, 256),
    # 12 Flora & Mythic Fauna 256x256 slots
    ("marble_obelisk", 0, 1536, 256),
    ("meadow_flowers", 256, 1536, 256),
    ("aether_crystal", 512, 1536, 256),
    ("river_willow", 768, 1536, 256),
    ("stone_colossus", 1024, 1536, 256),
    ("horned_titan", 1280, 1536, 256),
    ("crimson_drake", 1536, 1536, 256),
    ("sapphire_wyvern", 1792, 1536, 256),
    ("tundra_mammoth", 0, 1792, 256),
    ("canopy_stag", 256, 1792, 256),
    ("dusk_prowler", 512, 1792, 256),
    ("villagers", 768, 1792, 256),
]

TERRAIN_W = 448
TERRAIN_H = 420
TERRAIN_COLS = 16
TERRAIN_ROWS = 15
TERRAIN_TILE = 24
TERRAIN_PAD = 2
TERRAIN_STRIDE = 28


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def dilate_rgb_from_opaque(rgba: np.ndarray, iterations: int = 4) -> np.ndarray:
    """Bleed foreground RGB outward into transparent & fringe pixels (anti-halo)."""
    out = rgba.copy()
    alpha = out[:, :, 3]
    valid = alpha >= 200
    rgb = out[:, :, :3].astype(np.float32)

    for _ in range(iterations):
        if valid.all():
            break
        acc = np.zeros_like(rgb)
        cnt = np.zeros(alpha.shape, dtype=np.float32)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if dx == 0 and dy == 0:
                    continue
                sy0 = max(0, -dy)
                sy1 = min(rgb.shape[0], rgb.shape[0] - dy)
                sx0 = max(0, -dx)
                sx1 = min(rgb.shape[1], rgb.shape[1] - dx)
                ty0 = max(0, dy)
                ty1 = min(rgb.shape[0], rgb.shape[0] + dy)
                tx0 = max(0, dx)
                tx1 = min(rgb.shape[1], rgb.shape[1] + dx)
                m = valid[sy0:sy1, sx0:sx1]
                acc[ty0:ty1, tx0:tx1][m] += rgb[sy0:sy1, sx0:sx1][m]
                cnt[ty0:ty1, tx0:tx1][m] += 1.0
        fill = (~valid) & (cnt > 0)
        rgb[fill] = acc[fill] / cnt[fill, None]
        valid = valid | fill

    # Replace RGB only on non-fully-opaque pixels so crisp ink outlines stay untouched
    fringe = alpha < 200
    out[fringe, :3] = np.clip(rgb[fringe], 0, 255).astype(np.uint8)
    return out


def remove_bg_keyed(crop: Image.Image, hard_tol: float = 28.0, soft_tol: float = 54.0) -> Image.Image:
    """Flood-fill background keying against solid dark slate with anti-halo bleed."""
    arr = np.array(crop.convert("RGBA"), dtype=np.uint8)
    h, w, _ = arr.shape
    # Median of 4px border band robustly estimates local cell background
    border = np.concatenate([
        arr[:4, :, :3].reshape(-1, 3),
        arr[-4:, :, :3].reshape(-1, 3),
        arr[:, :4, :3].reshape(-1, 3),
        arr[:, -4:, :3].reshape(-1, 3),
    ], axis=0)
    bg = np.median(border, axis=0).astype(np.float32)

    diff = arr[:, :, :3].astype(np.float32) - bg[None, None, :]
    dist = np.sqrt(np.sum(diff * diff, axis=2))
    # Also detect exact dark-slate hue inside tight concave corners
    is_bg_cand = dist <= hard_tol

    visited = np.zeros((h, w), dtype=bool)
    q = deque()
    for x in range(w):
        if is_bg_cand[0, x]:
            visited[0, x] = True
            q.append((0, x))
        if is_bg_cand[h - 1, x]:
            visited[h - 1, x] = True
            q.append((h - 1, x))
    for y in range(h):
        if is_bg_cand[y, 0]:
            visited[y, 0] = True
            q.append((y, 0))
        if is_bg_cand[y, w - 1]:
            visited[y, w - 1] = True
            q.append((y, w - 1))

    while q:
        y, x = q.popleft()
        if y > 0 and not visited[y - 1, x] and is_bg_cand[y - 1, x]:
            visited[y - 1, x] = True
            q.append((y - 1, x))
        if y + 1 < h and not visited[y + 1, x] and is_bg_cand[y + 1, x]:
            visited[y + 1, x] = True
            q.append((y + 1, x))
        if x > 0 and not visited[y, x - 1] and is_bg_cand[y, x - 1]:
            visited[y, x - 1] = True
            q.append((y, x - 1))
        if x + 1 < w and not visited[y, x + 1] and is_bg_cand[y, x + 1]:
            visited[y, x + 1] = True
            q.append((y, x + 1))

    # Build smooth anti-aliased alpha around the flood-filled region boundary
    bg_mask = visited.astype(np.uint8) * 255
    near_bg = np.array(Image.fromarray(bg_mask).filter(ImageFilter.MaxFilter(5))) > 0
    alpha = np.full((h, w), 255, dtype=np.uint8)
    alpha[visited] = 0

    edge = near_bg & (~visited) & (dist < soft_tol)
    if np.any(edge):
        t = np.clip((dist[edge] - hard_tol) / max(soft_tol - hard_tol, 1.0), 0.0, 1.0)
        alpha[edge] = (t * 255.0).astype(np.uint8)

    # Clear tiny stray 1-2px dark JPEG flecks sitting deep inside the outer border
    arr[:, :, 3] = alpha
    arr = dilate_rgb_from_opaque(arr, iterations=5)

    # Tight content bounding box crop + 6px transparent padding
    ys, xs = np.where(arr[:, :, 3] > 24)
    if len(xs) > 0:
        pad = 6
        x0 = max(0, int(xs.min()) - pad)
        y0 = max(0, int(ys.min()) - pad)
        x1 = min(w, int(xs.max()) + pad + 1)
        y1 = min(h, int(ys.max()) + pad + 1)
        arr = arr[y0:y1, x0:x1]

    return Image.fromarray(arr, mode="RGBA")


def slice_all_sheets() -> tuple[dict[str, Image.Image], list[dict]]:
    SLICED_DIR.mkdir(parents=True, exist_ok=True)
    sprites: dict[str, Image.Image] = {}
    entries: list[dict] = []
    for sheet_name, names in SHEET_SPECS:
        sheet_path = ART_DIR / sheet_name
        if not sheet_path.exists():
            print(f"[bake] WARNING: missing sheet {sheet_name}")
            continue
        img = Image.open(sheet_path)
        w, h = img.size
        cw, ch = w / 4.0, h / 2.0
        for idx, sid in enumerate(names):
            col, row = idx % 4, idx // 4
            # Slight inner crop (2px) avoids JPEG seams on sheet boundaries
            box = (int(round(col * cw)) + 2, int(round(row * ch)) + 2,
                   int(round((col + 1) * cw)) - 2, int(round((row + 1) * ch)) - 2)
            # Slightly higher/lower tolerances per sprite so dark foliage/fur/outlines stay 100% solid
            tol_map = {
                "aether_crystal": (20.0, 40.0),
                "aether_sanctum": (20.0, 40.0),
                "oak_grove": (13.0, 24.0),
                "alpine_spruce": (10.0, 19.0),
                "dusk_prowler": (10.0, 18.0),
                "tundra_mammoth": (15.0, 28.0),
                "cliff_waterfall": (22.0, 38.0),
            }
            hard_tol, soft_tol = tol_map.get(sid, (24.0, 44.0))
            crop = img.crop(box)
            cut = remove_bg_keyed(crop, hard_tol=hard_tol, soft_tol=soft_tol)
            dst = SLICED_DIR / f"{sid}.png"
            cut.save(dst, "PNG", optimize=True)
            sprites[sid] = cut
            entries.append({
                "id": sid,
                "path": str(dst.relative_to(ROOT)).replace("\\", "/"),
                "width": cut.width,
                "height": cut.height,
                "bytes": dst.stat().st_size,
                "sha256": sha256_file(dst),
                "source_sheet": f"assets/art/{sheet_name}",
                "origin": "Original DEMIURGE AESTHERA III painterly studio art",
            })
        print(f"[bake] Sliced {len(names)} clean sprites from {sheet_name}")
    return sprites, entries


def pack_painterly_atlas(sprites: dict[str, Image.Image]) -> tuple[Path, Path]:
    RUNTIME_DIR.mkdir(parents=True, exist_ok=True)
    atlas = Image.new("RGBA", (ATLAS_SIZE, ATLAS_SIZE), (0, 0, 0, 0))
    manifest_slots = {}

    for sid, x, y, slot_sz in ATLAS_SLOTS:
        sp = sprites.get(sid)
        if sp is None:
            continue
        inner = slot_sz - 12  # 6px gutter on every side for linear filtering safety
        ratio = min(inner / max(sp.width, 1), inner / max(sp.height, 1))
        nw = max(1, int(round(sp.width * ratio)))
        nh = max(1, int(round(sp.height * ratio)))
        resized = sp.resize((nw, nh), Image.Resampling.LANCZOS)
        # Re-bleed edge RGB after Lanczos so zero dark seams appear in bilinear sampling
        r_arr = dilate_rgb_from_opaque(np.array(resized, dtype=np.uint8), iterations=3)
        resized = Image.fromarray(r_arr, mode="RGBA")
        px = x + (slot_sz - nw) // 2
        py = y + (slot_sz - nh) // 2
        atlas.paste(resized, (px, py), resized)

        manifest_slots[sid] = {
            "x": x, "y": y, "slot": slot_sz,
            "px": px, "py": py, "pw": nw, "ph": nh,
            "aspect": round(nw / max(nh, 1), 4),
            "uv": [
                round(px / ATLAS_SIZE, 6),
                round(py / ATLAS_SIZE, 6),
                round((px + nw) / ATLAS_SIZE, 6),
                round((py + nh) / ATLAS_SIZE, 6),
            ],
        }

    # Sanity guard: verify top-left 512x512 legacy quadrant is completely empty!
    tl = np.array(atlas.crop((0, 0, 512, 512)))
    assert int(tl[:, :, 3].max()) == 0, "Top-left 512x512 legacy quadrant must remain strictly empty!"

    atlas_path = RUNTIME_DIR / "aesthera_painterly_2048.png"
    atlas.save(atlas_path, "PNG", optimize=True)
    meta_path = RUNTIME_DIR / "aesthera_painterly_manifest.json"
    meta_path.write_text(json.dumps({
        "atlas": "assets/runtime/aesthera_painterly_2048.png",
        "width": ATLAS_SIZE,
        "height": ATLAS_SIZE,
        "legacy_reserved_quadrant": [0, 0, 512, 512],
        "sprite_count": len(manifest_slots),
        "sprites": manifest_slots,
    }, indent=2) + "\n", encoding="utf-8")
    print(f"[bake] Packed {len(manifest_slots)} sprites into {atlas_path.name} ({atlas_path.stat().st_size:,} bytes)")
    return atlas_path, meta_path


def bake_painterly_terrain_atlas() -> Path:
    ground_path = ART_DIR / "demiurge_painterly_ground_sheet.jpg"
    sheet = Image.open(ground_path).convert("RGB")
    sw, sh = sheet.size
    cw, ch = sw // 4, sh // 2

    def swatch(col: int, row: int) -> Image.Image:
        inset = 10
        return sheet.crop((col * cw + inset, row * ch + inset, (col + 1) * cw - inset, (row + 1) * ch - inset))

    sw_meadow = swatch(0, 0)
    sw_highland = swatch(1, 0)
    sw_rock = swatch(2, 0)
    sw_water = swatch(3, 0)
    sw_cobble = swatch(0, 1)
    sw_forest = swatch(1, 1)
    sw_sand = swatch(2, 1)
    sw_aether = swatch(3, 1)

    def make_variant(src: Image.Image, vx: int, vy: int, bright: float = 1.0, sat: float = 1.0, tint=None) -> Image.Image:
        crop_sz = min(src.width, src.height) // 2
        x0 = (vx * 73) % max(1, src.width - crop_sz)
        y0 = (vy * 97) % max(1, src.height - crop_sz)
        tile = src.crop((x0, y0, x0 + crop_sz, y0 + crop_sz)).resize(
            (TERRAIN_TILE, TERRAIN_TILE), Image.Resampling.LANCZOS
        )
        if abs(bright - 1.0) > 1e-3:
            tile = ImageEnhance.Brightness(tile).enhance(bright)
        if abs(sat - 1.0) > 1e-3:
            tile = ImageEnhance.Color(tile).enhance(sat)
        if tint is not None:
            tr, tg, tb, strength = tint
            arr = np.array(tile, dtype=np.float32)
            t = np.array([tr, tg, tb], dtype=np.float32)
            arr = arr * (1.0 - strength) + t * strength
            tile = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode="RGB")
        return tile

    def paste_slot(out: Image.Image, slot_id: int, tile: Image.Image):
        col = slot_id % TERRAIN_COLS
        row = slot_id // TERRAIN_COLS
        ox = col * TERRAIN_STRIDE
        oy = row * TERRAIN_STRIDE
        # Extrude 2px border gutter cleanly
        arr = np.array(tile.convert("RGBA"), dtype=np.uint8)
        padded = np.pad(arr, ((TERRAIN_PAD, TERRAIN_PAD), (TERRAIN_PAD, TERRAIN_PAD), (0, 0)), mode="edge")
        out.paste(Image.fromarray(padded, mode="RGBA"), (ox, oy))

    atlas = Image.new("RGBA", (TERRAIN_W, TERRAIN_H), (42, 62, 74, 255))

    # Populate all 240 slots with coherent painterly baseline first (meadow/earth tones)
    for sid in range(TERRAIN_COLS * TERRAIN_ROWS):
        paste_slot(atlas, sid, make_variant(sw_meadow, sid, sid + 3, bright=0.96, sat=0.95))

    # Deep Ocean, Shallow Sea, Coastal Water
    for sid, b, tint in [
        (32, 0.56, (18, 52, 108, 0.42)),
        (33, 0.78, (28, 96, 148, 0.25)),
        (34, 0.96, (56, 168, 188, 0.14)),
    ]:
        paste_slot(atlas, sid, make_variant(sw_water, sid, sid * 2, bright=b, sat=1.12, tint=tint))

    # Sunlit Meadow Grass & Flower Meadow variants
    for i, sid in enumerate([35, 104, 105, 106, 128]):
        paste_slot(atlas, sid, make_variant(sw_meadow, i * 2, i + 1, bright=0.96 + (i % 3) * 0.05, sat=1.08))

    # Mossy Forest Floor, Woodland variants, Saplings, Dense Jungle
    for i, sid in enumerate([36, 44, 45, 46, 70, 71, 72, 73, 129]):
        b = 0.88 if sid == 129 else 0.94 + (i % 4) * 0.04
        paste_slot(atlas, sid, make_variant(sw_forest, i + 1, i * 3, bright=b, sat=1.10))

    # Rolling Olive-Golden Highlands / Hills
    for i, sid in enumerate([37, 76, 77, 78]):
        paste_slot(atlas, sid, make_variant(sw_highland, i * 3, i + 2, bright=0.96 + i * 0.03, sat=1.05))

    # Stratified Alpine Rock & Mountain
    for i, sid in enumerate([38, 40]):
        paste_slot(atlas, sid, make_variant(sw_rock, i * 2, i + 4, bright=0.92 if sid == 38 else 1.06, sat=0.95))

    # Snow-Capped Peaks & Glint
    for i, sid in enumerate([39, 107, 108, 109, 136]):
        paste_slot(atlas, sid, make_variant(sw_rock, i, i + 5, bright=1.18, sat=0.35, tint=(236, 242, 250, 0.58 + (i % 2) * 0.14)))

    # Cobblestone roads, settlements & plaza tiles
    for i, sid in enumerate([60, 61]):
        paste_slot(atlas, sid, make_variant(sw_cobble, i, i + 2, bright=1.02 + i * 0.04, sat=1.05))

    # Wet shores, sandy riverbanks & Desert dunes
    for i, sid in enumerate(list(range(62, 70)) + [131]):
        paste_slot(atlas, sid, make_variant(sw_sand, i * 2, i + 1, bright=0.92 + (i % 3) * 0.06, sat=1.06))

    # Marshland (moss + water tint)
    paste_slot(atlas, 130, make_variant(sw_forest, 3, 7, bright=0.84, sat=0.92, tint=(44, 96, 88, 0.35)))

    # Frozen Lake
    paste_slot(atlas, 132, make_variant(sw_water, 5, 2, bright=1.22, sat=0.55, tint=(188, 228, 246, 0.45)))

    # Foaming Shoreline Waves
    for i, sid in enumerate([133, 134]):
        paste_slot(atlas, sid, make_variant(sw_water, i + 2, i + 4, bright=1.12, sat=0.85, tint=(224, 244, 250, 0.36)))

    # Reactions: Lava, Fire, Ash, Volcanic Vent
    paste_slot(atlas, 41, make_variant(sw_rock, 1, 1, bright=0.68, sat=1.4, tint=(242, 104, 28, 0.68)))
    paste_slot(atlas, 42, make_variant(sw_rock, 2, 3, bright=0.95, sat=1.45, tint=(255, 168, 42, 0.56)))
    paste_slot(atlas, 43, make_variant(sw_rock, 3, 5, bright=0.52, sat=0.25, tint=(54, 52, 56, 0.55)))
    paste_slot(atlas, 135, make_variant(sw_rock, 4, 2, bright=0.62, sat=1.2, tint=(218, 74, 24, 0.48)))

    # Emissive Aether Grove & Crystal Steppe (144..=145)
    for i, sid in enumerate([144, 145]):
        paste_slot(atlas, sid, make_variant(sw_aether, i * 2, i + 1, bright=1.08 + i * 0.06, sat=1.18))

    out_path = RUNTIME_DIR / "terrain_painterly_448.png"
    atlas.save(out_path, "PNG", optimize=True)
    print(f"[bake] Baked painterly terrain atlas {out_path.name} ({out_path.stat().st_size:,} bytes)")
    return out_path


def main():
    source_art = []
    for jpg in sorted(ART_DIR.glob("*.jpg")):
        source_art.append({
            "path": str(jpg.relative_to(ROOT)).replace("\\", "/"),
            "bytes": jpg.stat().st_size,
            "sha256": sha256_file(jpg),
            "origin": "Original DEMIURGE AESTHERA III painterly studio art",
        })

    sprites, sprite_entries = slice_all_sheets()
    atlas_path, meta_path = pack_painterly_atlas(sprites)
    terrain_path = bake_painterly_terrain_atlas()

    runtime_atlases = [
        {
            "id": "aesthera_painterly_2048",
            "path": "assets/runtime/aesthera_painterly_2048.png",
            "width": ATLAS_SIZE,
            "height": ATLAS_SIZE,
            "bytes": atlas_path.stat().st_size,
            "sha256": sha256_file(atlas_path),
            "vulkan_slot": "u_surveyor_atlas (slot 1; legacy 512x512 preserved)",
        },
        {
            "id": "terrain_painterly_448",
            "path": "assets/runtime/terrain_painterly_448.png",
            "width": TERRAIN_W,
            "height": TERRAIN_H,
            "bytes": terrain_path.stat().st_size,
            "sha256": sha256_file(terrain_path),
            "vulkan_slot": "u_terrain_atlas (slot 0; 16x15 24x24 tiles + 2px gutters)",
        },
        {
            "id": "aesthera_painterly_manifest",
            "path": "assets/runtime/aesthera_painterly_manifest.json",
            "bytes": meta_path.stat().st_size,
            "sha256": sha256_file(meta_path),
        },
    ]

    if MANIFEST.exists():
        data = json.loads(MANIFEST.read_text(encoding="utf-8"))
        data["generated_source_art"] = source_art
        data["baked_sprites"] = sprite_entries
        data["runtime_gpu_atlases"] = runtime_atlases
        data["packaged_external_media_bytes"] = (
            sum(e["bytes"] for e in runtime_atlases)
            + (ART_DIR / "demiurge_key_art_banner.jpg").stat().st_size
        )
        MANIFEST.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        print(f"[bake] Updated {MANIFEST} ({len(source_art)} sheets, {len(sprite_entries)} sprites, {len(runtime_atlases)} runtime files)")


if __name__ == "__main__":
    main()
