"""Review exact dumps from the production dm_make_world_atlas Rust entry point."""
import argparse
import hashlib
import json
from pathlib import Path
from PIL import Image, ImageDraw

W, H, STRIDE, TILE, PAD = 448, 420, 28, 24, 2
COLS = W // STRIDE
IDS = 60, 61

def src(im, tile_id, pad=0):
    x = (tile_id % COLS) * STRIDE + PAD
    y = (tile_id // COLS) * STRIDE + PAD
    return im.crop((x-pad, y-pad, x+TILE+pad, y+TILE+pad))

def read(path):
    raw=path.read_bytes()
    if len(raw)!=W*H*4:
        raise ValueError(f'{path.name} is not the complete native RGBA atlas')
    return raw, Image.frombytes('RGBA',(W,H),raw)

def compare(before,after,repeat,out,base):
    a,old=read(before)
    b,new=read(after)
    repeat_bytes,_=read(repeat)
    if repeat_bytes!=b:
        raise ValueError('Repeated production dump differs')
    changed=0
    for y in range(H):
        for x in range(W):
            i=4*(y*W+x)
            qid=(y//STRIDE)*COLS+x//STRIDE
            if a[i:i+4]!=b[i:i+4]:
                if qid not in IDS or a[i+3]!=b[i+3]:
                    raise ValueError(f'unintended texel or silhouette edit at {x},{y}')
                changed+=1
    for qid in IDS:
        tile=src(new,qid,PAD)
        for y in range(STRIDE):
            for x in range(STRIDE):
                assert tile.getpixel((x,y))==tile.getpixel((min(25,max(2,x)),min(25,max(2,y))))
    out.mkdir(exist_ok=False)
    drawsize=192; gap=14; label=35
    sheet=Image.new('RGB',(4*drawsize+5*gap,2*drawsize+3*gap+label+45),'#171f24')
    ink=ImageDraw.Draw(sheet)
    ink.text((gap,7),'DEMIURGE  /  ATLAS ASSET VIEW  /  8x nearest-neighbor  /  NOT ANDROID PIXELS',fill='#e8ded0')
    for row,(qid,title) in enumerate(zip(IDS,('CAMP / CANVAS','TIMBER SHELTER / MOSS ROOF'))):
        y=label+row*(drawsize+gap+15)
        ink.text((gap,y-13),title,fill='#e8ded0')
        for col, (atlas,back,text) in enumerate(((old,32,'BEFORE / DEEP WATER'),(new,32,'AFTER / DEEP WATER'),
                (old,35,'BEFORE / GRASS'),(new,35,'AFTER / GRASS'))):
            pix=Image.alpha_composite(src(atlas,back),src(atlas,qid)).resize((drawsize,drawsize),Image.Resampling.NEAREST)
            x=gap+col*(drawsize+gap)
            sheet.paste(pix,(x,y))
            ink.text((x+4,y+drawsize+2),text,fill='#e8ded0')
    sheet.save(out/'settlement-atlas-comparison.png')
    (out/'receipt.json').write_text(json.dumps({'scope':'production CPU atlas asset bytes; no Android runtime',
        'upstream_base':base,'size':[W,H],'tile_ids':IDS,
        'before_sha256':hashlib.sha256(a).hexdigest(),'after_sha256':hashlib.sha256(b).hexdigest(),
        'repeat_byte_exact':True,'changed_rgba_texels':changed,'alpha_exact':True,'untouched_non_settlement':True,
        'nearest_edge_padding_px':PAD},sort_keys=True,indent=2)+'\n')

if __name__=='__main__':
    c=argparse.ArgumentParser(description=__doc__)
    for flag in ('before','after','repeat','out'):c.add_argument('--'+flag,type=Path,required=True)
    c.add_argument('--base', default='25dcc65ec3fbea8b1900b66bd3ccc2d99981ce7f')
    a=c.parse_args();compare(a.before,a.after,a.repeat,a.out,a.base)
