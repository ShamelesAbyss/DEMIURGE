"""Pack two PROMETHEUS Lantern Caps into previously empty AESTHERA atlas slots."""
import argparse
import hashlib
import io
import json
import subprocess
from pathlib import Path
from PIL import Image

BASE = "76e2cad9fa9fc8a8c1469d11d747b3c13ee6fed8"
ATLAS = "assets/runtime/aesthera_painterly_2048.png"
MANIFEST = "assets/runtime/aesthera_painterly_manifest.json"
VARIANTS = (("aether_lantern_young", 1024), ("aether_lantern_mature", 1152))
ENGINE = "6851ad796e3737eb67159230f6e91e65a071a9bf"

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("bake_dir", type=Path)
    args = ap.parse_args()
    root = Path(__file__).resolve().parents[1]
    def original(path):
        return subprocess.check_output(["git", "show", f"{BASE}:{path}"], cwd=root)
    atlas = Image.open(io.BytesIO(original(ATLAS))).convert("RGBA")
    manifest = json.loads(original(MANIFEST))
    for name, x in VARIANTS:
        y = 1792
        box = (x, y, x + 128, y + 128)
        if atlas.crop(box).getbbox() is not None:
            raise ValueError(f"would overwrite existing art at {box}")
        sprite = Image.open(args.bake_dir / f"{name}.png").convert("RGBA")
        if sprite.size != (124, 124) or not sprite.getbbox():
            raise ValueError(f"bad sprite: {name}")
        for dy in range(128):
            for dx in range(128):
                sx = min(123, max(0, dx - 2))
                sy = min(123, max(0, dy - 2))
                atlas.putpixel((x + dx, y + dy), sprite.getpixel((sx, sy)))
        uv = [(x + 2) / 2048, (y + 2) / 2048, (x + 126) / 2048, (y + 126) / 2048]
        manifest["sprites"][name] = dict(
            x=x, y=y, slot=128, px=x + 2, py=y + 2, pw=124,
            ph=124, aspect=1.0, uv=uv,
            generator="EIDOLITH PROMETHEUS FLORA + MORPHOS + ICONOGRAPH",
            spec=json.loads((args.bake_dir / f"{name}.json").read_text(encoding="utf-8")),
        )
    manifest["sprite_count"] = len(manifest["sprites"])
    buf = io.BytesIO()
    atlas.save(buf, format="PNG", compress_level=9)
    payloads = {ATLAS: buf.getvalue(), MANIFEST: (json.dumps(manifest, indent=2) + "\n").encode()}
    p = root / "assets/manifest.json"
    ledger = json.loads(original("assets/manifest.json"))
    ledger["engine_baseline"].update(release="v0.7.0 PROMETHEUS", commit=ENGINE)
    for row in ledger["runtime_gpu_atlases"]:
        if row["path"] in payloads:
            data = payloads[row["path"]]
            row.update(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    for path, data in payloads.items():
        (root / path).write_bytes(data)
    p.write_bytes((json.dumps(ledger, indent=2, ensure_ascii=False) + "\n").encode("utf-8"))

if __name__ == "__main__":
    main()
