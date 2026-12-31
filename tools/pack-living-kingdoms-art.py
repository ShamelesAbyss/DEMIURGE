"""Bake original Living Kingdoms diorama actors into reserved painterly slots.

All geometry, colors and motion are authored here. No image input other than
the existing atlas, whose pre-existing pixels are preserved bit-for-bit.
"""
import hashlib
import io
import json
import math
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ATLAS = "assets/runtime/aesthera_painterly_2048.png"
MANIFEST = "assets/runtime/aesthera_painterly_manifest.json"
LEDGER = "assets/manifest.json"
S, SIZE = 4, 60
PIVOT = (30, 52)
Y = 1920
PROVENANCE = "Original procedural DEMIURGE artwork; polygonal diorama painting and independently drawn gait"


class Painter:
    def __init__(self):
        self.image = Image.new("RGBA", (SIZE*S, SIZE*S))

    def polygon(self, points, base, bright, dark, outline=(26,22,24,255), width=1):
        pts = [(round(x*S), round(y*S)) for x,y in points]
        mask = Image.new("L", self.image.size)
        ImageDraw.Draw(mask).polygon(pts, fill=255)
        xmin,ymin,xmax,ymax = mask.getbbox()
        side = Image.new("RGBA", self.image.size)
        pix = side.load()
        for y in range(ymin,ymax):
            for x in range(xmin,xmax):
                if not mask.getpixel((x,y)):
                    continue
                u = (x-xmin) / max(xmax-xmin,1)
                v = (y-ymin) / max(ymax-ymin,1)
                t = .82 - (.48*u + .56*v)
                n = (((x//S)*17 ^ (y//S)*83) % 13 - 6) * .20
                target = bright if t >= 0 else dark
                strength = abs(t)
                pix[x,y] = tuple(max(0,min(255,round(a+(b-a)*strength+n))) for a,b in zip(base,target)) + (255,)
        self.image.alpha_composite(side)
        if width:
            ImageDraw.Draw(self.image).line(pts + [pts[0]], fill=outline, width=max(1, round(width*S)), joint="curve")

    def ellipse(self, box, fill):
        ImageDraw.Draw(self.image).ellipse(tuple(round(t*S) for t in box), fill=fill)

    def line(self, points, color, width=1):
        ImageDraw.Draw(self.image).line([(round(x*S),round(y*S)) for x,y in points], fill=color, width=max(1,round(width*S)))

    def finish(self):
        return self.image.resize((SIZE,SIZE), Image.Resampling.LANCZOS)


TEAL = ((51,121,113),(152,196,158),(16,38,54))
OCHRE = ((157,102,48),(239,174,84),(76,35,34))
DARK_CLOTH = ((65,57,57),(135,109,91),(30,24,37))
STONE_METAL = ((106,126,136),(211,208,175),(46,49,69))
LEATHER = ((92,61,38),(164,120,68),(35,24,27))
SKIN = ((181,116,72),(251,196,121),(112,55,53))
BEARD = ((123,68,42),(225,151,79),(54,28,31))
STONE = ((102,102,108),(170,172,161),(39,35,61))


def citizen(dwarf, phase=None):
    p = Painter()
    # Rest and a four-pose east-facing cycle. Planted feet stay aligned to
    # the same ground line while the other foot lifts on the passing poses.
    gait = [(0,0,0,0,0),(4,0,-4,0,0),(0,3,0,0,1),(-4,0,4,0,0),(0,0,0,3,1)]
    f,l,b,k,bob = gait[0 if phase is None else phase+1]
    def body(points):
        return [(x,y+bob) for x,y in points]
    stature = 6 if dwarf else 0
    def shifted(points):
        return [(x,y+stature+bob) for x,y in points]
    p.ellipse((16 if dwarf else 19,49.3,44 if dwarf else 41,54),(23,19,30,86))
    for step,lift,front in [(b,k,False),(f,l,True)]:
        px = 28 if front else 32
        ankle = px + step
        p.polygon([(px-3,37+bob),(px+3,38+bob),(ankle+2,47-lift),(ankle-3,49-lift)],*DARK_CLOTH)
        p.polygon([(ankle-3,46-lift),(ankle+2,47-lift),(ankle+6,49-lift),(ankle+6,52-lift),
                   (ankle-4,52-lift)],*LEATHER)
        if front:
            p.line([(ankle-2,48-lift),(ankle+2,48.5-lift)],(174,123,68,255),.7)
    if not dwarf:
        # Woodland cloth has the tall diagonal silhouette and a copper clasp.
        p.polygon(body([(25,23),(29,24),(27,33),(24,34),(22+f*.4,42),(16+f*.4,42),(20,32)]),*TEAL)
        p.polygon(body([(28,22),(35,22),(39,28),(35,40),(23,40),(25,29)]),*TEAL)
        p.polygon(body([(25,34),(37,34),(37,37),(24,37)]),*LEATHER,width=.5)
        p.line(body([(27,25),(35,31)]),(225,171,91,255),1.2)
        p.line(body([(25,38),(35,38)]),(120,179,153,255),.75)
    else:
        # Iron shoulder cap, blockier torso and ochre miner's apron.
        p.polygon(body([(23,26),(36,26),(42,32),(39,44),(19,44),(17,33)]),*STONE_METAL)
        p.polygon(body([(26,31),(34,31),(37,43),(23,43)]),*OCHRE)
        p.polygon(body([(19,36),(40,36),(40,39),(19,39)]),*LEATHER,width=.5)
        p.polygon(body([(29,36),(34,36),(34,39),(29,39)]),*STONE_METAL,width=.5)
        p.line(body([(26,41),(34,41)]),(207,145,63,255),.75)
    # Forearm and clenched hand swing independently of the legs.
    swing = -f*.46
    p.polygon(body([(34,27+stature*.45),(39,28+stature*.45),(40+swing,34),
                    (37+swing,39),(34+swing,37),(35+swing,33)]),*(STONE_METAL if dwarf else TEAL))
    p.polygon(body([(34+swing,37),(38+swing,37),(39+swing,39),(37+swing,41),(34+swing,40)]),*SKIN,width=.75)
    p.polygon(shifted([(25,14),(28,10),(33,9),(37,12),(38,16),(41,18),(38,20),
                       (37,23),(33,24),(27,21)]),*SKIN)
    if dwarf:
        p.polygon(shifted([(24,16),(25,11),(29,8),(34,8),(38,11),(39,15),(34,15),
                           (33,18),(29,18),(29,15)]),*STONE_METAL)
        p.line(shifted([(26,13),(29,10),(34,10)]),(216,212,177,255),1)
        p.polygon(shifted([(31,18),(35,19),(37,18),(39,20),(38,24),(35,27),(32,28),(28,24),(28,20)]),*BEARD)
        p.line(shifted([(31,22),(33,26)]),(218,145,79,255),1)
        p.line(shifted([(34,22),(35,26)]),(172,101,57,255),.85)
    else:
        p.polygon(shifted([(24,18),(24,12),(27,8),(34,7),(39,11),(38,14),(33,12),
                           (31,16),(28,17),(27,21)]),*LEATHER)
        p.line(shifted([(26,12),(30,9),(34,9)]),(184,128,70,255),1)
        p.line(shifted([(25,21),(29,23),(34,23)]),(116,167,141,255),1)
    p.line(shifted([(35,16),(36.5,16.1)]),(35,23,26,255),1.05)
    return p.finish()


def lair():
    p = Painter()
    p.ellipse((3,45,57,56),(24,17,34,116))
    # Sloping obsidian door with a split crown, brighter inner violet,
    # old bones and a pair of ember eyes. The doorway is the focal point.
    p.polygon([(5,46),(11,34),(10,27),(17,16),(24,18),(30,9),(37,15),(45,17),
               (47,29),(54,38),(55,50),(47,53),(12,52)],*STONE)
    p.polygon([(13,48),(17,35),(21,27),(30,21),(39,26),(44,36),(48,49),(38,52),(21,52)],
              (44,25,66),(87,49,116),(16,11,26))
    p.polygon([(19,48),(20,37),(26,28),(31,26),(38,31),(41,40),(42,50)],
              (28,16,44),(67,26,86),(10,7,20),width=0)
    p.polygon([(6,47),(10,36),(14,34),(17,37),(15,45),(17,50),(11,52)],*STONE)
    p.polygon([(42,31),(46,28),(51,33),(55,45),(54,50),(46,51),(45,43)],*STONE)
    p.polygon([(13,31),(15,21),(19,16),(24,18),(25,23),(21,29),(16,33)],*STONE)
    p.polygon([(23,22),(29,12),(33,12),(39,19),(39,25),(34,24),(31,20),(27,25)],*STONE)
    p.line([(14,28),(17,21),(20,20)],(156,169,168,255),1.1)
    p.line([(25,21),(30,15),(33,15)],(176,181,165,255),1)
    p.line([(45,33),(49,35),(53,44)],(139,148,155,255),1)
    p.line([(24,28),(20,36),(19,43)],(151,79,167,255),1)
    p.line([(38,31),(40,38),(40,42)],(123,57,151,255),.7)
    p.ellipse((26,39,28.7,40.5),(247,138,98,255))
    p.ellipse((33,39,35.7,40.5),(247,138,98,255))
    p.line([(16,47),(22,45),(24,46)],(197,173,133,255),1.35)
    p.line([(39,48),(46,46)],(193,167,129,255),1.25)
    p.line([(28,52),(31,50),(35,52)],(133,85,151,255),.85)
    result = Image.new('RGBA', (SIZE, SIZE))
    result.paste(p.finish().resize((54, 54), Image.Resampling.LANCZOS), (3, 5))
    return result


def bake():
    atlas = Image.open(ROOT/ATLAS).convert("RGBA")
    if atlas.size != (2048, 2048):
        raise ValueError("unexpected painterly atlas dimension")
    manifest = json.loads((ROOT/MANIFEST).read_bytes())
    ledger = json.loads((ROOT/LEDGER).read_bytes())
    previous = manifest.get("living_kingdoms_sprite_sets")
    sets = {}
    for name, start in [("human",1024),("dwarf",1344),("monster_lair",1664)]:
        frames = []
        for i, order in enumerate(["idle","walk0","walk1","walk2","walk3"] if name != "monster_lair" else ["idle"]):
            ox = start + i*64
            box = (ox,Y,ox+64,Y+64)
            if previous is None and atlas.getchannel("A").crop(box).getbbox() is not None:
                raise ValueError(f"slot would overwrite pre-existing atlas pixels: {box}")
            frame = lair() if name == "monster_lair" else citizen(name == "dwarf", None if i == 0 else i-1)
            bounds = frame.getchannel("A").getbbox()
            if not bounds or min(bounds[0], bounds[1], SIZE-bounds[2], SIZE-bounds[3]) < 1:
                raise ValueError(f"bad silhouette bounds for {name}: {bounds}")
            atlas.paste(frame, (ox+2,Y+2))
            frames.append(dict(name=order,rect=[ox+2,Y+2,SIZE,SIZE],pivot_px=list(PIVOT)))
        sets[name] = dict(facing="static" if name == "monster_lair" else "east; mirror about pivot for west",
                          origin="top_left",alpha_mode="straight",guard_px=2,provenance=PROVENANCE,frames=frames)
    if previous is not None and previous != sets:
        raise ValueError("reserved sprite metadata has changed; inspect the prior atlas before migration")
    manifest["living_kingdoms_sprite_sets"] = sets
    buf = io.BytesIO()
    atlas.save(buf, format="PNG", compress_level=9)
    staged = {ATLAS:buf.getvalue(), MANIFEST:(json.dumps(manifest,indent=2)+"\n").encode()}
    for row in ledger["runtime_gpu_atlases"]:
        if row["path"] in staged:
            data = staged[row["path"]]
            row.update(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
    for path,data in staged.items():
        (ROOT/path).write_bytes(data)
    (ROOT/LEDGER).write_bytes((json.dumps(ledger,indent=2,ensure_ascii=False)+"\n").encode())
    print("Packed 4 gait frames plus rest for both residents, and a static lair.")


if __name__ == "__main__":
    bake()

