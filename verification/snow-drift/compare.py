"""Reconstruct the native terrain packet without shader or camera effects."""
from pathlib import Path
import sys
from PIL import Image, ImageDraw

src = Path(sys.argv[1])
atlas = Image.frombytes('RGBA', (448, 420), (src / 'atlas.rgba').read_bytes())
rows = [[int(x) for x in row.split()] for row in (src / 'native-view-ids.txt').read_text().splitlines()]
assert len(rows) == 8 and all(len(row) == 12 for row in rows)
variants = {107, 108, 109}
assert variants <= {v for row in rows for v in row}

panels = []
for before in (True, False):
    panel = Image.new('RGB', (288, 192))
    for y, line in enumerate(rows):
        for x, tile in enumerate(line):
            if before and tile in variants:
                tile = 39
            a, b = tile % 16 * 28 + 2, tile // 16 * 28 + 2
            panel.paste(atlas.crop((a, b, a + 24, b + 24)), (24*x, 24*y))
    panels.append(panel)
canvas = Image.new('RGB', (592, 237), '#172531')
draw = ImageDraw.Draw(canvas)
for i, (text, panel) in enumerate(zip(('Single repeating base', 'World-seeded wind drifts and slate'), panels)):
    pos = 4 + i * 296
    draw.text((pos, 6), text, fill='#e4eef1')
    canvas.paste(panel, (pos, 25))
draw.text((4, 221), 'Native Rust atlas + terrain packet replay; not an Android screenshot', fill='#c4d4dc')
canvas.save(sys.argv[2])
