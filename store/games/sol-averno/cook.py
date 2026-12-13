from pathlib import Path
import math
from PIL import ImageFont
root=Path(__file__).resolve().parent/"data"
(root/'wave.rs').write_text(str([round(16384*math.sin(i*math.pi/512)) for i in range(1024)]))
# Encode proportional glyph masks with a common cap line for each size.
out=bytearray(); rec=[];sizes=list(range(7,21))+[22,24,26,28,30,32,34,36,38,40,42,44,48,68]
for cap in sizes:
    h=cap*2
    def get(pt):
        name="Semibold" if cap<18 else ("Regular" if cap<32 else "Bold")
        return ImageFont.truetype(str(root.parent/'type'/('SourceSans3-'+name+'.ttf')),pt)
    f=get(round(h/.66))
    for pt in range(max(8,round(h/.66)-3),round(h/.66)+5):
        f=get(pt)
        if -f.getbbox('H',anchor='ls')[1]>=h:break
    for a in range(32,127):
        s=chr(a)
        mask,(dx,dy)=f.getmask2(s,mode='L',anchor='ls')
        w,n=mask.size
        rec.append([len(out),w,n,dx,dy+h,round(f.getlength(s))])
        out.extend(bytes(mask))
(root/'font.bin').write_bytes(out)
(root/'glyph.rs').write_text('const HEIGHTS:[i32;'+str(len(sizes))+']='+str(sizes)+';\nstatic GLYPHS:[[i32;6];'+str(len(rec))+']='+str(rec)+';')
print('font atlas',len(out),'bytes')
