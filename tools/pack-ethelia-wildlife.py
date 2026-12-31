"""Combine Ethelia wildlife with build 49's exact, unchanged painterly pixels."""
import argparse
import hashlib
import io
import json
import subprocess
from pathlib import Path
from PIL import Image

BASE = "fd502e37ed64e7a632275e8590470b0fb4c1a519"
ENGINE = "e35589df9d6f43b42ec987c7b088bde65bf0afd4"
ATLAS = "assets/runtime/aesthera_painterly_2048.png"
MANIFEST = "assets/runtime/aesthera_painterly_manifest.json"
GENERATED = "crates/lumen_host/src/ethelia_atlas_frames.rs"
SLOTS = (("aether_wisp", 1280, 1792), ("canopy_stag", 1640, 1792))

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bake_dir", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    def original(path):
        return subprocess.check_output(["git", "show", f"{BASE}:{path}"], cwd=root)
    atlas = Image.open(io.BytesIO(original(ATLAS))).convert("RGBA")
    manifest = json.loads(original(MANIFEST))
    creatures = {}
    code = ["// Generated from Ethelia mobile manifests by tools/pack-ethelia-wildlife.py."]
    for name, x, y in SLOTS:
        source = args.bake_dir / name
        package = json.loads((source / "package_manifest.json").read_bytes())
        m = package["atlas_manifest"]
        if (package["schema"] != "ethelia.creature_package.v1"
                or package["generator"] != "ethelia-0.8.0" or m["origin"] != "top_left"
                or m["alpha_mode"] != "straight" or m["gutter_px"] != 2):
            raise ValueError(f"incompatible creature manifest: {name}")
        sheet = Image.open(source / "atlas.png").convert("RGBA")
        if sheet.size != (352,132):
            raise ValueError(f"incompatible creature sheet: {name}")
        clip_data = {}
        for row, clip in enumerate(("idle", "walk")):
            sequence = sorted((f for f in m["frames"] if f["clip"] == clip),
                              key=lambda f: f["frame_index"])
            if len(sequence) != 8:
                raise ValueError(f"incompatible {clip} sequence: {name}")
            data = []
            code.append(f"pub(super) const {name.upper()}_{clip.upper()}: [Frame; 8] = [")
            for i, f in enumerate(sequence):
                sx, sy, w, h = f["rect"]
                if (sx, sy, w, h) != (44*i+2, 44*row+2, 40, 40) or f["facing"] != "east":
                    raise ValueError(f"bad frame {f['name']}")
                px, py = f["pivot_px"]
                if not (0.0 < px < 40 and 0.0 < py < 40):
                    raise ValueError(f"bad frame pivot {f['name']}")
                if not sheet.crop((sx, sy, sx+40, sy+40)).getbbox():
                    raise ValueError(f"empty frame {f['name']}")
                ax, ay = x+sx, y+sy
                data.append(dict(rect=[ax, ay, 40, 40], pivot_px=[px,py], duration_ms=f["duration_ms"]))
                code.append(f"    Frame::new({ax}.0, {ay}.0, {px:.2f}, {py:.2f}),")
            code.append("];")
            clip_data[clip] = data
        box = (x,y,x+352,y+88)
        if atlas.crop(box).getbbox() is not None:
            raise ValueError(f"would overwrite existing pixels at {box}")
        atlas.paste(sheet.crop((0,0,352,88)), (x,y))
        creatures[name] = dict(
            generator=package["generator"], species_code=package["species_code"],
            bauplan=package["bauplan"], source_manifest_sha256=package["manifest_sha256"],
            source_atlas_sha256=hashlib.sha256((source / "atlas.png").read_bytes()).hexdigest(),
            frames=clip_data,
        )
    manifest["ethelia_animation_sets"] = creatures
    buf = io.BytesIO()
    atlas.save(buf, format="PNG", compress_level=9)
    payloads = {ATLAS: buf.getvalue(), MANIFEST: (json.dumps(manifest, indent=2) + "\n").encode()}
    ledger = json.loads(original("assets/manifest.json"))
    ledger["engine_baseline"].update(release="v0.8.0 ETHELIA", commit=ENGINE)
    for row in ledger["runtime_gpu_atlases"]:
        if row["path"] in payloads:
            data = payloads[row["path"]]
            row.update(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    for path, data in payloads.items():
        (root / path).write_bytes(data)
    (root / "assets/manifest.json").write_bytes((json.dumps(ledger, indent=2, ensure_ascii=False) + "\n").encode())
    (root / GENERATED).write_bytes(("\n".join(code) + "\n").encode())

if __name__ == "__main__":
    main()
