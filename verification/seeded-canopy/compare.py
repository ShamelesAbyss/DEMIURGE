"""Visualize real DEMIURGE atlas cells and the same native client viewport IDs."""
import argparse,hashlib,json
from collections import Counter
from pathlib import Path
from PIL import Image,ImageDraw
IDS=(44,45,46)
W,H=448,420
BASE=36

def tile(im,i,margin=0):
 x=i%16*28+2;y=i//16*28+2
 return im.crop((x-margin,y-margin,x+24+margin,y+24+margin))

def main(baseline,probe,repeat,out):
 a=baseline.read_bytes(); b=(probe/'atlas.rgba').read_bytes(); r=(repeat/'atlas.rgba').read_bytes()
 assert b==r and len(a)==len(b)==4*W*H
 assert (probe/'native-view-ids.txt').read_bytes()==(repeat/'native-view-ids.txt').read_bytes()
 old,new=[Image.frombytes("RGBA",(W,H),c) for c in (a,b)]
 for i in range(240):
  q=tile(new,i,2)
  if i not in IDS:
   assert q.tobytes()==tile(old,i,2).tobytes(),i
   continue
  assert tile(old,i,2).getbbox() is None
  for y in range(28):
   for x in range(28):
    p=q.getpixel((x,y))
    assert p==q.getpixel((min(25,max(2,x)),min(25,max(2,y)))) and p[3]==255
    if min(x,27-x,y,27-y)<4: assert p==tile(old,36,2).getpixel((x,y))
 grid=[list(map(int,row.split())) for row in (probe/'native-view-ids.txt').read_text().splitlines()]
 ids=Counter(i for row in grid for i in row)
 assert len(grid)==8 and all(len(row)==12 for row in grid) and all(ids[i]>=1 for i in (*IDS,36))
 out.mkdir(exist_ok=False)
 size=24
 sheet=Image.new('RGB',(12*size*2+34,8*size+151),'#161f24')
 draw=ImageDraw.Draw(sheet)
 draw.text((10,5),'DEMIURGE / SEEDED CANOPY / CPU atlas + native viewport IDs (not Android)',fill='white')
 draw.text((10,22),(probe/'sample.txt').read_text().strip(),fill='#bccbc4')
 for j,(title,img,variants) in enumerate((('BEFORE: ONE FOREST TILE',old,False),('AFTER: FOUR COORDINATE-LOCKED VARIANTS',new,True))):
  x0=10+j*(12*size+14)
  draw.text((x0,48),title,fill='#ead8b2')
  for y,row in enumerate(grid):
   for x,i in enumerate(row):
    rgb=tile(img, BASE if not variants and i in IDS else i)
    sheet.paste(rgb,(x0+x*size,68+y*size))
 for k,i in enumerate((36,*IDS)):
  x=11+k*68
  draw.text((x,271),f'ID {i}',fill='white')
  sheet.paste(tile(new,i).resize((48,48),Image.Resampling.NEAREST),(x,287))
 sheet.save(out/'seeded-canopy-comparison.png')
 (out/'receipt.json').write_text(json.dumps({'scope':'Native Rust atlas and WorldView CPU composition, no Vulkan/Android proof',
  'before_sha256':hashlib.sha256(a).hexdigest(),'after_sha256':hashlib.sha256(b).hexdigest(),
  'sample': (probe/'sample.txt').read_text().strip(),'sample_display_id_counts':dict(sorted(ids.items())),
  'new_ids':IDS,'all_old_atlas_cells_byte_identical':True,'repeat_identical':True,
  'edge_content_match_px':2,'transparent_or_opaque_alpha_preserved':True},sort_keys=True,indent=2)+'\n')

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for flag in ('baseline','probe','repeat','out'):p.add_argument('--'+flag,required=True,type=Path)
 a=p.parse_args();main(a.baseline,a.probe,a.repeat,a.out)
