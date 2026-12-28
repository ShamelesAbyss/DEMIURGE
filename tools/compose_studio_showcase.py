#!/usr/bin/env python3
"""Composite DEMIURGE's studio-grade transparent architectural sprites
onto a seamless sunlit valley diorama showcase preview (CPU host preview)."""
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SPRITES = ROOT / "assets" / "art" / "sprites"
OUT = ROOT / "docs" / "media" / "apotheosis" / "00_demiurge_diorama_studio_showcase.png"

W, H = 1280, 720

def smooth_noise(x, y):
    def h(ix, iy):
        n = (ix * 374761393 + iy * 668265263) & 0xFFFFFFFF
        n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
        return ((n ^ (n >> 16)) & 255) / 255.0
    xi, yi = math.floor(x), math.floor(y)
    fx, fy = x - xi, y - yi
    ux, uy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a, b = h(xi, yi), h(xi + 1, yi)
    c, d = h(xi, yi + 1), h(xi + 1, yi + 1)
    return (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uy

def river_center(ny):
    return 0.24 + ny * 0.34 + math.sin(ny * 6.0) * 0.06

def main():
    OUT.parent.mkdir(parents=True, exist_ok=True)
    # Render sunlit emerald-olive valley with winding cobalt-turquoise river
    bg = Image.new("RGBA", (W, H))
    px = bg.load()
    for y in range(H):
        ny = y / H
        rc = river_center(ny)
        for x in range(W):
            nx = x / W
            n = smooth_noise(nx * 5.0, ny * 5.0) * 0.6 + smooth_noise(nx * 14.0, ny * 14.0) * 0.4
            hill = smooth_noise(nx * 7 + 1.1, ny * 7 + 1.8) - smooth_noise(nx * 7 + 1.25, ny * 7 + 1.95)
            shade = max(0.76, min(1.24, 1.0 + hill * 0.9))
            dr = abs(nx - rc)
            # Soft winding valley road curving toward the citadel
            road_y = 0.72 - 0.14 * math.sin(nx * 4.5)
            dw = abs(ny - road_y)
            alpine = max(0.0, min(1.0, (nx - 0.56) * 1.45 + (0.48 - ny) * 1.35))
            if dr < 0.044:
                if dr < 0.020: c = (34, 96, 152)
                elif dr < 0.036: c = (58, 148, 184)
                else: c = (186, 226, 234)
            elif dr < 0.056:
                c = (158, 154, 96)
            elif alpine > 0.72:
                c = (228, 236, 244)
            elif alpine > 0.54:
                c = (130, 126, 118)
            elif dw < 0.016:
                c = (204, 184, 138)
            else:
                c = (int(84 + n * 68), int(124 + n * 56), int(50 + n * 24))
            px[x, y] = (
                int(max(0, min(255, c[0] * shade))),
                int(max(0, min(255, c[1] * shade))),
                int(max(0, min(255, c[2] * shade))),
                255,
            )

    # Paste real sliced studio-grade sprites with Y-sorted painter order & soft shadows
    placements = [
        ("sun_spire_wonder.png", 0.88, 0.28, 220),
        ("cliff_castle.png",     0.72, 0.44, 270),
        ("marble_ruins.png",     0.15, 0.34, 190),
        ("watchtower.png",       0.56, 0.38, 175),
        ("terracotta_cottage.png", 0.20, 0.58, 170),
        ("cobalt_cottage.png",   0.62, 0.60, 180),
        ("stone_bridge.png",     river_center(0.68), 0.72, 210),
        ("terracotta_cottage.png", 0.16, 0.84, 190),
        ("marble_ruins.png",     0.50, 0.88, 185),
        ("walled_citadel.png",   0.82, 0.88, 340),
    ]
    placements.sort(key=lambda t: t[2])
    for fname, nx, ny, sz in placements:
        sp = SPRITES / fname
        if not sp.exists():
            continue
        im = Image.open(sp).convert("RGBA")
        im.thumbnail((sz, sz), Image.Resampling.LANCZOS)
        # Cast lower-right soft shadow
        sh = Image.new("RGBA", im.size, (14, 22, 32, 0))
        alpha = im.split()[3].point(lambda a: int(a * 0.42))
        sh.putalpha(alpha)
        sh = sh.filter(ImageFilter.GaussianBlur(radius=6))
        px_x = int(nx * W - im.width / 2)
        px_y = int(ny * H - im.height)
        bg.alpha_composite(sh, (px_x + 12, px_y + 10))
        bg.alpha_composite(im, (px_x, px_y))

    bg.convert("RGB").save(OUT, "PNG", optimize=True)
    print(f"Wrote studio showcase: {OUT} ({bg.size})")

if __name__ == "__main__":
    main()
