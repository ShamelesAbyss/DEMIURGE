"""Validate production RGBA atlas dumps and magnify real decoded pixels."""
import argparse
import hashlib
import json
from pathlib import Path
from PIL import Image,ImageDraw

W,H=448,420
GEN=(36,42,43)
HAZARDS=(32,33,40,41)
BASE="ed4c1e13a379bcd714fef90ff076f8314fdf65a2"

def pixel(im,n,pad=0):
    x=(n%16)*28+2
    y=(n//16)*28+2
    return im.crop((x-pad,y-pad,x+24+pad,y+24+pad))

def load(p):
    b=p.read_bytes()
    if len(b)!=W*H*4:raise ValueError("expected full native RGBA dump")
    return b,Image.frombytes("RGBA",(W,H),b)

def proof(before,after,repeat,out):
    a,prev=load(before)
    b,current=load(after)
    n,_=load(repeat)
    assert b==n,"atlas nondeterministic"
    changed={t:0 for t in GEN}
    for y in range(H):
        for x in range(W):
            i=(y*W+x)*4
            if a[i:i+4]!=b[i:i+4]:
                slot=y//28*16+x//28
                assert slot in GEN and a[i+3]==b[i+3]==255,(x,y,slot)
                changed[slot]+=1
    assert all(changed.values())
    for t in GEN:
        im=pixel(current,t,2)
        for y in range(28):
            for x in range(28):
                assert im.getpixel((x,y))==im.getpixel((min(25,max(2,x)),min(25,max(2,y))))
    for t in HAZARDS:
        assert pixel(prev,t,2).tobytes()==pixel(current,t,2).tobytes()
    s=Image.new("RGB",(760,545),"#181d22")
    d=ImageDraw.Draw(s)
    d.text((10,6),"DEMIURGE / REAL CPU ATLAS TEXELS / not an Android screenshot",fill="white")
    def strip(dest,origin,source,ids,scale):
        for iy,row in enumerate(ids):
            for ix,t in enumerate(row):
                tile=pixel(source,t).resize((24*scale,)*2,Image.Resampling.NEAREST)
                dest.paste(tile,(origin[0]+ix*24*scale,origin[1]+iy*24*scale))
    labels=["FOREST (36)","ASH (42)","COOLED (43)"]
    for k,(tid,title) in enumerate(zip(GEN,labels)):
        l=12+k*248
        d.text((l,28),title,fill="#f3e4cd")
        for j,(stage,atlas) in enumerate((("BEFORE",prev),("AFTER",current))):
            y=48+j*155
            d.text((l,y),stage,fill="#f3e4cd")
            strip(s,(l,y+15),atlas,[[tid]*3,[tid]*3],3)
    d.text((10,369),"UNCHANGED HAZARDS / DEEP WATER (32), SHALLOWS (33), LAVA (40), FIRE (41)",fill="#f3e4cd")
    strip(s,(10,388),current,[HAZARDS],3)
    d.text((10,469),"NATIVE SIZE / BEFORE + AFTER (each tile 24 px)",fill="#f3e4cd")
    for k, (tid,title) in enumerate(zip(GEN,labels)):
        x=10+k*124
        d.text((x,490),title,fill="#e8ded0")
        strip(s,(x,510),prev,[[tid]],1)
        strip(s,(x+31,510),current,[[tid]],1)
    out.mkdir(exist_ok=False)
    s.save(out/"atlas-before-after.png")
    digest=lambda x:hashlib.sha256(x).hexdigest()
    (out/"receipt.json").write_text(json.dumps(dict(base=BASE,dimensions=[W,H],before_sha256=digest(a),after_sha256=digest(b),
      repeat_byte_exact=True,changed_texels_including_gutters=changed,water_lava_fire_unchanged=True,
      non_selected_texels_unchanged=True,alpha_unchanged=True,padding_px=2,
      scope="Ffi-generated Rust atlas, nearest-neighbor fallback for review of magnified pixels. No exact device screenshot/ID attribution."),indent=2,sort_keys=True)+"\n")

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for arg in ("before","after","repeat","out"):p.add_argument("--"+arg,required=True,type=Path)
    r=p.parse_args();proof(r.before,r.after,r.repeat,r.out)
