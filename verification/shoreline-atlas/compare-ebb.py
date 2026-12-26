"""Compare baseline/current native shoreline atlases against identical real WorldView tiles."""
import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path

from PIL import Image, ImageDraw

def sha(data):
    return hashlib.sha256(data).hexdigest()

def tile(atlas, idx, gutter=0):
    x, y = idx % 16 * 28 + 2, idx // 16 * 28 + 2
    return atlas.crop((x - gutter, y - gutter, x + 24 + gutter, y + 24 + gutter))

def main(before, after, output):
    b, a = [(p / "atlas.rgba").read_bytes() for p in (before, after)]
    ids = (after / "native-view-ids.txt").read_bytes()
    assert ids == (before / "native-view-ids.txt").read_bytes()
    assert (after / "sample.txt").read_bytes() == (before / "sample.txt").read_bytes()
    old, new = [Image.frombytes("RGBA", (448, 420), x) for x in (b, a)]
    changes = []
    for i in range(240):
        s, t = (tile(im, i, 2) for im in (old, new))
        if s.tobytes() != t.tobytes():
            changes.append(i)
            for y in range(28):
                for x in range(28):
                    p = t.getpixel((x, y))
                    assert p[3] == 255
                    assert p == t.getpixel((min(25, max(2, x)), min(25, max(2, y))))
    assert changes == list(range(62, 70))
    rows = [list(map(int, line.split())) for line in ids.decode().splitlines()]
    assert len(rows) == 10 and all(len(row) == 16 for row in rows)
    counts = Counter(i for row in rows for i in row)
    assert counts[33] and sum(counts[i] for i in changes)
    output.mkdir(exist_ok=False)
    img = Image.new("RGB", (816, 388), "#132125")
    draw = ImageDraw.Draw(img)
    draw.text((16, 13), "DEMIURGE / EBB-LINE SEDIMENT", fill="#f3dfb3")
    draw.text((16, 32), "CPU replay of native atlas + WorldView terrain packet. Not Android or Vulkan capture.", fill="#a5bebe")
    for n, (label, atlas) in enumerate((("BEFORE / EXISTING WET SAND", old), ("AFTER / BROKEN SILT RIDGE", new))):
        x0 = 16 + n * 400
        draw.text((x0, 57), label, fill="#f3dfb3")
        for y, row in enumerate(rows):
            for x, i in enumerate(row):
                img.paste(tile(atlas, i), (x0 + x*24, 75 + y*24))
        for k, i in enumerate((62, 63, 64, 65, 66, 67, 68, 69)):
            img.paste(tile(atlas, i).resize((36, 36), Image.Resampling.NEAREST), (x0+k*48, 341))
    draw.text((16, 321), (after/"sample.txt").read_text().strip(), fill="#a5bebe")
    img.save(output/"seeded-ebb-comparison.png")
    (output/"receipt.json").write_text(json.dumps({
        "base": "8748b62e7f76abf9f8c8d2800d8f9cc6acb23eea",
        "before_atlas_sha256": sha(b), "after_atlas_sha256": sha(a),
        "terrain_packet_sha256": sha(ids), "changed_ids": changes,
        "unchanged_slots": 240-len(changes), "gutters_opaque_verified": True, "seeded_counts": counts,
        "scope": "CPU replay of native WorldView terrain packet and world atlas, not a mobile capture",
    }, indent=2, sort_keys=True) + "\n")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("before", "after", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    main(args.before, args.after, args.output)
