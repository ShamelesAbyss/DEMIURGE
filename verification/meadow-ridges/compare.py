"""Inspect actual DEMIURGE atlas output and a real host WorldView packet."""
import argparse
import hashlib
import json
from pathlib import Path
from collections import Counter
from PIL import Image, ImageDraw
W,H=448,420
CHANGE=(35,37)
PIN="57b30e42eba61415878498ab035e9570925301f8"

def tile(im,i,margin=0):
    x=(i%16)*28+2;y=(i//16)*28+2
    return im.crop((x-margin,y-margin,x+24+margin,y+24+margin))

def compare(old,probe,repeat,out):
    old=old.read_bytes()
    pixels=(probe/'atlas.rgba').read_bytes()
    ids=(probe/'native-view-ids.txt').read_bytes()
    assert len(old)==len(pixels)==W*H*4
    assert pixels==(repeat/'atlas.rgba').read_bytes()
    assert ids==(repeat/'native-view-ids.txt').read_bytes()
    a,b=(Image.frombytes('RGBA',(W,H),x) for x in (old,pixels))
    changed={}
    for i in range(240):
        va,vb=tile(a,i,2),tile(b,i,2)
        if i not in CHANGE:
            assert va.tobytes()==vb.tobytes(),i
        else:
            count=0
            for y in range(28):
                for x in range(28):
                    p=vb.getpixel((x,y))
                    q=va.getpixel((x,y))
                    count+=p!=q
                    assert p==vb.getpixel((min(25,max(2,x)),min(25,max(2,y))))
                    assert p[3]==q[3]==255
            assert count>0
            changed[i]=count
    rows=[list(map(int,row.split())) for row in ids.decode().splitlines()]
    n=Counter(i for row in rows for i in row)
    assert len(rows)==10 and all(len(r)==16 for r in rows) and n[35]>0 and n[37]>0
    sheet=Image.new('RGB',(800,449),'#171f24')
    d=ImageDraw.Draw(sheet)
    d.text((10,6),'DEMIURGE / MEADOW & RIDGES / native CPU atlas + viewport IDs (not Android)',fill='white')
    d.text((10,24),(probe/'sample.txt').read_text().strip(),fill='#b8cac8')
    for j,(title,src) in enumerate((('BEFORE / WATERLINES ATLAS',a),('AFTER / OPEN MEADOW AND BROKEN CRESTS',b))):
        x0=10+j*396
        d.text((x0,47),title,fill='#e7dec8')
        for y,row in enumerate(rows):
            for x,i in enumerate(row):
                sheet.paste(tile(src,i),(x0+24*x,65+24*y))
    for k,(i,title) in enumerate([(35,'MEADOW 35'),(37,'HILLS 37'),(36,'FOREST 36 (UNCHANGED)')]):
        x=10+k*260
        d.text((x,317),title+' / BEFORE > AFTER',fill='#e7dec8')
        for j,im in enumerate((a,b)):
            sheet.paste(tile(im,i).resize((96,96),Image.Resampling.NEAREST),(x+j*100,342))
    out.mkdir(exist_ok=False)
    sheet.save(out/'meadow-and-ridges-comparison.png')
    (out/'receipt.json').write_text(json.dumps({
        'base':PIN,'before_sha256':hashlib.sha256(old).hexdigest(),
        'after_sha256':hashlib.sha256(pixels).hexdigest(),'outside_selected_slots_byte_exact':True,
        'changed_texels_including_padding':changed,'opaque_alpha_preserved':True,'gutter':2,
        'rerun_byte_exact':True,'native_sample':(probe/'sample.txt').read_text().strip(),
        'display_counts':dict(sorted(n.items())),'scope':'Exact CPU native atlas and terrain packet; no Android pixels.'
    },sort_keys=True,indent=2)+'\n')

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for flag in ('baseline','probe','repeat','out'):p.add_argument('--'+flag,type=Path,required=True)
    a=p.parse_args()
    compare(a.baseline,a.probe,a.repeat,a.out)
