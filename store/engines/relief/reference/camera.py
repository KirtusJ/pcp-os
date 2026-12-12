from pathlib import Path as P
import numpy as np,hashlib,sys,json,subprocess
from renderer import Figure
from evolve import check
work=P('exposures');work.mkdir(exist_ok=True)
d=json.loads(P('flight.json').read_text())
src=P('events.bin').read_bytes()
check(hashlib.sha256(src).hexdigest()==d['event_sha'] and len(src)==97*12000*4,'events')
(work/'modes.bin').write_bytes(src)
f=Figure(1,1.);t=f.text;b=f.box
t(43,22,'Free expansion',29,'E9F3FF',True)
t(302,33,'SIMULATED DETECTIONS',14,'8BA6BC',True)
t(970,30,'Time of flight',18,'A7B6C4')
b(44,69,1192,1,'213443')
b(44,666,1192,1,'213443')
t(43,684,'12,000 trials per exposure',16,'A7B6C4')
b(560,685,12,12,'32CCF8');t(581,684,'Z positive',16,'D9E5EF')
b(689,685,12,12,'FFA262');t(710,684,'Z negative',16,'D9E5EF')
b(1138,691,96,2,'AEC4D8')
b(1138,687,2,10,'AEC4D8');b(1232,687,2,10,'AEC4D8')
t(1118,684,'2 units',16,'A7B6C4',False,'right')
end=len(f.drawing)
for r in d['rows']:
    t(1235,22,format(r['t'],'.3f'),26,'E9F3FF',True,'right')
    t(295,684,str(r['outside'])+' outside view',16,'A7B6C4')
s=P('oscillator.c').read_text()
native=P('screen.c').read_text()
lut=np.rint(255*np.exp(-np.arange(33)/2.8))
pieces=[native.split('static void show')[0],native.split('}\n')[-1],P('graph.c').read_text().split('static void disc')[0],
        s[s.index('static void flip'):s.index('void draw')],*f.data,
        'static const int shape[]={'+','.join(map(str,map(int,lut)))+'};',
        'static void labels(void){',*f.drawing[:end],'}','static void stamp(int i){switch(i){',
        *['case '+str(i)+': '+''.join(f.drawing[end+2*i:end+2*i+2])+'break;' for i in range(97)],'}}',
        P('detector.c').read_text()]
(work/'scene.c').write_text('\n'.join(pieces))
if len(sys.argv)>1:
    subprocess.run([sys.executable,'-B',str(P('capture.py').resolve()),str(P(sys.argv[1]).resolve()),'frames','detector'],cwd=work,check=True)
