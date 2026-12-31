#!/usr/bin/env python3
"""Bake original Dusk Prowler den into a guarded AESTHERA slot (Pillow only)."""
import argparse
import hashlib
import io
import json
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageChops

ROOT = Path(__file__).resolve().parents[1]
ATLAS = "assets/runtime/aesthera_painterly_2048.png"
MANIFEST = "assets/runtime/aesthera_painterly_manifest.json"
LEDGER = "assets/manifest.json"
X, Y, W, H, G = 1532, 476, 84, 68, 2
S = 3
BOX = (X, Y, X + W + 2*G, Y + H + 2*G)

def digest(b): return hashlib.sha256(b).hexdigest()

def den():
    art = Image.new("RGBA",(W*S,H*S))
    def shape(points, rgb, shade=0, oval=False, alpha=255):
        m = Image.new("L",art.size)
        d = ImageDraw.Draw(m)
        points = [tuple(round(c*S) for c in xy) for xy in points]
        if oval: d.ellipse([*points[0],*points[1]],fill=alpha)
        else: d.polygon(points,fill=alpha)
        tile = Image.new("RGBA",art.size)
        p, m = tile.load(), m.load()
        for yy in range(art.height):
            for xx in range(art.width):
                a=m[xx,yy]
                if not a: continue
                x,y=xx/S,yy/S
                n=math.sin(x*.85+y*.64)*1.25+math.sin(x*1.3-y*.47)*1.55
                n+=(((xx*2166136261^yy*16777619) >> 7)&15)/7.5-1.
                n+=(32-y)*shade/16
                p[xx,yy]=(*[max(0,min(255,round(v+n))) for v in rgb],a)
        art.alpha_composite(tile)
    def poly(rgb,pts,s=0): shape(pts,rgb,s)
    def path(rgb,pts,width):
        d=ImageDraw.Draw(art)
        pts=[tuple(round(c*S) for c in xy) for xy in pts]
        d.line(pts, fill=(*rgb,255), width=round(width*S), joint="curve")
    shape([(1,51),(82,65)],(18,29,33),oval=True,alpha=75)
    shape([(6,53),(79,63)],(21,29,31),oval=True,alpha=125)
    # Cool slate mass with asymmetrical roof and stratified left cheek.
    poly((47,57,60),[(3,57),(7,48),(17,46),(13,40),(19,30),(20,22),(34,19),(40,14),(52,16),(62,13),(72,20),(75,32),(79,38),(77,51),(81,57),(73,62),(57,63),(32,61),(19,63),(8,62)],10)
    poly((78,93,94),[(13,40),(18,31),(20,22),(35,19),(40,15),(50,17),(54,22),(49,25),(28,28),(22,36)],11)
    poly((102,116,111),[(20,24),(35,19),(40,15),(49,17),(52,22),(38,22),(30,25),(24,30)],8)
    poly((61,79,83),[(15,39),(20,30),(26,28),(29,32),(25,43),(22,48),(16,48)],4)
    poly((59,76,81),[(47,27),(55,22),(67,16),(72,21),(74,32),(79,38),(69,48),(57,36)],8)
    poly((87,98,95),[(55,21),(66,16),(72,20),(72,29),(71,31),(67,28),(62,27)],5)
    poly((33,45,52),[(60,32),(70,34),(78,39),(75,50),(61,54),(42,38)],3)
    # Inner lip and dark hollow: cool black-violet depth against warm bark.
    poly((31,38,41),[(20,56),(21,44),(27,36),(35,31),(48,31),(58,36),(63,43),(65,52),(61,57),(54,60),(32,59)],4)
    poly((14,19,23),[(24,55),(24,48),(28,40),(34,36),(46,35),(55,38),(60,44),(61,52),(56,57),(42,57),(32,56)],4)
    poly((10,13,17),[(28,54),(28,46),(34,40),(43,37),(51,40),(56,45),(58,51),(55,55),(40,56)],1)
    poly((30,34,36),[(25,55),(31,53),(39,54),(47,52),(58,54),(60,58),(53,60),(31,59)],5)
    # Roots arc down both cheeks. Weight, direction, knots and silvered bark highlights.
    poly((63,48,39),[(14,12),(20,10),(25,17),(34,19),(44,19),(54,13),(62,9),(69,11),(67,17),(62,21),(63,25),(67,34),(68,43),(74,50),(78,52),(74,55),(66,51),(61,43),(58,36),(53,29),(45,26),(36,26),(25,30),(19,37),(15,49),(9,55),(5,54),(12,47),(13,36),(16,29),(17,22),(12,16)],10)
    poly((106,76,48),[(16,12),(20,11),(25,19),(34,21),(44,21),(56,13),(63,11),(66,12),(61,17),(53,22),(44,24),(31,23),(22,29),(17,39),(15,46),(12,49),(14,36),(17,27),(19,22)],11)
    poly((98,72,49),[(57,23),(62,22),(64,31),(67,36),(68,43),(74,51),(69,51),(63,45),(61,36),(55,28)],8)
    path((148,113,69),[(18,12),(23,20),(28,22),(38,23),(44,21),(49,20),(55,16),(63,12)],0.85)
    path((144,104,65),[(62,27),(63,33),(65,37),(66,43),(72,50)],0.72)
    path((88,60,44),[(17,28),(18,24),(24,25),(28,24),(30,25)],0.83)
    path((126,93,60),[(22,26),(17,34),(16,41),(13,48)],0.82)
    # Grounded crumbling apron, moss slabs and stippled lichen.
    poly((65,77,74),[(2,57),(10,53),(14,48),(21,47),(25,51),(20,55),(22,60),(15,62),(6,62)],4)
    poly((99,109,92),[(6,56),(12,52),(15,50),(21,49),(25,51),(21,54),(16,54),(11,58)],6)
    poly((50,61,60),[(53,57),(62,53),(68,54),(72,49),(78,49),(81,55),(81,58),(73,62),(55,63)],4)
    poly((82,91,75),[(61,55),(68,55),(72,51),(78,51),(80,55),(74,56),(65,58)],7)
    for rgb,pts in [
        ((57,74,53),[(25,18),(28,14),(35,16),(39,15),(41,18),(35,20),(29,20)]),
        ((88,108,64),[(25,17),(29,15),(35,17),(38,15),(39,17),(33,18),(29,18)]),
        ((56,78,56),[(64,15),(67,13),(72,15),(75,19),(73,21),(68,19)]),
        ((86,105,65),[(66,16),(69,14),(73,17),(74,18),(71,18)]),
        ((67,84,54),[(8,54),(11,50),(16,52),(16,54),(13,55)]),
        ((83,101,57),[(69,57),(73,55),(79,55),(80,57),(77,58),(72,58)]),
        ((120,108,67),[(34,58),(37,57),(40,58),(38,59)]),
        ((83,84,62),[(46,57),(50,56),(52,57),(49,59)]),
    ]: poly(rgb,pts,2)
    for rgb,xy in [
       ((157,155,107),[(23,27),(24,25),(18,34),(30,24),(66,24),(70,25),(72,28),(20,50),(74,53),(18,54)]),
       ((110,131,73),[(28,17),(31,17),(35,18),(69,15),(72,17),(10,54),(13,52),(75,56),(78,56)]),
       ((180,142,78),[(15,14),(21,16),(39,22),(52,18),(60,14),(66,36),(58,28),(16,36)])
    ]:
        for x,y in xy:
            shape([(x-.4,y-.35),(x+.75,y+.45)],rgb,oval=True,alpha=206)
    return art.resize((W,H),Image.Resampling.LANCZOS)

def allocations(m):
    def rect(x,y,w,h,g): return (x-g,y-g,x+w+g,y+h+g)
    yield rect(*m["legacy_reserved_quadrant"],0)
    for name,v in m["sprites"].items():
        if name!="dusk_prowler_den": yield rect(*(v[k] for k in ("px","py","pw","ph")),4)
    for group in ("ethelia_animation_sets","living_kingdoms_sprite_sets","ethelia_aquatic_sprite_sets"):
        for v in m.get(group,{}).values():
            frames=v["frames"]
            if isinstance(frames,dict): frames=[f for clip in frames.values() for f in clip]
            for f in frames: yield rect(*f["rect"],2)
    for v in m.get("rounded_shoreline_sprites",{}).get("sprites",{}).values():
        yield rect(*v["rect"],v["guard_px"])

def bake():
    atlas_path,manifest_path,ledger_path=(ROOT/p for p in (ATLAS,MANIFEST,LEDGER))
    base=atlas_path.read_bytes()
    manifest_bytes=manifest_path.read_bytes()
    ledger=json.loads(ledger_path.read_bytes())
    rows=ledger["runtime_gpu_atlases"]
    for name,data in [(ATLAS,base),(MANIFEST,manifest_bytes)]:
        matches=[r for r in rows if r["path"]==name]
        assert len(matches)==1 and matches[0]["sha256"]==digest(data) and matches[0]["bytes"]==len(data)
    m=json.loads(manifest_bytes)
    assert not any(BOX[0]<a[2] and BOX[2]>a[0] and BOX[1]<a[3] and BOX[3]>a[1] for a in allocations(m))
    sprite=den()
    atlas=Image.open(io.BytesIO(base)).convert("RGBA")
    assert atlas.size==(2048,2048)
    guarded=Image.new("RGBA",(W+2*G,H+2*G))
    for gy in range(H+2*G):
        for gx in range(W+2*G):
            guarded.putpixel((gx,gy),sprite.getpixel((max(0,min(W-1,gx-G)),max(0,min(H-1,gy-G)))))
    px,py=X+G,Y+G
    metadata={"x":X,"y":Y,"slot":None,"px":px,"py":py,"pw":W,"ph":H,"aspect":W/H,
        "uv":[px/2048,py/2048,(px+W)/2048,(py+H)/2048],
        "guard_px":G,"anchor_px":[W//2,H],"alpha_mode":"straight",
        "source":"Original DEMIURGE layered slate, roots and moss brush study; no external inputs",
        "forge":"tools/bake-dusk-prowler-den.py","rgba_sha256":digest(sprite.tobytes())}
    previous=m["sprites"].get("dusk_prowler_den")
    crop=atlas.crop(BOX)
    if previous is None:
        assert crop.getbbox(alpha_only=False) is None
    else:
        assert metadata==previous and crop.tobytes()==guarded.tobytes()
    atlas.paste(guarded,(X,Y))
    m["sprites"]["dusk_prowler_den"]=metadata
    m["sprite_count"]=len(m["sprites"])
    buf=io.BytesIO()
    atlas.save(buf,format="PNG",compress_level=9)
    payloads={ATLAS:buf.getvalue(),MANIFEST:(json.dumps(m,indent=2,ensure_ascii=False)+"\n").encode()}
    for r in rows:
        if r["path"] in payloads:
            data=payloads[r["path"]]
            r.update(bytes=len(data),sha256=digest(data))
    ledger["packaged_external_media_bytes"]=sum(r["bytes"] for r in rows)+(ROOT/"assets/art/demiurge_key_art_banner.jpg").stat().st_size
    for path,data in payloads.items(): (ROOT/path).write_bytes(data)
    ledger_path.write_text(json.dumps(ledger,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
    print("Dusk Prowler Den RGBA",digest(sprite.tobytes()),"atlas PNG",digest(payloads[ATLAS]))

def preview(path):
    art = den()
    canvas=Image.new("RGBA",(660,310),(20,29,34,255))
    draw=ImageDraw.Draw(canvas)
    draw.text((18,13),"DEMIURGE / DUSK PROWLER DEN",fill=(198,218,208))
    canvas.alpha_composite(art.resize((336,272),Image.Resampling.NEAREST),(12,29))
    terrain=Image.open(ROOT/"assets/runtime/terrain_painterly_448.png").convert("RGBA")
    for j in range(4):
        for i in range(8):
            n=224+i%4+4*j; sx,sy=28*(n%16)+2,28*(n//16)+2
            tile=terrain.crop((sx,sy,sx+24,sy+24)).resize((32,32))
            canvas.alpha_composite(tile,(374+i*32,86+j*32))
    for idx,h in enumerate((28,42,57)):
        a=art.resize((round(h*W/H),h),Image.Resampling.LANCZOS)
        canvas.alpha_composite(a,(380+idx*86,171-h))
    draw.text((374,229),"Sprite at 28 / 42 / 57 px height over",fill=(159,186,173))
    draw.text((374,245),"existing woodland terrain. Not a game capture.",fill=(159,186,173))
    canvas.save(path)

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--preview",type=Path)
    args=p.parse_args()
    bake()
    if args.preview: preview(args.preview)

