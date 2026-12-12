"""Compile a checked Fock trajectory for the native PCP-OS display."""
from pathlib import Path as P
import sys,json,hashlib
import numpy as np
from evolve import basis,check
from renderer import Figure
gap=int(sys.argv[1]);start=int(sys.argv[2]);stop=int(sys.argv[3]);stride=int(sys.argv[4])
indices=list(range(start,stop,stride))
identity=json.loads(P('solver.json').read_text())[str(gap)]
src=P(f'coeff{gap}.npy')
check(hashlib.sha256(src.read_bytes()).hexdigest()==identity['coeff_sha256'],'coefficient identity')
states=np.load(src,allow_pickle=False)[indices]
q=(np.arange(256)-127.5)*11.2/256
b=np.rint(basis(q,68).T*2**18).astype('<i4')
v=np.rint(states.view(float)*2**23).astype('<i4')
check(abs(b).max()<=2**18 and abs(v).max()<=2**23,'integer range')
P('modes.bin').write_bytes(b.tobytes()+v.tobytes())
f=Figure(1,1.)
t=f.text;bar=f.box
fg='EDF4FA';mut='A1B5CA';cold='4BE5F8';warm='FF9043';rule='273C50'
t(54,25,'Spin and motion',34,fg,True)
t(351,37,'TWO-MODE OSCILLATOR',16,mut,True)
t(842,32,'Spin gap   '+str(gap),21,fg,True)
t(1033,35,'Time',18,mut)
bar(54,77,1172,2,rule)
t(64,99,'X readout',22,fg,True); t(575,103,'Spin along the coupling axis',17,mut,False,'right')
t(703,99,'Z readout',22,fg,True);t(1215,103,'Spin along the preparation axis',17,mut,False,'right')
bar(639,98,2,534,rule)
for left in (65,703):
    for x,s in [(left-2,1),(left+512,-1)]:
        for y,h in [(130,1),(644,-1)]:
            bar(x,y if h==1 else y-15,2,17,'46586A')
            bar(x if s==1 else x-15,y,17,2,'46586A')
bar(62,675,14,14,cold);t(86,675,'Positive',17,fg)
bar(194,675,14,14,warm);t(218,675,'Negative',17,fg)
bar(346,675,14,14,'F6F4F0');t(370,675,'Balanced',17,fg)
t(1217,675,'Brightness follows the square root of position density',17,mut,False,'right')
end=len(f.drawing)
for i in range(161):
    t(1208,31,f'{i/160:.3f} T',22,fg,True,'right')
def table(x,typ,name):
    return 'static const '+typ+' '+name+'[]={'+','.join(str(int(v)) for v in x)+'};'
col=np.rint(np.stack([np.interp(np.arange(257),[0,128,256],y) for y in [[255,246,75],[144,244,229],[67,240,248]]],axis=1)).astype(int)
light=np.rint(255*np.minimum(1,np.sqrt(np.pi*np.arange(32768)/65536)))
srcs=[P('screen.c').read_text().split('static void show')[0],
      '__asm__(".global _start\\n_start:\\n andq $-16,%rsp\\n call draw\\n ud2\\n");',
      P('graph.c').read_text().split('static void disc')[0],*f.data,
      'static void labels(void){',*f.drawing[:end],'}',
      'static void tick(int i){switch(i){',*[f'case {i}: {line} break;' for i,line in enumerate(f.drawing[end:])],'}}',
      table(col@np.array([65536,256,1]),'Pixel','palette'),table(light,'unsigned char','light'),
      table(indices,'int','which'),f'#define FRAMES {len(indices)}',P('oscillator.c').read_text()]
P('scene.c').write_text('\n'.join(srcs),encoding='ascii')
print('prepared',gap,indices[0],indices[-1],len(indices),P('modes.bin').stat().st_size)
