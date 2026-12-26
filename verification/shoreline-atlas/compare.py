"""Proof from the actual EIDOLITH host's procedural atlas and native viewport IDs."""
import argparse
import hashlib
import json
from pathlib import Path
from collections import Counter
from PIL import Image, ImageDraw

W,H=448,420
NEW=tuple(range(62,70))
PIN="3639bd448b3b5ffe6e572636df3d64a6be19c5d2"

def tile(im,i,margin=0):
    x=i%16*28+2;y=i//16*28+2
    return im.crop((x-margin,y-margin,x+24+margin,y+24+margin))

def compare(old,probe,repeat,out):
    old=old.read_bytes()
    pixels=(probe/'atlas.rgba').read_bytes()
    ids=(probe/'native-view-ids.txt').read_bytes()
    assert len(old)==len(pixels)==W*H*4
    assert pixels==(repeat/'atlas.rgba').read_bytes()
    assert ids==(repeat/'native-view-ids.txt').read_bytes()
    a,b=(Image.frombytes('RGBA',(W,H),x) for x in (old,pixels))
    for i in range(240):
        va,vb=tile(a,i,2),tile(b,i,2)
        if i not in NEW:
            assert va.tobytes()==vb.tobytes(),i
        else:
            assert va.tobytes()==bytes(28*28*4)
            for y in range(28):
                for x in range(28):
                    p=vb.getpixel((x,y))
                    assert p==vb.getpixel((min(25,max(2,x)),min(25,max(2,y))))
                    assert p[3]==255
    rows=[list(map(int,row.split())) for row in ids.decode().splitlines()]
    assert len(rows)==10 and all(len(r)==16 for r in rows)
    n=Counter(i for row in rows for i in row)
    assert any(n[i]>0 for i in NEW) and n[33]>0
    for y,row in enumerate(rows):
        for x,i in enumerate(row):
            if i not in NEW:
                continue
            dx,dy=[(0,-1),(1,0),(0,1),(-1,0)][(i-62)//2]
            if 0<=x+dx<16 and 0<=y+dy<10:
                assert rows[y+dy][x+dx]==33
    sheet=Image.new('RGB',(800,404),'#151f25')
    d=ImageDraw.Draw(sheet)
    d.text((10,6),'DEMIURGE / SEEDED WET SHORE / CPU atlas + native terrain packet (not Android)',fill='white')
    d.text((10,24),(probe/'sample.txt').read_text().strip(),fill='#b8cac8')
    for j,(title,src,after) in enumerate((('BEFORE / EXISTING SAND',a,False),('AFTER / SHALLOW-ADJACENT WET SAND',b,True))):
        x0=10+j*396
        d.text((x0,47),title,fill='#e7dec8')
        for y,row in enumerate(rows):
            for x,i in enumerate(row):
                sheet.paste(tile(src,34 if not after and i in NEW else i),(x0+24*x,65+24*y))
    d.text((10,314),'UNCHANGED 32 DEEP, 33 SHALLOW, 34 SAND, 40 LAVA',fill='#e7dec8')
    for k,i in enumerate((32,33,34,40)):
        sheet.paste(tile(b,i).resize((48,48),Image.Resampling.NEAREST),(10+k*62,341))
    d.text((304,314),'SEED-SELECTED SHORE PROFILES',fill='#e7dec8')
    for k,i in enumerate(NEW):
        sheet.paste(tile(b,i).resize((48,48),Image.Resampling.NEAREST),(304+k*61,341))
    out.mkdir(exist_ok=False)
    sheet.save(out/'seeded-shoreline-comparison.png')
    (out/'receipt.json').write_text(json.dumps({
        'base':PIN,'before_sha256':hashlib.sha256(old).hexdigest(),
        'after_sha256':hashlib.sha256(pixels).hexdigest(),'all_previous_slots_byte_exact':True,
        'new_slots':NEW,'new_alpha':255,'gutter':2,'rerun_byte_exact':True,
        'native_sample':(probe/'sample.txt').read_text().strip(),'display_counts':dict(sorted(n.items())),
        'scope':'Actual CPU native atlas/packet before-after; no Vulkan/mobile measurement.'
    },sort_keys=True,indent=2)+'\n')

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for flag in ('baseline','probe','repeat','out'):p.add_argument('--'+flag,type=Path,required=True)
    a=p.parse_args()
    compare(a.baseline,a.probe,a.repeat,a.out)
