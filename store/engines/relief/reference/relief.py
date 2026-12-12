"""Compile guest input after physics, residual and independent-solver checks."""
from pathlib import Path as P
import sys,json,hashlib,subprocess,numpy as np
from renderer import Figure
from evolve import basis,check
indices=list(range(*map(int,sys.argv[1:4])))
work=P(sys.argv[4]);work.mkdir(exist_ok=True)
def text(f):return P(f).read_text()
a=json.loads(text('residual.json'))
check(hashlib.sha256(P('evolution.npy').read_bytes()).hexdigest()==a['evolution'],'coefficient hash')
check(a['upper']<.00013 and float(json.loads(text('bell.json'))['nominal'][1:10])>2,'certificate')
check(json.loads(text('gridcheck.json'))[-1]['error']<1.e-5,'independent state')
C=np.load('evolution.npy',allow_pickle=False)[indices]
q=(np.arange(512)-255.5)*11.2/512
B=np.rint(basis(q,68).T*2**18).astype('<i4')
V=np.rint(C.view(float)*2**23).astype('<i4')
check(abs(B).max()<=2**18 and abs(V).max()<=2**23,'integer range')
(work/'modes.bin').write_bytes(B.tobytes()+V.tobytes())
f=Figure(1,1.)
t=f.text;b=f.box
white='F6FAFF';mut='A1B6CB';cyan='51E5E0';orange='FF9263'
t(72,49,'SPIN AND MOTION     /     TWO-MODE OSCILLATOR',17,cyan,True)
t(69,89,'Where the wave packets meet',46,white,True)
t(72,163,'Height follows the square root of position density. Color shows the local Z spin balance.',20,mut)
t(1846,49,'SIMULATION TIME',16,mut,True,'right')
t(72,953,'Position plane',21,white,True)
t(72,991,'One major division per oscillator unit',16,mut)
t(1847,953,'Spin along Z',21,white,True,'right')
b(1505,991,15,15,cyan);t(1529,990,'Positive',16,mut)
b(1614,991,15,15,'EBE9D6');t(1638,990,'Balanced',16,mut)
b(1740,991,15,15,orange);t(1764,990,'Negative',16,mut)
t(960,980,'x   left to right       /       y   front to back',17,mut,False,'center')
b(72,925,1776,2,'294657')
b(72,207,1776,1,'253C4E')
end=len(f.drawing)
for i in indices:
    t(1846,88,f'{202*i/(192*64):.3f}',45,white,True,'right')
    t(1846,163,'Interaction on' if i<191 else 'Linear release' if i<192 else 'Interaction off',20,mut,False,'right')
    b(72,924,round(1776*i/192),4,cyan)
def table(v,t,name):
    return 'static const '+t+' '+name+'[]={'+','.join(map(str,map(int,v.ravel())))+'};'
def rgb(r):return np.rint(r).astype(int)@np.array([65536,256,1])
colors=np.array([[255,115,66],[249,200,127],[231,235,216],[110,219,222],[37,225,222]])
pal=rgb(np.column_stack([np.interp(np.arange(257),np.arange(5)*64,s) for s in colors.T]))
sky=rgb(np.array([7,13,24])+np.exp(-((np.arange(2160)[:,None]-1210)/625)**2)*np.array([4,11,16]))
y,x=np.mgrid[-96:97,-96:97]
x=x/14;y=y/10
norm=np.sqrt(1+x*x+y*y)
lam=np.maximum(0,(.74+.49*x-.46*y)/norm)
spec=np.maximum(0,(.931+.273*x-.242*y)/norm)**14
light=np.rint(102+139*lam+54*spec+28*(1-1/norm))
height=np.rint(810*np.sqrt(np.pi*np.arange(100001)/2**18))
source=text('oscillator.c')
head=source.split('/* Intensity')[0].replace('#define N 256','#define N 512')
flip=source[source.index('static void flip'):source.index('void draw')].replace('1280*720','1920*1080')
pieces=[text('screen.c').split('static void show')[0],text('screen.c').split('}\n')[-1],
        text('graph.c').split('static void disc')[0],head,flip,*f.data,
        'static void labels(void){',*f.drawing[:end],'}','static void stamp(int i){switch(i){',
        *['case '+str(i)+': '+''.join(f.drawing[end+3*j:end+3*j+3])+'break;' for j,i in enumerate(indices)],'}}',
        table(height,'unsigned short','heights'),table(light,'unsigned short','lights'),
        table(pal,'Pixel','colors'),table(sky,'Pixel','sky'),table(np.array(indices),'int','which'),
        '#define FRAMES '+str(len(indices)),text('relief.c')]
check('_start' in pieces[1],'entry')
(work/'scene.c').write_text('\n'.join(pieces),encoding='ascii')
adapter=text('capture.py').replace('1280*720','1920*1080').replace('720,1280','1080,1920').replace('vgamem_mb=32','vgamem_mb=128')
(work/'take.py').write_text(adapter)
print('prepared',len(indices),flush=True)
if len(sys.argv)>5:
    subprocess.run([sys.executable,'-B','take.py',str(P(sys.argv[5]).resolve()),'frames','native'],cwd=work,check=True)
