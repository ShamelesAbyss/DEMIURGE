"""Render the silent README title card from DEMIURGE's existing studio key art.
Run at the repository root with Python 3 and Pillow. Fonts may be set via CLI.
"""
from argparse import ArgumentParser
from math import cos, pi, sin
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageOps

p = ArgumentParser()
p.add_argument('--serif', default='/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf')
p.add_argument('--sans', default='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf')
p.add_argument('--output', default='docs/media/branding')
args = p.parse_args()
out = Path(args.output); out.mkdir(parents=True, exist_ok=True)
w,h = 960,336
art = Image.open('assets/art/demiurge_key_art_banner.jpg').convert('RGB')
canvas = Image.new('RGB', (w,h), '#101818')
canvas.paste(ImageOps.fit(art, (662,h), centering=(.5,.55)), (298,0))
veil = Image.new('RGBA',(w,h)); v=ImageDraw.Draw(veil)
for x in range(w):
    t=max(0,min(1,(x-315)/185))
    v.line((x,0,x,h), fill=(12,22,22,int(255*(1-t*t*(3-2*t)))))
canvas = Image.alpha_composite(canvas.convert('RGBA'),veil).convert('RGB')
d=ImageDraw.Draw(canvas)
gold=(228,194,129); quiet=(158,148,112)
d.rectangle((11,11,w-12,h-12), outline=(98,86,63))
d.rectangle((16,16,w-17,h-17), outline=(128,108,73))
for x,y,sx,sy in [(16,16,1,1),(w-17,16,-1,1),(16,h-17,1,-1),(w-17,h-17,-1,-1)]:
    d.line((x,y+sy*23,x,y,x+sx*32,y), fill=gold, width=2)

def spaced(x,y,label,font,color,tracking):
    for char in label:
        d.text((x,y),char,font=font,fill=color,anchor='lt')
        x+=d.textlength(char,font=font)+tracking
spaced(50,70,'O P E R A T I O N',ImageFont.truetype(args.sans,12),quiet,2)
d.text((48,100),'DEMIURGE',font=ImageFont.truetype(args.serif,53),fill=(252,233,190),anchor='lt')
spaced(51,174,'APOTHEOSIS',ImageFont.truetype(args.serif,21),gold,4)
d.text((51,239),'The Ascension of Worlds',font=ImageFont.truetype(args.sans,15),fill=(225,225,199),anchor='lt')
spaced(51,277,'NATIVE ANDROID  /  EIDOLITH AION',ImageFont.truetype(args.sans,9),quiet,1.5)
d.line((53,221,349,221),fill=(96,84,58))
d.polygon([(201,216),(206,221),(201,226),(196,221)], fill=(73,61,43),outline=gold)

frames=[]
palette=canvas.quantize(colors=240,method=Image.Quantize.MEDIANCUT).getpalette()
palette=(palette[:720]+[255,227,159,200,154,80,146,111, 60,239,202,131]+[0]*768)[:768]
pal=Image.new('P',(1,1));pal.putpalette(palette)
for n in range(40):
    f=canvas.copy(); a=ImageDraw.Draw(f); phase=2*pi*n/40
    for j in range(7):
        angle=phase+j*pi*.37
        x=201+int(118*cos(angle)); y=221+int(9*sin(angle))
        intensity=(sin(angle+j)+1)*.5
        c=(255,227,159) if intensity>.72 else (200,154,80) if intensity>.34 else (146,111,60)
        a.point((x,y),fill=c)
        if intensity>.72: a.line((x-2,y,x+2,y),fill=c)
    if n==7: f.save(out/'apotheosis-banner.jpg',quality=86,optimize=True)
    frames.append(f.quantize(palette=pal,dither=Image.Dither.NONE))
frames[0].save(out/'apotheosis-banner.gif',save_all=True,append_images=frames[1:],
               loop=0,duration=90,disposal=1,optimize=True)
