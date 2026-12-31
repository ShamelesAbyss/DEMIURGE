"""Append original Goblin and Emberkin actors to the Aesthera diorama atlas."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path
from PIL import Image

spec = importlib.util.spec_from_file_location("kingdoms_art", Path(__file__).with_name("pack-living-kingdoms-art.py"))
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
GOBLIN = ((117,139,75),(200,205,123),(50,76,50))
HOOD = ((85,78,120),(154,142,182),(39,40,72))
SATCHEL = ((183,115,45),(250,186,90),(99,53,45))
BRASS = ((165,143,73),(238,223,131),(89,64,48))
EMBER = ((143,74,77),(237,126,96),(70,32,55))
OBSIDIAN = ((81,76,111),(159,150,179),(36,30,56))
ASH = ((139,125,128),(212,193,160),(77,63,92))
COAL = ((62,55,69),(129,115,133),(29,25,46))


def resident(demon, phase):
    p = base.Painter()
    front, fl, back, bl, rise = [
        (0,0,0,0,0),(4,0,-4,0,0),(1,3,-1,0,1),(-4,0,4,0,0),(-1,0,1,3,1)
    ][phase]
    def at(pts):
        return [(x,y+rise) for x,y in pts]
    p.ellipse((17,50,45,54),(23,19,30,84))
    for dx,lift,near in [(back,bl,False),(front,fl,True)]:
        x=(28 if near else 33)+dx
        w=4 if demon else 3
        p.polygon([(29-w,38+rise),(30+w,39+rise),(x+w,47-lift),(x-w,48-lift)],*(COAL if demon else HOOD))
        p.polygon([(x-w,46-lift),(x+w,46-lift),(x+w+3,50-lift),(x+w+2,52-lift),
                   (x-w-1,52-lift)],*(OBSIDIAN if demon else base.LEATHER),width=.75)
    if not demon:
        # Short hood, protruding nose and ear, high golden satchel and green hands.
        p.polygon(at([(22,28),(33,27),(38,32),(34,40),(37,43),(30,44),(26,41),
                      (20,43),(17,41),(20,36),(16,33)]),*HOOD)
        p.polygon(at([(19,33),(24,31),(31,33),(34,38),(32,43),(22,44),(18,41)]),*SATCHEL)
        p.line(at([(19,36),(25,37),(32,36)]),(248,181,91,255),1)
        p.polygon(at([(24,36),(28,36),(28,39),(24,39)]),*BRASS,width=.55)
        p.line(at([(24,28),(29,31),(32,33)]),(227,159,77,255),1.1)
        swing=-front*.45
        p.polygon(at([(31,30),(35,29),(37+swing,35),(39+swing,37),
                      (36+swing,40),(33+swing,39),(32+swing,35),(29,33)]),*GOBLIN,width=.8)
        p.polygon(at([(20,25),(22,19),(27,17),(33,16),(39,20),(40,25),(44,29),
                      (40,30),(39,33),(34,34),(28,31),(23,31)]),*GOBLIN)
        p.polygon(at([(18,23),(19,17),(24,13),(31,12),(38,15),(41,20),(39,24),
                      (35,21),(30,22),(26,25),(22,28),(17,29)]),*HOOD)
        p.polygon(at([(18,25),(25,27),(27,30),(22,30),(18,28)]),*GOBLIN,width=.7)
        p.line(at([(20,21),(22,17),(27,15),(32,15)]),(157,147,184,255),1)
        p.line(at([(37,25),(39,25)]),(40,41,28,255),1.1)
        p.ellipse((22,28.5+rise,23.7,30.5+rise),(246,197,109,255))
    else:
        # Tall horned by design, soot basalt plates and a streaming narrow tail.
        s=front*.35
        p.polygon(at([(24,31),(20,36),(17+s,42),(13+s,43),(11+s,40),(11+s,45),
                      (16+s,48),(22,44),(27,39)]),*EMBER,width=.75)
        p.polygon(at([(20,25),(25,22),(37,23),(44,28),(40,35),(37,39),
                      (38,43),(31,41),(25,44),(22,38),(18,32)]),*OBSIDIAN)
        p.polygon(at([(24,25),(28,24),(33,28),(38,26),(40,30),(37,35),(33,39),
                      (29,35),(27,31),(21,29)]),*EMBER,width=.7)
        p.line(at([(24,27),(28,27),(32,31),(36,29)]),(234,129,98,255),1)
        p.line(at([(31,33),(33,36),(35,32)]),(251,167,94,255),1.15)
        p.polygon(at([(20,24),(24,21),(28,23),(27,26),(23,29),(16,30),(17,26)]),*OBSIDIAN)
        swing=-front*.5
        p.polygon(at([(36,25),(40,24),(44,29),(43+swing,34),(46+swing,39),
                      (42+swing,41),(38+swing,38),(38,33),(34,29)]),*OBSIDIAN)
        p.line(at([(43+swing,36),(44+swing,39),(42+swing,40)]),(225,139,96,255),.9)
        p.polygon(at([(25,14),(29,10),(36,10),(40,13),(41,18),(44,20),
                      (41,22),(40,25),(35,26),(30,24),(26,21)]),*EMBER)
        p.polygon(at([(25,17),(22,14),(20,10),(21,5),(24,9),(27,11),(31,11),(29,15)]),*ASH,width=.8)
        p.polygon(at([(33,12),(36,9),(38,7),(39,5),(41,7),(39,12),(38,15)]),*ASH,width=.8)
        p.line(at([(25,14),(23,11),(22,8)]),(211,178,149,255),.85)
        p.line(at([(37,16),(40,16)]),(255,199,105,255),1.25)
        p.line(at([(38,22),(41,21)]),(73,36,55,255),.85)
    return p.finish()


def bake():
    root = base.ROOT
    image = Image.open(root/base.ATLAS).convert("RGBA")
    if image.size != (2048,2048):
        raise ValueError("unexpected Aesthera atlas dimensions")
    manifest = json.loads((root/base.MANIFEST).read_bytes())
    ledger = json.loads((root/base.LEDGER).read_bytes())
    sets = manifest["living_kingdoms_sprite_sets"]
    for name,y in [("goblin",1920),("demon",1984)]:
        frames = []
        for phase,label in enumerate(("idle","walk0","walk1","walk2","walk3")):
            x = 1728+64*phase
            box = (x,y,x+64,y+64)
            if name not in sets and image.getchannel("A").crop(box).getbbox() is not None:
                raise ValueError(f"occupied atlas allocation {box}")
            fr = resident(name=="demon",phase)
            bounds = fr.getchannel("A").getbbox()
            if not bounds or min(bounds[0],bounds[1],base.SIZE-bounds[2],base.SIZE-bounds[3]) < 1:
                raise ValueError(f"unusable {name}/{label} silhouette: {bounds}")
            image.paste(fr,(x+2,y+2))
            frames.append(dict(name=label,rect=[x+2,y+2,base.SIZE,base.SIZE],pivot_px=list(base.PIVOT)))
        record=dict(facing="east; mirror about pivot for west",origin="top_left",alpha_mode="straight",
                    guard_px=2,provenance=base.PROVENANCE,frames=frames)
        if name in sets and sets[name] != record:
            raise ValueError(f"existing frame metadata differs for {name}; migrate intentionally")
        sets[name] = record
    buf = io.BytesIO()
    image.save(buf,format="PNG",compress_level=9)
    planned={base.ATLAS:buf.getvalue(),base.MANIFEST:(json.dumps(manifest,indent=2)+"\n").encode()}
    for row in ledger["runtime_gpu_atlases"]:
        if row["path"] in planned:
            raw=planned[row["path"]]
            row.update(bytes=len(raw),sha256=hashlib.sha256(raw).hexdigest())
    for name,payload in planned.items():
        (root/name).write_bytes(payload)
    (root/base.LEDGER).write_bytes((json.dumps(ledger,indent=2,ensure_ascii=False)+"\n").encode())
    print("Packed Goblin and Demon/Emberkin sprite sets")


if __name__ == "__main__":
    bake()
