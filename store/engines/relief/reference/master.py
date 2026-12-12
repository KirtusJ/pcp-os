"""Assemble and validate the repaired PCP-OS relief from lossless tiles.

Run from the oscillator folder with finish0 and finish1 capture folders.
Can start during capture. Writes only inside the supplied output folder.
"""
import sys, hashlib, time, json
from pathlib import Path
import numpy as np
from PIL import Image
import imageio_ffmpeg as ff

def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def tile(path):
    until=time.monotonic()+180
    while True:
        try:
            with Image.open(path) as im:
                im.load()
                require(im.size==(1920,1080) and im.mode=='RGB',str(path))
                return im
        except OSError:
            if time.monotonic()>=until:
                raise
            time.sleep(1)

def read(path):
    return json.loads(Path(path).read_bytes())

def main(dest):
    dest.mkdir(parents=True,exist_ok=True)
    movie=dest/'Spin-motion-4K.mp4'
    saved=read('mesh_receipts.json')
    E=digest(Path('evolution.npy'))
    require(E==read('residual.json')['evolution'],'coefficients')
    fields={j:[m,z] for key in ['even','odd'] for j,m,z in saved[key]['fields']}
    require(sorted(fields)==list(range(193)),'archive fields')
    summary=dict(evolution=E,guests=[],samples=[],tiles=772)
    folders=[Path('finish0'),Path('finish1')]
    powers=np.arange(1,1920*1080+1,dtype=np.uint32).reshape(1080,1920)
    rgb=np.array([65536,256,1],dtype=np.uint32)
    thumbs=[]
    screen={}
    options=['-preset','fast','-crf','12','-threads','2','-movflags','+faststart']
    writer=ff.write_frames(str(movie),(3840,2160),fps=24,codec='libx264',quality=None,
        macro_block_size=1,output_params=options)
    writer.send(None)
    try:
        for i in range(193):
            pic=Image.new('RGB',(3840,2160))
            for j in range(4):
                k=4*i+j
                part=tile(folders[i%2]/'frames'/f'{k:03}.png')
                arr=np.asarray(part,dtype=np.uint32)
                screen[k]=int(np.sum((arr@rgb)*powers,dtype=np.uint32))
                pic.paste(part,(1920*(j%2),1080*(j//2)))
            if i in (0,10,48,96,101,144,192):
                pic.save(dest/f'Sample-{i:03}.png',compress_level=4)
            if i in (10,101,192) and Path('border5/frames').is_dir():
                for j in range(4):
                    x,y=1920*(j%2),1080*(j//2)
                    ref=tile(Path('border5/frames')/f'{4*i+j:03}.png')
                    require(pic.crop((x,y,x+1920,y+1080)).tobytes()==ref.tobytes(),'pilot')
            raw=pic.tobytes()
            summary['samples'].append(hashlib.sha256(raw).hexdigest())
            small=np.asarray(pic.resize((240,135),Image.Resampling.BOX))
            for _ in range(12 if i==0 else 37 if i==192 else 1):
                writer.send(raw)
                thumbs.append(small)
            if i%32==0:
                print('encoded',i,flush=True)
    finally:
        writer.close()
    require(len(set(summary['samples']))==193 and len(thumbs)==240,'count')
    expected=read(dest/'stripes.json')
    for r,folder in enumerate(folders):
        info=read(folder/'frames/native.json')
        require(info['data']==saved[['even','odd'][r]]['meta']['data']==digest(folder/'modes.bin'),'inputs')
        require(info['source']==digest(folder/'scene.c'),'guest source')
        require(info['kernel']==saved['even']['meta']['kernel'],'kernel')
        log=(folder/'frames/native.log').read_text(errors='replace')
        require('Research ended DONE: exit 0' in log and info['elf'] in log,'guest')
        def rows(tag):
            return [list(map(int,t.split()[1:])) for t in log.splitlines() if t.startswith(tag+' ')]
        indices=range(r,193,2)
        require(rows('FIELD')==[[i,*fields[i]] for i in indices],'fields')
        require(rows('STRIPE')==[[i,expected[i]] for i in indices],'stripes')
        images=[[k,screen[k]] for i in indices for k in range(4*i,4*i+4)]
        require(rows('IMAGE')==images and info['frames']==len(images),'screens')
        summary['guests'].append(dict(meta=info,images=images,stripes=rows('STRIPE'),fields=rows('FIELD')))
    stream=ff.read_frames(str(movie),output_params=['-vf','scale=240:135:flags=area'])
    meta=next(stream)
    require(meta['source_size']==(3840,2160) and meta['fps']==24,'format')
    err=[]
    for k,raw in enumerate(stream):
        arr=np.frombuffer(raw,dtype=np.uint8).reshape(135,240,3)
        err.append(float(abs(arr.astype(int)-thumbs[k]).mean()))
    require(len(err)==240 and max(err)<4,'decoded frames')
    summary.update(playback_frames=len(err),fps=24,max_thumbnail_mae=max(err),ffmpeg=ff.get_ffmpeg_version(),
        options=options,movie_sha256=digest(movie))
    (dest/'render.json').write_text(json.dumps(summary,indent=1)+'\n',encoding='utf8')
    print(summary['movie_sha256'],len(err),max(err))

if __name__=='__main__':
    main(Path(sys.argv[1]))
