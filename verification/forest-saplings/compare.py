"""Compare actual DEMIURGE CPU atlas and a fixed native viewport packet."""
import argparse
import hashlib
import json
from pathlib import Path
from PIL import Image, ImageDraw

W,H=448,420
NEW=(70,71,72,73)
BACKDROP=(36,44,45,46)
BASE="adf2ff69a75c5af3bee9bc0c92e2be57e8913ec0"

def tile(im,n,margin=0):
    x=n%16*28+2
    y=n//16*28+2
    return im.crop((x-margin,y-margin,x+24+margin,y+24+margin))

def proof(base,probe,repeat,out):
    a=base.read_bytes()
    b=(probe/'atlas.rgba').read_bytes()
    p=(probe/'native-view-ids.txt').read_bytes()
    assert len(a)==len(b)==W*H*4
    assert b==(repeat/'atlas.rgba').read_bytes(), "atlas rerun differs"
    assert p==(repeat/'native-view-ids.txt').read_bytes(), "same native sample rerun differs"
    old,new=[Image.frombytes('RGBA',(W,H),z) for z in (a,b)]
    delta={}
    for n in range(240):
        if n not in NEW:
            assert tile(old,n,2).tobytes()==tile(new,n,2).tobytes(),n
            continue
        assert tile(old,n,2).tobytes()==bytes(28*28*4)
        art=tile(new,n,2)
        original=tile(old,BACKDROP[n-NEW[0]],2)
        changes=0
        for y in range(28):
            for x in range(28):
                c=art.getpixel((x,y))
                orig=original.getpixel((x,y))
                changes+=c!=orig
                assert c[3]==255
                assert c==art.getpixel((x if 2<=x<=25 else min(25,max(x,2)),
                                       y if 2<=y<=25 else min(25,max(y,2))))
                if min(x,y,27-x,27-y)<5:
                    assert c==orig
        assert 10<changes<110
        delta[n]=changes
    rows=[list(map(int,line.split())) for line in p.decode().splitlines()]
    assert len(rows)==8 and all(len(row)==12 for row in rows)
    occupied=sum(t in NEW for row in rows for t in row)
    assert 2<=occupied<=24
    panel=Image.new('RGB',(612,365),'#192229')
    d=ImageDraw.Draw(panel)
    d.text((10,5),'DEMIURGE / FOREST SAPLINGS / native CPU atlas + sampler, not Android',fill='white')
    d.text((10,23),(probe/'sample.txt').read_text().strip(),fill='#bfcbbb')
    for j,(label,tile_sheet) in enumerate((('BEFORE / UNDERSTORY ONLY',old),('AFTER / SPARSE FOREST SAPLINGS',new))):
        x0=10+j*302
        d.text((x0,44),label,fill='#e7dec8')
        for y,row in enumerate(rows):
            for x,t in enumerate(row):
                art=tile(tile_sheet,BACKDROP[t-70] if j==0 and t in NEW else t)
                panel.paste(art,(x0+x*24,61+y*24))
    for n,j in enumerate(NEW):
        x=10+150*n
        d.text((x,270),f'ID {BACKDROP[n]} > ID {j} / x2',fill='#e7dec8')
        panel.paste(tile(old,BACKDROP[n]).resize((48,48),Image.Resampling.NEAREST),(x,294))
        panel.paste(tile(new,j).resize((48,48),Image.Resampling.NEAREST),(x+54,294))
    out.mkdir(exist_ok=False)
    panel.save(out/'forest-saplings-proof.png')
    sha=lambda data:hashlib.sha256(data).hexdigest()
    (out/'receipt.json').write_text(json.dumps({
      'source_base':BASE,'before_sha256':sha(a),'after_sha256':sha(b),
      'old_slots_unchanged':True,'new_slots':NEW,'new_opacity':255,'gutters_px':2,
      'decorated_texels_vs_paired_forest':delta,'repeat_byte_exact':True,
      'sample_sapling_cells':occupied,'sample':(probe/'sample.txt').read_text().strip(),
      'scope':'Forest-material presentation only. No plant lifecycle, simulated entities, or Android rendering.'
    },indent=2,sort_keys=True)+'\n')

if __name__=='__main__':
    cli=argparse.ArgumentParser(description=__doc__)
    for flag in ('baseline','probe','repeat','out'):cli.add_argument('--'+flag,type=Path,required=True)
    a=cli.parse_args()
    proof(a.baseline,a.probe,a.repeat,a.out)
