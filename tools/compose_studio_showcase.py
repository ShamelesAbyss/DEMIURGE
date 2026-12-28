#!/usr/bin/env python3
"""AESTHERA III Painterly Living-World Diorama Showcase Compositor.

Composes 5 studio-grade preview galleries strictly from DEMIURGE's original
baked painterly art (assets/art/demiurge_painterly_ground_sheet.jpg + 32
isolated sprites in assets/art/sprites/*.png).

NOTE: Outputs are explicitly CPU-composited showcase previews using the exact
same sprites baked into assets/runtime/aesthera_painterly_2048.png — NOT
on-device Pixel 10 Pro Fold Vulkan screenshots.
"""
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ART_DIR = ROOT / "assets" / "art"
SPRITE_DIR = ART_DIR / "sprites"
RUNTIME_DIR = ROOT / "assets" / "runtime"
OUT_DIR = ROOT / "docs" / "media" / "apotheosis"

W, H = 1920, 1080


def load_font(size: int, bold: bool = True):
    candidates = [
        "C:/Windows/Fonts/georgiab.ttf" if bold else "C:/Windows/Fonts/georgia.ttf",
        "C:/Windows/Fonts/segoeuib.ttf" if bold else "C:/Windows/Fonts/segoeui.ttf",
        "C:/Windows/Fonts/arialbd.ttf" if bold else "C:/Windows/Fonts/arial.ttf",
    ]
    for path in candidates:
        if Path(path).exists():
            try:
                return ImageFont.truetype(path, size)
            except OSError:
                pass
    return ImageFont.load_default()


def smooth_noise(h: int, w: int, grid_y: int, grid_x: int, seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    coarse = rng.random((grid_y, grid_x), dtype=np.float32)
    img = Image.fromarray((coarse * 255.0).astype(np.uint8), mode="L")
    img = img.resize((w, h), Image.Resampling.BICUBIC)
    return np.array(img, dtype=np.float32) / 255.0


def fbm(h: int, w: int, seed: int = 42) -> np.ndarray:
    n = (
        0.50 * smooth_noise(h, w, 6, 10, seed)
        + 0.28 * smooth_noise(h, w, 12, 20, seed + 11)
        + 0.14 * smooth_noise(h, w, 24, 42, seed + 29)
        + 0.08 * smooth_noise(h, w, 48, 84, seed + 53)
    )
    return np.clip(n, 0.0, 1.0)


def mirrored_tile(swatch: Image.Image, target_w: int, target_h: int, tile_size: int) -> np.ndarray:
    """Create a seam-free mirrored-tile texture covering target_w x target_h."""
    sq = swatch.resize((tile_size, tile_size), Image.Resampling.LANCZOS)
    mx = sq.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    my = sq.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    mxy = mx.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    quad = Image.new("RGB", (tile_size * 2, tile_size * 2))
    quad.paste(sq, (0, 0))
    quad.paste(mx, (tile_size, 0))
    quad.paste(my, (0, tile_size))
    quad.paste(mxy, (tile_size, tile_size))
    qa = np.array(quad, dtype=np.uint8)
    reps_y = (target_h // (tile_size * 2)) + 2
    reps_x = (target_w // (tile_size * 2)) + 2
    tiled = np.tile(qa, (reps_y, reps_x, 1))
    return tiled[:target_h, :target_w].astype(np.float32)


def river1_x(ny: np.ndarray) -> np.ndarray:
    """Main S-curve valley river flowing from NW -> SE confluence -> S edge."""
    return 0.23 + ny * 0.29 + np.sin(ny * 6.2 - 0.35) * 0.068 - np.cos(ny * 3.1) * 0.025


def river2_x(ny: np.ndarray) -> np.ndarray:
    """Alpine waterfall tributary joining main river around y=0.66."""
    return 0.80 - ny * 0.44 + np.sin(ny * 7.4 + 0.9) * 0.045


def river3_y(nx: np.ndarray) -> np.ndarray:
    """Western winding creek merging into the main river around x=0.44, y=0.73."""
    return 0.56 + nx * 0.40 + np.sin(nx * 10.5) * 0.036


def synthesize_painterly_terrain() -> tuple[Image.Image, dict[str, np.ndarray]]:
    sheet = Image.open(ART_DIR / "demiurge_painterly_ground_sheet.jpg").convert("RGB")
    sw, sh = sheet.size
    cw, ch = sw // 4, sh // 2

    def swatch(col: int, row: int) -> Image.Image:
        inset = 12
        return sheet.crop((col * cw + inset, row * ch + inset, (col + 1) * cw - inset, (row + 1) * ch - inset))

    tex_meadow = mirrored_tile(swatch(0, 0), W, H, 280)
    tex_highland = mirrored_tile(swatch(1, 0), W, H, 290)
    tex_rock = mirrored_tile(swatch(2, 0), W, H, 270)
    tex_water = mirrored_tile(swatch(3, 0), W, H, 280)
    tex_cobble = mirrored_tile(swatch(0, 1), W, H, 165)
    tex_forest = mirrored_tile(swatch(1, 1), W, H, 260)
    tex_sand = mirrored_tile(swatch(2, 1), W, H, 230)
    tex_aether = mirrored_tile(swatch(3, 1), W, H, 250)

    # Rich sunlit color balance so the valley feels luminous & warm
    tex_meadow = tex_meadow * np.array([1.05, 1.07, 0.92], dtype=np.float32)
    tex_highland = tex_highland * np.array([1.04, 1.01, 0.90], dtype=np.float32)
    tex_water = tex_water * np.array([0.86, 1.04, 1.15], dtype=np.float32)

    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    nx = xx / float(W)
    ny = yy / float(H)
    aspect = float(W) / float(H)

    n_macro = fbm(H, W, 17)
    n_detail = fbm(H, W, 91)
    n_micro = smooth_noise(H, W, 42, 74, 211)

    # Base sunlit emerald valley + warm olive highland patches
    hl_mask = np.clip((n_macro - 0.36) * 2.2, 0.0, 1.0)
    ground = tex_meadow * (1.0 - hl_mask[..., None]) + tex_highland * hl_mask[..., None]

    # Deep mossy forest underbrush around left, upper-mid, and southern edges
    forest_zone = (
        np.exp(-(((nx - 0.06) / 0.14) ** 2 + ((ny - 0.42) / 0.24) ** 2))
        + np.exp(-(((nx - 0.34) / 0.13) ** 2 + ((ny - 0.10) / 0.12) ** 2))
        + np.exp(-(((nx - 0.56) / 0.12) ** 2 + ((ny - 0.94) / 0.13) ** 2))
        + np.exp(-(((nx - 0.72) / 0.12) ** 2 + ((ny - 0.48) / 0.12) ** 2))
    )
    forest_mask = np.clip((forest_zone * 1.1 + (n_detail - 0.45) * 0.65) - 0.28, 0.0, 0.88)
    ground = ground * (1.0 - forest_mask[..., None]) + tex_forest * forest_mask[..., None]

    # Shimmering Aether meadow pocket on the southwestern sanctuary terrace
    aether_zone = np.exp(-(((nx - 0.16) / 0.10) ** 2 + ((ny - 0.82) / 0.11) ** 2))
    aether_mask = np.clip(aether_zone * 1.25 + (n_detail - 0.5) * 0.35 - 0.20, 0.0, 0.92)
    ground = ground * (1.0 - aether_mask[..., None]) + tex_aether * aether_mask[..., None]

    # Upper-right sweeping alpine mountain plateau
    alpine_field = (nx - 0.56) * 1.45 + (0.48 - ny) * 1.38 + (n_macro - 0.5) * 0.32
    alpine_mask = np.clip((alpine_field - 0.22) * 3.8, 0.0, 1.0)
    ground = ground * (1.0 - alpine_mask[..., None]) + tex_rock * alpine_mask[..., None]

    # Subtle snow wash along highest upper-right alpine crest
    snow_mask = np.clip((alpine_field - 0.54) * 3.4 + (n_detail - 0.5) * 0.25, 0.0, 0.88)
    snow_col = np.array([236.0, 241.0, 247.0], dtype=np.float32)
    ground = ground * (1.0 - snow_mask[..., None]) + snow_col * snow_mask[..., None]

    # Soft curving cobblestone road network linking bridges, cottages, market & citadel
    def seg_dist(px, py, x1, y1, x2, y2):
        vx, vy = (x2 - x1) * aspect, (y2 - y1)
        wx, wy = (px - x1) * aspect, (py - y1)
        denom = max(vx * vx + vy * vy, 1e-6)
        t = np.clip((wx * vx + wy * vy) / denom, 0.0, 1.0)
        dx = wx - vx * t
        dy = wy - vy * t
        return np.sqrt(dx * dx + dy * dy)

    road_pts = [
        [(0.06, 0.22), (0.20, 0.29), (0.31, 0.36), (0.41, 0.44), (0.50, 0.52), (0.61, 0.59), (0.76, 0.72), (0.83, 0.78)],
        [(0.18, 0.44), (0.28, 0.49), (0.36, 0.57), (0.42, 0.73), (0.52, 0.80), (0.66, 0.83), (0.82, 0.79)],
        [(0.34, 0.16), (0.39, 0.27), (0.45, 0.39), (0.55, 0.45), (0.64, 0.36)],
        [(0.14, 0.78), (0.28, 0.78), (0.41, 0.74)],
        [(0.61, 0.59), (0.64, 0.72), (0.66, 0.83)],
    ]
    d_road = np.full((H, W), 9.0, dtype=np.float32)
    wob = (n_detail - 0.5) * 0.012
    for poly in road_pts:
        for i in range(len(poly) - 1):
            d_road = np.minimum(d_road, seg_dist(nx + wob, ny + wob * 0.8, *poly[i], *poly[i + 1]))

    road_core = np.clip((0.017 - d_road) * 140.0, 0.0, 1.0)
    road_border = np.clip((0.025 - d_road) * 90.0, 0.0, 1.0) * (1.0 - road_core)
    # Warm sunlit earth border blending into cobbled stone center
    earth_col = np.array([184.0, 158.0, 114.0], dtype=np.float32)
    ground = ground * (1.0 - road_border[..., None] * 0.55) + earth_col * (road_border[..., None] * 0.55)
    cobble_warm = tex_cobble * np.array([1.08, 1.03, 0.94], dtype=np.float32)
    ground = ground * (1.0 - road_core[..., None] * 0.85) + cobble_warm * (road_core[..., None] * 0.85)

    # Twin winding turquoise-to-cobalt rivers + western creek
    wob_r = (n_detail - 0.5) * 0.016
    r1 = np.abs(nx + wob_r - river1_x(ny)) * aspect
    r2_raw = np.abs(nx + wob_r * 0.8 - river2_x(ny)) * aspect
    r2 = np.where(ny <= 0.67, r2_raw, r2_raw + (ny - 0.67) * 2.2)
    r3_raw = np.abs(ny + wob_r * 0.5 - river3_y(nx))
    r3 = np.where(nx <= 0.48, r3_raw, r3_raw + (nx - 0.48) * 1.9)

    # Wide scenic basin confluence near lower-center
    basin = np.sqrt(((nx - 0.46) * aspect) ** 2 + (ny - 0.77) ** 2) - 0.072 + wob_r * 0.6
    d_river = np.minimum(np.minimum(r1, r2), np.minimum(r3 * 1.15, np.maximum(basin, 0.0)))

    # Smooth sandy riverbank edge
    bank_mask = np.clip((0.068 - d_river) * 42.0, 0.0, 1.0)
    water_mask = np.clip((0.049 - d_river) * 85.0, 0.0, 1.0)
    deep_mask = np.clip((0.032 - d_river) * 45.0, 0.0, 1.0)
    foam_mask = np.clip(1.0 - np.abs(d_river - 0.046) * 210.0, 0.0, 1.0) * (0.55 + n_micro * 0.45)

    # Dark recessed north bank lip for true 3/4 diorama elevation depth!
    d_river_north = np.roll(d_river, shift=6, axis=0)
    bank_lip = np.clip((d_river_north - d_river) * 48.0, 0.0, 1.0) * water_mask

    ground = ground * (1.0 - bank_mask[..., None] * 0.72) + tex_sand * (bank_mask[..., None] * 0.72)

    # Water depth gradient: sparkling turquoise shallows -> rich cobalt deep core
    shallow_tint = np.array([62.0, 174.0, 192.0], dtype=np.float32)
    deep_tint = np.array([28.0, 86.0, 146.0], dtype=np.float32)
    water_col = tex_water * 0.65 + (shallow_tint * (1.0 - deep_mask[..., None]) + deep_tint * deep_mask[..., None]) * 0.35
    water_col = water_col * (1.0 - bank_lip[..., None] * 0.38)
    ground = ground * (1.0 - water_mask[..., None]) + water_col * water_mask[..., None]

    # Delicate foaming shoreline highlights
    foam_col = np.array([228.0, 245.0, 250.0], dtype=np.float32)
    ground = ground * (1.0 - foam_mask[..., None] * 0.65) + foam_col * (foam_mask[..., None] * 0.65)

    # Directional upper-left golden hillshade + subtle warm sunlit key gradient
    gy, gx = np.gradient(n_macro * 2.2 + n_detail * 0.8 + alpine_mask * 1.4 - water_mask * 0.9)
    hill = np.clip(1.0 + (-gx * 16.0 - gy * 16.0), 0.80, 1.18)
    sun_wash = np.clip(1.08 - (nx * 0.10 + ny * 0.10), 0.92, 1.09)
    ground = ground * (hill * sun_wash)[..., None]

    # Soft vignette warming edges into deep living-world richness
    vx = (nx - 0.5) * 1.65
    vy = (ny - 0.5) * 1.65
    vig = np.clip(1.0 - (vx * vx + vy * vy) * 0.14, 0.82, 1.0)
    ground = np.clip(ground * vig[..., None], 0.0, 255.0).astype(np.uint8)

    masks = {
        "water_mask": water_mask,
        "aether_mask": aether_mask,
        "alpine_mask": alpine_mask,
    }
    return Image.fromarray(ground, mode="RGB").convert("RGBA"), masks


def load_sprites() -> dict[str, Image.Image]:
    out = {}
    for p in SPRITE_DIR.glob("*.png"):
        out[p.stem] = Image.open(p).convert("RGBA")
    return out


def composite_sprite(
    canvas: Image.Image,
    sprite: Image.Image,
    nx: float,
    ny: float,
    height_px: int,
    flip_x: bool = False,
    shadow_alpha: int = 92,
    angle_deg: float = 0.0,
):
    """Paste a painterly sprite bottom-center anchored at (nx, ny) with soft directional shadow."""
    ratio = height_px / max(sprite.height, 1)
    nw = max(1, int(round(sprite.width * ratio)))
    nh = max(1, int(round(sprite.height * ratio)))
    sp = sprite.resize((nw, nh), Image.Resampling.LANCZOS)
    if flip_x:
        sp = sp.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    if abs(angle_deg) > 0.1:
        sp = sp.rotate(angle_deg, resample=Image.Resampling.BICUBIC, expand=True)
        nw, nh = sp.size

    cx = int(round(nx * W))
    by = int(round(ny * H))

    # Soft cool slate-blue cast shadow projected gently lower-right
    if shadow_alpha > 0:
        sw = max(12, int(nw * 0.78))
        sh = max(8, int(nh * 0.24))
        pad = 18
        sh_img = Image.new("RGBA", (sw + pad * 2, sh + pad * 2), (0, 0, 0, 0))
        sd = ImageDraw.Draw(sh_img)
        sd.ellipse((pad, pad, pad + sw, pad + sh), fill=(18, 28, 38, shadow_alpha))
        sh_img = sh_img.filter(ImageFilter.GaussianBlur(radius=7))
        sx = cx - sh_img.width // 2 + int(nw * 0.09)
        sy = by - sh_img.height // 2 - int(sh * 0.18)
        canvas.alpha_composite(sh_img, dest=(sx, sy))

    dx = cx - nw // 2
    dy = by - nh
    canvas.alpha_composite(sp, dest=(dx, dy))


def build_hero_placements() -> list[tuple]:
    """(sprite_id, nx, ny, height_px, flip_x, shadow_alpha, angle_deg)"""
    items = [
        # --- Upper-Right Alpine Mountain Range & Cliffside Castles ---
        ("snow_peaks", 0.69, 0.23, 250, False, 70, 0.0),
        ("snow_peaks", 0.85, 0.22, 310, True, 75, 0.0),
        ("snow_peaks", 0.96, 0.34, 285, False, 75, 0.0),
        ("snow_peaks", 0.60, 0.17, 185, True, 60, 0.0),
        ("sun_spire_wonder", 0.915, 0.245, 148, False, 70, 0.0),
        ("cliff_waterfall", 0.76, 0.36, 200, False, 80, 0.0),
        ("cliff_castle", 0.66, 0.39, 215, False, 96, 0.0),
        ("cliff_castle", 0.88, 0.44, 190, True, 92, 0.0),
        ("snow_peaks", 0.98, 0.52, 215, True, 65, 0.0),

        # --- Northern & Alpine Conifer Forests ---
        ("alpine_spruce", 0.31, 0.13, 140, False, 85, 0.0),
        ("alpine_spruce", 0.40, 0.14, 150, True, 85, 0.0),
        ("alpine_spruce", 0.52, 0.22, 130, False, 80, 0.0),
        ("alpine_spruce", 0.59, 0.30, 145, True, 85, 0.0),
        ("alpine_spruce", 0.73, 0.45, 140, False, 85, 0.0),
        ("alpine_spruce", 0.81, 0.50, 138, True, 85, 0.0),
        ("alpine_spruce", 0.94, 0.58, 145, False, 85, 0.0),
        ("alpine_spruce", 0.54, 0.94, 160, True, 90, 0.0),
        ("alpine_spruce", 0.62, 0.98, 150, False, 90, 0.0),

        # --- Broadleaf Oak Groves & Weeping Willows ---
        ("oak_grove", 0.06, 0.34, 165, False, 88, 0.0),
        ("oak_grove", 0.11, 0.46, 175, True, 90, 0.0),
        ("oak_grove", 0.04, 0.56, 155, False, 85, 0.0),
        ("oak_grove", 0.18, 0.53, 135, True, 85, 0.0),
        ("oak_grove", 0.36, 0.65, 130, False, 82, 0.0),
        ("oak_grove", 0.63, 0.54, 130, True, 82, 0.0),
        ("oak_grove", 0.06, 0.92, 165, True, 88, 0.0),
        ("river_willow", 0.22, 0.35, 118, False, 76, 0.0),
        ("river_willow", 0.34, 0.72, 112, True, 76, 0.0),
        ("river_willow", 0.57, 0.65, 108, False, 74, 0.0),

        # --- Ancient Marble Ruins, Obelisks & Aether Sanctuary ---
        ("marble_ruins", 0.41, 0.19, 108, False, 82, 0.0),
        ("marble_obelisk", 0.12, 0.23, 105, False, 80, 0.0),
        ("aqueduct", 0.52, 0.32, 116, False, 82, 0.0),
        ("marble_ruins", 0.68, 0.68, 102, True, 80, 0.0),
        ("aether_sanctum", 0.16, 0.81, 148, False, 85, 0.0),
        ("aether_crystal", 0.09, 0.84, 92, False, 72, 0.0),
        ("aether_crystal", 0.23, 0.87, 78, True, 68, 0.0),

        # --- Arched Stone Bridges Spanning the Winding Rivers ---
        ("stone_bridge", 0.255, 0.30, 86, False, 58, -14.0),
        ("stone_bridge", 0.405, 0.46, 94, False, 58, 12.0),
        ("stone_bridge", 0.585, 0.52, 88, True, 56, -10.0),
        ("stone_bridge", 0.335, 0.80, 96, False, 60, 8.0),
        ("stone_bridge", 0.545, 0.825, 98, True, 60, -8.0),

        # --- Rural Settlements, Watermill, Harbor, Market & Blacksmith ---
        ("terracotta_cottage", 0.31, 0.38, 86, False, 78, 0.0),
        ("cobalt_cottage", 0.27, 0.51, 86, True, 78, 0.0),
        ("farmstead", 0.47, 0.40, 106, False, 80, 0.0),
        ("watermill", 0.44, 0.62, 114, False, 82, 0.0),
        ("market_square", 0.61, 0.77, 102, False, 74, 0.0),
        ("harbor_pier", 0.44, 0.74, 102, False, 48, 0.0),
        ("blacksmith", 0.29, 0.64, 92, False, 78, 0.0),
        ("terracotta_cottage", 0.25, 0.94, 88, True, 78, 0.0),
        ("cobalt_cottage", 0.66, 0.91, 90, False, 78, 0.0),
        ("terracotta_cottage", 0.71, 0.58, 82, False, 76, 0.0),

        # --- Grand Lower-Right Walled Citadel & Approach ---
        ("walled_citadel", 0.86, 0.82, 315, False, 108, 0.0),
        ("gatehouse", 0.76, 0.74, 116, False, 86, 0.0),
        ("watchtower", 0.96, 0.73, 128, False, 84, 0.0),
        ("watchtower", 0.79, 0.93, 118, True, 84, 0.0),

        # --- Meadow Wildflower & Boulder Accents ---
        ("meadow_flowers", 0.19, 0.38, 52, False, 32, 0.0),
        ("meadow_flowers", 0.36, 0.53, 48, True, 30, 0.0),
        ("meadow_flowers", 0.55, 0.60, 48, False, 30, 0.0),
        ("meadow_flowers", 0.66, 0.46, 46, True, 28, 0.0),
        ("meadow_flowers", 0.44, 0.93, 54, False, 32, 0.0),
        ("meadow_flowers", 0.74, 0.86, 48, True, 30, 0.0),

        # --- Mythic Titans, Winged Drakes, Wildlife & Villagers ---
        ("stone_colossus", 0.14, 0.29, 98, False, 86, 0.0),
        ("horned_titan", 0.38, 0.91, 106, False, 88, 0.0),
        ("tundra_mammoth", 0.17, 0.47, 94, False, 84, 0.0),
        ("canopy_stag", 0.375, 0.285, 72, False, 66, 0.0),
        ("canopy_stag", 0.54, 0.46, 68, True, 64, 0.0),
        ("dusk_prowler", 0.64, 0.59, 68, True, 66, 0.0),
        ("crimson_drake", 0.78, 0.61, 116, False, 84, 0.0),
        ("sapphire_wyvern", 0.71, 0.86, 110, True, 82, 0.0),
        ("villagers", 0.58, 0.80, 62, False, 52, 0.0),
        ("villagers", 0.31, 0.44, 56, True, 48, 0.0),
    ]
    # Sort strictly by Y baseline for natural 3/4 painter's depth
    items.sort(key=lambda t: t[2])
    return items


def render_base_vista(sprites: dict[str, Image.Image]) -> tuple[Image.Image, dict[str, np.ndarray]]:
    canvas, masks = synthesize_painterly_terrain()
    for sid, nx, ny, hpx, flip, sh_a, ang in build_hero_placements():
        sp = sprites.get(sid)
        if sp is not None:
            composite_sprite(canvas, sp, nx, ny, hpx, flip_x=flip, shadow_alpha=sh_a, angle_deg=ang)
    return canvas, masks


def add_glow(canvas: Image.Image, lights: list[tuple[float, float, int, tuple[int, int, int], float]]):
    """Additive soft radial glow pools (windows, hearth, forge, Aether Sanctum, meteors)."""
    base = np.array(canvas, dtype=np.float32)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    for nx, ny, rad, rgb, strength in lights:
        cx, cy = nx * W, ny * H
        dist2 = (xx - cx) ** 2 + (yy - cy) ** 2
        falloff = np.exp(-dist2 / max(float(rad * rad) * 0.34, 1.0)) * strength
        for c in range(3):
            base[:, :, c] += falloff * rgb[c]
    return Image.fromarray(np.clip(base, 0, 255).astype(np.uint8), mode="RGBA")


def grade_mood(base: Image.Image, mult: tuple[float, float, float], add=(0, 0, 0), sat=1.0, bright=1.0) -> Image.Image:
    arr = np.array(base.convert("RGB"), dtype=np.float32)
    arr[:, :, 0] = arr[:, :, 0] * mult[0] + add[0]
    arr[:, :, 1] = arr[:, :, 1] * mult[1] + add[1]
    arr[:, :, 2] = arr[:, :, 2] * mult[2] + add[2]
    img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode="RGB")
    if abs(sat - 1.0) > 1e-2:
        img = ImageEnhance.Color(img).enhance(sat)
    if abs(bright - 1.0) > 1e-2:
        img = ImageEnhance.Brightness(img).enhance(bright)
    return img.convert("RGBA")


def label_banner(img: Image.Image, text: str, xy=(24, 20), size=26, sub: str | None = None):
    overlay = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(overlay)
    f_main = load_font(size, bold=True)
    f_sub = load_font(max(14, size - 10), bold=False)
    x, y = xy
    bb = d.textbbox((x, y), text, font=f_main)
    bw = bb[2] - bb[0] + 34
    bh = (bb[3] - bb[1]) + (36 if sub else 18)
    if sub:
        sb = d.textbbox((x, y), sub, font=f_sub)
        bw = max(bw, sb[2] - sb[0] + 34)
    d.rounded_rectangle((x - 14, y - 8, x - 14 + bw, y - 8 + bh), radius=10,
                        fill=(14, 20, 28, 198), outline=(228, 188, 108, 220), width=2)
    d.text((x + 3, y), text, font=f_main, fill=(248, 232, 186, 255))
    if sub:
        d.text((x + 3, y + size + 5), sub, font=f_sub, fill=(196, 212, 228, 255))
    return Image.alpha_composite(img, overlay)


def make_before_after(after_hero: Image.Image):
    """Side-by-side: authentic blocky Pantheon 24px terrain vs AESTHERA III painterly diorama."""
    out = Image.new("RGBA", (W, H), (14, 18, 24, 255))
    legacy_path = OUT_DIR / "02_terrain_biomes.png"
    if legacy_path.exists():
        leg = Image.open(legacy_path).convert("RGBA")
        # Crop central region of legacy pixel tile showcase to fill left half
        lw, lh = leg.size
        left = leg.resize((W // 2, H), Image.Resampling.NEAREST)
    else:
        left = after_hero.resize((64, 36), Image.Resampling.NEAREST).resize((W // 2, H), Image.Resampling.NEAREST)

    right = after_hero.crop((W // 4, 0, W * 3 // 4, H))
    out.paste(left, (0, 0))
    out.paste(right, (W // 2, 0))

    d = ImageDraw.Draw(out)
    d.rectangle((W // 2 - 3, 0, W // 2 + 3, H), fill=(232, 194, 108, 255))
    out = label_banner(out, "BEFORE — v0.0.3 / Low-Res Tile Grid", (26, 24), 24,
                       "Blocky 24×24 flat tile cells (CPU preview)")
    out = label_banner(out, "AFTER — AESTHERA III Painterly Diorama", (W // 2 + 28, 24), 24,
                       "32 painted studio sprites + gouache ground atlas (CPU preview)")
    out.save(OUT_DIR / "01_before_pantheon_vs_after_painterly.png", "PNG", optimize=True)


def make_lighting_moods(base: Image.Image):
    qw, qh = W // 2, H // 2
    warm_lights = [
        (0.86, 0.78, 130, (255, 196, 98), 0.55),   # citadel
        (0.76, 0.72, 65, (255, 180, 78), 0.48),    # gatehouse
        (0.66, 0.35, 85, (255, 192, 92), 0.48),    # cliff castle
        (0.29, 0.62, 60, (255, 146, 54), 0.55),    # blacksmith forge
        (0.31, 0.36, 48, (255, 194, 96), 0.45),    # cottage
        (0.47, 0.38, 52, (255, 190, 92), 0.42),    # farmstead
        (0.61, 0.76, 65, (255, 188, 96), 0.42),    # market
        (0.16, 0.79, 105, (64, 246, 238), 0.56),   # aether sanctum
        (0.09, 0.83, 60, (64, 244, 232), 0.48),    # crystal spire
        (0.93, 0.14, 70, (255, 224, 128), 0.42),   # sun spire
    ]
    dawn = grade_mood(base, (1.06, 0.94, 0.96), (14, 4, 16), sat=1.08, bright=1.02)
    dawn = add_glow(dawn, [(0.08, 0.12, 420, (255, 198, 132), 0.25), (0.16, 0.79, 95, (72, 236, 228), 0.24)])

    noon = grade_mood(base, (1.02, 1.01, 0.98), (0, 0, 0), sat=1.06, bright=1.04)

    sunset = grade_mood(base, (1.18, 0.86, 0.64), (16, 2, -6), sat=1.18, bright=0.96)
    sunset = add_glow(sunset, warm_lights)

    night = grade_mood(base, (0.34, 0.42, 0.68), (0, 4, 20), sat=0.92, bright=0.88)
    night = add_glow(night, [(x, y, int(r * 1.15), c, s * 1.35) for x, y, r, c, s in warm_lights])

    quad = Image.new("RGBA", (W, H), (10, 14, 20, 255))
    panels = [
        (dawn, (0, 0), "DAWN — Rose Mist & Cool Shadows"),
        (noon, (qw, 0), "SUNLIT NOON — Canonical AESTHERA Palette"),
        (sunset, (0, qh), "GOLDEN SUNSET — Amber Key Light & Hearths"),
        (night, (qw, qh), "STARRY NIGHT — Citadel Lanterns & Aether Glow"),
    ]
    for img, pos, title in panels:
        small = img.resize((qw, qh), Image.Resampling.LANCZOS)
        small = label_banner(small, title, (18, 16), 20)
        quad.paste(small, pos)
    d = ImageDraw.Draw(quad)
    d.line((qw, 0, qw, H), fill=(232, 194, 108, 220), width=3)
    d.line((0, qh, W, qh), fill=(232, 194, 108, 220), width=3)
    quad.save(OUT_DIR / "02_painterly_lighting_moods.png", "PNG", optimize=True)


def make_powers_and_weather(base: Image.Image):
    qw, qh = W // 2, H // 2
    rng = np.random.default_rng(2026)

    # 1. Meteor Cataclysm (clean separate RGBA overlay for proper alpha compositing)
    meteor = grade_mood(base, (0.98, 0.78, 0.66), (18, 0, -4), sat=1.18, bright=0.92)
    meteor = add_glow(meteor, [
        (0.49, 0.56, 220, (255, 118, 32), 0.72),
        (0.49, 0.56, 105, (255, 228, 148), 0.78),
        (0.36, 0.36, 125, (255, 142, 48), 0.38),
    ])
    mo = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    md = ImageDraw.Draw(mo)
    md.line((420, 80, 940, 605), fill=(255, 152, 54, 110), width=26)
    md.line((420, 80, 940, 605), fill=(255, 206, 118, 215), width=11)
    md.line((420, 80, 940, 605), fill=(255, 250, 228, 255), width=4)
    for _ in range(180):
        ex = int(rng.integers(200, W - 200))
        ey = int(rng.integers(100, H - 80))
        r = int(rng.integers(2, 6))
        md.ellipse((ex - r, ey - r, ex + r, ey + r), fill=(255, int(rng.integers(140, 226)), 64, 210))
    meteor = Image.alpha_composite(meteor, mo)

    # 2. Aegis Golden Blessing Dome over the Citadel (translucent glass-like shield!)
    blessing = grade_mood(base, (1.06, 1.04, 0.94), (6, 4, 0), sat=1.12, bright=1.06)
    blessing = add_glow(blessing, [(0.86, 0.72, 290, (255, 224, 122), 0.44), (0.86, 0.72, 130, (255, 246, 198), 0.28)])
    bo = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    bd = ImageDraw.Draw(bo)
    cx, cy = int(0.86 * W), int(0.73 * H)
    bd.ellipse((cx - 256, cy - 224, cx + 256, cy + 204), fill=(255, 224, 128, 36), outline=(255, 232, 152, 225), width=6)
    bd.ellipse((cx - 242, cy - 210, cx + 242, cy + 190), outline=(255, 250, 220, 145), width=3)
    bd.arc((cx - 224, cy - 192, cx + 224, cy + 172), start=205, end=310, fill=(255, 252, 232, 185), width=5)
    blessing = Image.alpha_composite(blessing, bo)

    # 3. Tempest Rain & Lightning Strike (clean separate RGBA overlay)
    storm = grade_mood(base, (0.58, 0.68, 0.80), (0, 6, 18), sat=0.84, bright=0.88)
    storm = add_glow(storm, [(0.62, 0.36, 260, (192, 228, 255), 0.50), (0.62, 0.36, 95, (245, 252, 255), 0.62)])
    so = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sd = ImageDraw.Draw(so)
    bolt = [(1260, 0), (1210, 120), (1248, 175), (1182, 315), (1212, 360), (1168, 430)]
    sd.line(bolt, fill=(116, 192, 255, 115), width=22)
    sd.line(bolt, fill=(168, 220, 255, 185), width=11)
    sd.line(bolt, fill=(248, 252, 255, 255), width=4)
    for _ in range(360):
        rx = int(rng.integers(0, W))
        ry = int(rng.integers(0, H))
        sd.line((rx, ry, rx - 14, ry + 48), fill=(198, 226, 248, 118), width=2)
    storm = Image.alpha_composite(storm, so)

    # 4. Astral Eclipse & Awakening Aether Sanctum
    eclipse = grade_mood(base, (0.48, 0.34, 0.62), (18, 4, 24), sat=1.12, bright=0.88)
    eclipse = add_glow(eclipse, [
        (0.16, 0.79, 210, (62, 248, 240), 0.78),
        (0.09, 0.84, 120, (74, 232, 255), 0.60),
        (0.23, 0.87, 105, (92, 248, 224), 0.56),
        (0.915, 0.16, 130, (196, 132, 255), 0.52),
    ])

    quad = Image.new("RGBA", (W, H), (10, 14, 20, 255))
    panels = [
        (meteor, (0, 0), "METEOR CATACLYSM — Impact Glow & Embers"),
        (blessing, (qw, 0), "DIVINE AEGIS — Golden Citadel Sanctuary Dome"),
        (storm, (0, qh), "TEMPEST STORM — Driving Rain & Lightning Flash"),
        (eclipse, (qw, qh), "ASTRAL ECLIPSE — Awakening Aether Shrines"),
    ]
    for img, pos, title in panels:
        small = img.resize((qw, qh), Image.Resampling.LANCZOS)
        small = label_banner(small, title, (18, 16), 20)
        quad.paste(small, pos)
    d = ImageDraw.Draw(quad)
    d.line((qw, 0, qw, H), fill=(232, 194, 108, 220), width=3)
    d.line((0, qh, W, qh), fill=(232, 194, 108, 220), width=3)
    quad.save(OUT_DIR / "03_painterly_powers_and_weather.png", "PNG", optimize=True)


def make_atlas_preview():
    atlas = Image.open(RUNTIME_DIR / "aesthera_painterly_2048.png").convert("RGBA")
    bg = Image.new("RGBA", (1600, 1600), (24, 32, 42, 255))
    scaled = atlas.resize((1600, 1600), Image.Resampling.LANCZOS)
    bg.alpha_composite(scaled)
    d = ImageDraw.Draw(bg, "RGBA")
    # Highlight reserved legacy 512x512 quadrant (400x400 after scaling)
    d.rectangle((4, 4, 396, 396), outline=(228, 188, 108, 210), width=3)
    f = load_font(22, bold=True)
    d.text((28, 170), "RESERVED 512×512\nLegacy Hearthwatch\nQuadrant Preserved", font=f, fill=(228, 198, 128, 240))
    bg = label_banner(bg, "assets/runtime/aesthera_painterly_2048.png", (848, 1468), 22,
                        "Actual packaged 2048×2048 GPU runtime atlas — 32 painterly HD sprites")
    bg.save(OUT_DIR / "04_painterly_atlas_2048_preview.png", "PNG", optimize=True)


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    sprites = load_sprites()
    print(f"[showcase] Loaded {len(sprites)} transparent painterly sprites")
    base, _masks = render_base_vista(sprites)

    hero_labeled = label_banner(
        base,
        "DEMIURGE — AESTHERA III Living World Diorama",
        (28, 22),
        28,
        "CPU-composited studio preview from 32 baked sprites + 8 gouache terrain swatches (on-device Fold Vulkan UNMEASURED)",
    )
    hero_labeled.save(OUT_DIR / "00_demiurge_painterly_hero_vista.png", "PNG", optimize=True)
    # Also update legacy showcase pointer image so older references shine immediately
    base.save(OUT_DIR / "00_demiurge_diorama_studio_showcase.png", "PNG", optimize=True)
    make_before_after(base)
    make_lighting_moods(base)
    make_powers_and_weather(base)
    make_atlas_preview()
    print("[showcase] Generated all 5 painterly gallery showcases in docs/media/apotheosis/")


if __name__ == "__main__":
    main()
