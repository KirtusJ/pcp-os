"""Isolated Windows/QEMU adapter, guest-acknowledged frame capture."""
from pathlib import Path as P
import sys,tempfile,uuid,socket,subprocess,shutil,time,json,re,hashlib
from PIL import Image
import numpy as np
coef=np.arange(1,1280*720+1,dtype=np.uint32).reshape(720,1280)
here=P.cwd();workspace=P(sys.argv[1]).resolve()
sys.path.insert(0,str(workspace/"work/pcp-directors"))
import supervise as sv
out=here/sys.argv[2];out.mkdir(exist_ok=True)
tag=sys.argv[3]
def read_ppm(path):
    with Image.open(path) as im:
        a=np.array(im,dtype=np.uint32)
    if a.shape!=(720,1280,3):return None,0
    pix=a@np.array([65536,256,1],dtype=np.uint32)
    # Plain pixel checksum in guest verified independently below.
    return a.astype(np.uint8),pix
with tempfile.TemporaryDirectory(dir=workspace/"work") as work:
    root=P(work);sv.HERE=root
    shutil.copyfile('scene.c',root/'research_guest.c')
    disk,elf=sv.build(root)
    cfg=json.loads((sv.VM/'current.json').read_bytes())['command']
    with socket.socket() as s:
        s.bind(('127.0.0.1',0));port=s.getsockname()[1]
    uid=str(uuid.uuid4())
    for k,v in [('-display','none'),('-name','Spin and motion'),('-uuid',uid),
                ('-qmp',f'tcp:127.0.0.1:{port},server=on,wait=off'),
                ('-device','VGA,vgamem_mb=32,xres=1920,yres=1080')]:
        cfg[cfg.index(k)+1]=v
    cfg=[a.replace(str(sv.VM/'pcp-research.raw'),str(disk)) for a in cfg]
    shutil.copy(sv.VM/'firmware/edk2-i386-vars.fd',root/'vars.fd')
    state=dict(port=port,uuid=uid)
    with (root/'err').open('wb') as log:
        proc=subprocess.Popen(cfg,cwd=root,creationflags=subprocess.CREATE_NO_WINDOW,stdout=log,stderr=log)
        try:
            deadline=time.monotonic()+90
            shots=[];t0=time.monotonic()
            while time.monotonic()<deadline:
                ln=root/'serial.log'
                text=ln.read_text(errors='replace') if ln.is_file() else ''
                hits=re.findall(r'IMAGE (\d+) (\d+)\s',text)
                if len(hits)>len(shots):
                    if len(hits)!=len(shots)+1:raise RuntimeError('missed a frame')
                    index,digest=map(int,hits[-1])
                    for attempt in range(6):
                        time.sleep(.04)
                        sv.qmp(state,'screendump',dict(filename='frame.ppm'))
                        a,pix=read_ppm(root/'frame.ppm')
                        if a is not None and int(np.sum(pix*coef,dtype=np.uint32))==digest:break
                    else:raise RuntimeError(('frame comparison',index,digest,a.shape if a is not None else None))
                    sv.qmp(state,'send-key',{'keys':[{'type':'qcode','data':'spc'}],'hold-time':10})
                    shot=f'{index:03}.png'
                    Image.fromarray(a).save(out/shot,compress_level=1)
                    shots.append(shot);deadline=time.monotonic()+45
                    if len(shots)%20==1:print(tag,shot,round(time.monotonic()-t0,2),flush=True)
                if 'Research ended' in text or proc.poll() is not None:break
                time.sleep(.012)
            if 'Research ended DONE: exit 0' not in text or not shots or elf not in text or sv.MEASURE['kernel']+' (measured; equal' not in text:
                raise RuntimeError(text[-750:]+(root/'err').read_text()[-150:])
            shutil.copyfile(ln,out/(tag+'.log'))
            (out/(tag+'.json')).write_text(json.dumps(dict(kernel=sv.MEASURE['kernel'],elf=elf,source=sv.digest(here/'scene.c'),data=sv.digest(here/'modes.bin'),frames=len(shots),elapsed=time.monotonic()-t0),indent=2))
            print('verified',len(shots),round(time.monotonic()-t0,2))
        finally:
            if proc.poll() is None:proc.terminate()
            proc.wait()
