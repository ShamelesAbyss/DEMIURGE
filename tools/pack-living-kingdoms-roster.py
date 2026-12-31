"""Append original Elf and Orc diorama actors to the reserved Aesthera strip."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path

from PIL import Image

path = Path(__file__).with_name("pack-living-kingdoms-art.py")
spec = importlib.util.spec_from_file_location("forge_kingdoms", path)
forge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(forge)
Painter = forge.Painter
LEATHER, SIZE = forge.LEATHER, forge.SIZE
Y = 1984
ELF_GREEN = ((77,116,80),(164,199,113),(25,53,54))
ELF_LEAF = ((146,155,80),(236,225,149),(76,78,49))
ELF_CLOTH = ((49,68,77),(126,157,132),(24,34,53))
ELF_SKIN = ((172,113,102),(241,192,176),(87,53,74))
ORC_SKIN = ((114,131,87),(173,181,127),(57,76,57))
ORC_SLATE = ((79,89,104),(157,164,155),(37,42,57))
ORC_HIDE = ((119,83,77),(189,128,100),(65,42,51))
IVORY = ((190,172,128),(249,232,193),(109,87,73))


def actor(orc, phase):
    p = Painter()
    front, front_lift, back, back_lift, bounce = [
        (0,0,0,0,0),(5,0,-5,0,0),(1,3,-1,0,1),
        (-5,0,5,0,0),(-1,0,1,3,1),
    ][phase]
    def posed(points):
        return [(x,y+bounce) for x,y in points]
    p.ellipse((15 if orc else 20,49.6,46 if orc else 41,54),(23,19,30,85))
    # Asymmetric feet cycle: a reach, rising swing, rearward load, and return.
    for dx,lift,is_front in [(back,back_lift,False),(front,front_lift,True)]:
        x = 28 if is_front else 32
        boot = 5 if orc else 3
        p.polygon([(x-boot,37+bounce),(x+boot,38+bounce),(x+dx+boot,47-lift),(x+dx-boot,48-lift)],
                  *(ORC_HIDE if orc else ELF_CLOTH))
        p.polygon([(x+dx-boot,45-lift),(x+dx+boot,46-lift),(x+dx+boot+3,49-lift),
                   (x+dx+boot+3,52-lift),(x+dx-boot-1,52-lift)],*LEATHER,width=.8)
        p.line([(x+dx-boot+1,48-lift),(x+dx+boot,48-lift)],
               (163,120,87,255) if orc else (140,151,93,255),.7)
    if orc:
        # Ragged oxblood hide and one broad layered slate pauldron.
        p.polygon(posed([(18,25),(38,25),(44,31),(40,39),(42,44),(34,42),(31,45),
                         (25,43),(18,44),(15,32)]),*ORC_HIDE)
        p.polygon(posed([(18,25),(26,21),(35,24),(36,29),(32,34),(20,34),(14,30)]),*ORC_SLATE)
        p.line(posed([(17,28),(23,25),(33,27)]),(169,171,153,255),1.05)
        p.line(posed([(19,31),(25,28),(33,30)]),(113,127,133,255),1)
        p.polygon(posed([(18,36),(42,35),(41,39),(19,40)]),*LEATHER,width=.8)
        p.polygon(posed([(30,35),(35,35),(35,39),(29,39)]),*IVORY,width=.75)
        sway = round(-front*.55)
        p.polygon(posed([(36,27),(42,27),(45+sway,34),(45+sway,38),(42+sway,42),
                         (37+sway,40),(38+sway,35),(34,32)]),*ORC_SKIN)
        p.polygon(posed([(38+sway,35),(46+sway,34),(46+sway,38),(38+sway,39)]),*ORC_SLATE,width=.7)
        p.polygon(posed([(25,15),(28,11),(36,10),(40,13),(42,18),(45,19),
                         (44,24),(39,26),(31,24),(28,21),(25,21)]),*ORC_SKIN)
        p.polygon(posed([(26,14),(28,10),(33,8),(38,9),(40,12),(35,13),(30,16),(29,20),(25,18)]),
                  *ORC_SLATE)
        p.line(posed([(36,16),(40,17)]),(30,36,36,255),1.35)
        p.polygon(posed([(40,23),(41,19),(43,22),(43,24)]),*IVORY,width=.55)
        p.line(posed([(34,18),(36,21)]),(135,86,71,255),.85)
    else:
        # Upturned hood, leaf shoulder lames and a real curved bow silhouette
        # distinguish the scout from the Human at low zoom.
        p.polygon(posed([(27,20),(34,20),(38,25),(34,35),(38,41),(30,42),(26,38),
                         (19,41),(18,38),(22,30),(21,26)]),*ELF_GREEN)
        p.polygon(posed([(27,23),(35,23),(37,27),(31,28),(28,32),(24,28)]),*ELF_LEAF,width=.7)
        p.line(posed([(24,34),(35,34)]),(218,174,106,255),1.25)
        p.line(posed([(22,37),(24,33),(25,30)]),(146,172,92,255),.8)
        p.polygon(posed([(25,15),(28,10),(34,9),(38,12),(38,16),(42,18),
                         (38,20),(36,23),(31,21),(27,19),(21,14)]),*ELF_SKIN)
        p.polygon(posed([(22,16),(21,12),(23,7),(29,5),(37,8),(39,12),(37,14),
                         (33,11),(29,13),(25,21),(23,19)]),*ELF_GREEN)
        p.line(posed([(23,11),(26,8),(31,7),(35,9)]),(156,181,106,255),1)
        p.line(posed([(35,16),(36.5,16.2)]),(37,28,45,255),.95)
        sway = round(-front*.42)
        p.polygon(posed([(33,27),(37,26),(38,30),(42+sway,33),(43+sway,35),(39+sway,36),
                         (35,34),(31,30)]),*ELF_CLOTH,width=.75)
        p.ellipse((40+sway,32+bounce,44+sway,36+bounce),(197,141,119,255))
        p.line(posed([(41+sway,24),(45+sway,29),(46+sway,34),(45+sway,38),(41+sway,43)]),
               (58,38,40,255),2.2)
        p.line(posed([(41+sway,24),(45+sway,30),(45.8+sway,34),(44.8+sway,38),(41+sway,43)]),
               (211,163,97,255),1.0)
        p.line(posed([(41+sway,24),(41+sway,43)]),(200,194,172,155),.55)
    return p.finish()


def bake():
    root = forge.ROOT
    image = Image.open(root / forge.ATLAS).convert("RGBA")
    if image.size != (2048,2048):
        raise ValueError("unexpected Aesthera atlas size")
    manifest = json.loads((root / forge.MANIFEST).read_bytes())
    sets = manifest["living_kingdoms_sprite_sets"]
    ledger = json.loads((root / forge.LEDGER).read_bytes())
    for name, start in [("elf",1024),("orc",1344)]:
        frames = []
        for phase,label in enumerate(("idle","walk0","walk1","walk2","walk3")):
            x = start + phase*64
            slot=(x,Y,x+64,Y+64)
            if name not in sets and image.getchannel("A").crop(slot).getbbox() is not None:
                raise ValueError(f"would overwrite the occupied atlas allocation {slot}")
            painted = actor(name=="orc",phase)
            bounds = painted.getchannel("A").getbbox()
            if not bounds or min(bounds[0],bounds[1],SIZE-bounds[2],SIZE-bounds[3]) < 1:
                raise ValueError(f"bad silhouette bounds for {name}/{label}: {bounds}")
            image.paste(painted,(x+2,Y+2))
            frames.append(dict(name=label,rect=[x+2,Y+2,SIZE,SIZE],pivot_px=list(forge.PIVOT)))
        entry = dict(facing="east; mirror about pivot for west", origin="top_left",
                     alpha_mode="straight", guard_px=2, provenance=forge.PROVENANCE, frames=frames)
        if name in sets and sets[name] != entry:
            raise ValueError(f"would change a previously allocated sprite layout: {name}")
        sets[name] = entry
    data = io.BytesIO()
    image.save(data,format="PNG",compress_level=9)
    planned = {forge.ATLAS:data.getvalue(), forge.MANIFEST:(json.dumps(manifest,indent=2)+"\n").encode()}
    for row in ledger["runtime_gpu_atlases"]:
        payload = planned.get(row["path"])
        if payload is not None:
            row.update(bytes=len(payload), sha256=hashlib.sha256(payload).hexdigest())
    for name,payload in planned.items():
        (root/name).write_bytes(payload)
    (root/forge.LEDGER).write_bytes((json.dumps(ledger,indent=2,ensure_ascii=False)+"\n").encode())
    print("Elf and Orc idle/walk sprite sets packed")


if __name__ == "__main__":
    bake()
