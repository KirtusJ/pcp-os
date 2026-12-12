"""Small Python compiler for native, tiled PCP-OS research figures."""
from pathlib import Path
from PIL import ImageFont
import math,os
class Figure:
    def __init__(self,steps,dt):
        if not 1<=steps<=2400: raise ValueError('sample count')
        self.steps=steps
        self.dt=dt
        self.drawing=[];self.data=[];self.sim=[]
    def box(self,x,y,w,h,color):
        self.drawing.append(f'bar({x},{y},{w},{h},0x{color});')
    def text(self,x,y,s,sz,color,bold=False,align='left'):
        fn=('segoeuib.ttf' if bold else 'segoeui.ttf')
        font=ImageFont.truetype(str(Path(os.environ.get('PLOT_FONTS','C:/Windows/Fonts'))/fn),sz*2)
        m=font.getmask(s,mode='L')
        w,h=m.size
        a=bytes(m)
        if w%2:a=b''.join(a[i:i+w]+b'\0' for i in range(0,len(a),w));w+=1
        if h%2:a+=bytes(w);h+=1
        left=x-{'left':0,'center':w//4,'right':w//2}[align]
        if left<0 or left+w//2>1920 or y<0 or y+h//2>1080:raise ValueError(s)
        name='glyph'+str(len(self.data))
        self.data.append(f'static const unsigned char {name}[]={{'+','.join(map(str,a))+'};')
        self.drawing.append(f'label({left},{y},{w},{h},0x{color},{name});')
    def harmonic(self,pairs):
        # sum Re(a exp(i f t)), bounded normalized display coordinates
        if not 1<=len(pairs)<=32 or sum(abs(a) for f,a in pairs)>2:raise ValueError('coefficient range')
        id=len(self.sim)
        if id>7:raise ValueError('too many curves')
        waves=[]
        for f,a in pairs:
            z=[math.cos(f*self.dt),math.sin(f*self.dt),a.real,a.imag]
            waves.append('{'+','.join(str(round(b*1.e9)) for b in z)+'}')
        self.data.append('static const Wave wave'+str(id)+'[]={'+','.join(waves)+'};')
        self.sim.append(f'simulate({id},{self.steps},wave{id},{len(waves)});')
        return id
    def plot(self,id,x,w,y,h,r,color):
        self.drawing.append(f'lineplot({id},{self.steps},{x},{w},{y},{h},{r},0x{color});')
    def marker(self,id,i,x,y,h,r,color):
        if not 0<=i<=self.steps:raise ValueError(i)
        self.drawing.append(f'point({id},{i},{x},{y},{h},{r},0x{color});')
    def build(self):
        src=[Path(k+'.c').read_text() for k in ['screen','graph']]
        src+=self.data+['static void paint(void){']+self.drawing+['}','void draw(void){start(1920,1080);']+self.sim
        src += [f'dump({len(self.sim)},{self.steps});',
            'scale=1;ox=oy=0;paint();show(0);scale=2;',
            'for(int k=0;k<4;k++){ox=(k%2)*1920;oy=(k/2)*1080;paint();show(k+1);}stop(0);}']
        Path('scene.c').write_text('\n'.join(src)+'\n',encoding='ascii')
