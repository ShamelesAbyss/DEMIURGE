"""Pack the DEMIURGE aquatic bakes; no previous pixels or loader contracts change.

Run cargo run --release --locked -p demiurge-prometheus-forge --bin bake-ethelia-aquatic -- BAKE_DIR
then python3 tools/pack-ethelia-aquatic.py BAKE_DIR.
"""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ATLAS = "assets/runtime/aesthera_painterly_2048.png"
MANIFEST = "assets/runtime/aesthera_painterly_manifest.json"
LEDGER = "assets/manifest.json"
FRAMES = (("idle", 0), ("walk", 0), ("walk", 2), ("walk", 4), ("walk", 6))
SLOTS = (
    ("shoal_glimmer", "ETH-SP-A282D55D", 1024, 1248),
    ("abyss_leviathan", "ETH-SP-C82F41CA", 512, 1788),
)


def grade(frame, species):
    """Keep Ethelia's lighting and articulated silhouette, grade for blue water."""
    palette = {
        "shoal_glimmer": ((12, 35, 46), (72, 209, 169), (245, 255, 175)),
        "abyss_leviathan": ((27, 20, 53), (146, 102, 174), (255, 210, 147)),
    }[species]
    rows = []
    pixels = getattr(frame, "get_flattened_data", frame.getdata)()
    for r, g, b, a in pixels:
        if not a:
            rows.append((0, 0, 0, 0))
            continue
        light = (0.2126*r + 0.7152*g + 0.0722*b) / 255
        # A pale membrane catches light above a more saturated body. Preserve
        # alpha and retain surface features because only the color is remapped.
        low, high, t = (
            (palette[0], palette[1], light / 0.67) if light < 0.67
            else (palette[1], palette[2], (light - 0.67) / 0.33)
        )
        rows.append(tuple(round(x + (y - x)*t) for x, y in zip(low, high)) + (a,))
    image = Image.new("RGBA", frame.size)
    image.putdata(rows)
    return image


def previous_rects(manifest):
    """Reject invisible-but-addressable space inside previously authored UVs."""
    x, y, w, h = manifest["legacy_reserved_quadrant"]
    yield (x, y, x+w, y+h)
    for rect in manifest["sprites"].values():
        x, y, w, h = [rect[k] for k in ("px", "py", "pw", "ph")]
        yield (x-4, y-4, x+w+4, y+h+4)
    for field in ("ethelia_animation_sets", "living_kingdoms_sprite_sets"):
        for info in manifest.get(field, {}).values():
            frames = info["frames"]
            if isinstance(frames, dict):
                frames = [frame for clip in frames.values() for frame in clip]
            for frame in frames:
                x, y, w, h = frame["rect"]
                yield (x-2, y-2, x+w+2, y+h+2)


def overlaps(a, b):
    return a[0] < b[2] and a[2] > b[0] and a[1] < b[3] and a[3] > b[1]


def bake(source):
    atlas = Image.open(ROOT / ATLAS).convert("RGBA")
    if atlas.size != (2048, 2048):
        raise ValueError("unexpected painterly atlas dimensions")
    manifest = json.loads((ROOT / MANIFEST).read_bytes())
    ledger = json.loads((ROOT / LEDGER).read_bytes())
    prior = manifest.get("ethelia_aquatic_sprite_sets")
    protected = list(previous_rects(manifest))
    sets = {}
    for name, code, start, y in SLOTS:
        package = json.loads((source / name / "package_manifest.json").read_bytes())
        metadata = package["atlas_manifest"]
        if (
            package["schema"] != "ethelia.creature_package.v1"
            or package["generator"] != "ethelia-0.8.0" or package["species_code"] != code
            or metadata["origin"] != "top_left" or metadata["alpha_mode"] != "straight"
        ):
            raise ValueError(f"incompatible ETHELIA package for {name}")
        raw = (source / name / "atlas.png").read_bytes()
        digest = sha256(raw).hexdigest()
        if digest != package["files_sha256"]["atlas.png"]:
            raise ValueError(f"ETHELIA atlas does not match its manifest for {name}")
        original = Image.open(io.BytesIO(raw)).convert("RGBA")
        if original.size != (352, 132):
            raise ValueError(f"unexpected ETHELIA mobile atlas dimensions for {name}")
        staged = []
        for i, (clip, index) in enumerate(FRAMES):
            match = [f for f in metadata["frames"] if f["clip"] == clip and f["frame_index"] == index]
            if len(match) != 1:
                raise ValueError(f"source must have one {clip} {index} frame")
            f = match[0]
            sx, sy, w, h = f["rect"]
            if w != 40 or h != 40 or f["facing"] != "east":
                raise ValueError(f"incompatible ETHELIA frame: {f['name']}")
            frame = grade(original.crop((sx, sy, sx+w, sy+h)), name)
            if not frame.getchannel("A").getbbox():
                raise ValueError(f"empty {name} {clip} {index}")
            x = start + 44*i
            box = (x, y, x+44, y+44)
            if any(overlaps(box, prior_box) for prior_box in protected):
                raise ValueError(f"new slot overlaps protected authored area: {box}")
            if prior is None and atlas.crop(box).getbbox(alpha_only=False) is not None:
                raise ValueError(f"slot would overwrite existing pixels: {box}")
            atlas.paste(frame, (x+2, y+2))
            staged.append(dict(name="idle" if not i else f"swim{i-1}", rect=[x+2,y+2,w,h],
                               pivot_px=[20,20], source_clip=clip, source_frame=index))
        sets[name] = dict(generator=package["generator"], species_code=code,
                          source_kinematics=package["locomotion"], bauplan=package["bauplan"],
                          origin="top_left", alpha_mode="straight", guard_px=2,
                          facing="east; mirror about center for west", frames=staged,
                          source_atlas_sha256=digest, source_manifest_sha256=package["manifest_sha256"])
    if prior is not None and prior != sets:
        raise ValueError("allocated ETHELIA aquatic frame metadata changed; review migration")
    manifest["ethelia_aquatic_sprite_sets"] = sets
    buf = io.BytesIO()
    atlas.save(buf, format="PNG", compress_level=9)
    staged = {ATLAS: buf.getvalue(), MANIFEST: (json.dumps(manifest, indent=2)+"\n").encode()}
    for row in ledger["runtime_gpu_atlases"]:
        data = staged.get(row["path"])
        if data is not None:
            row.update(bytes=len(data), sha256=sha256(data).hexdigest())
    for path, data in staged.items():
        (ROOT / path).write_bytes(data)
    (ROOT / LEDGER).write_bytes((json.dumps(ledger, indent=2, ensure_ascii=False)+"\n").encode())
    print("Packed Shoal Glimmer and Abyss Leviathan ETHELIA idle/swim sprites.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bake_dir", type=Path)
    bake(parser.parse_args().bake_dir)
