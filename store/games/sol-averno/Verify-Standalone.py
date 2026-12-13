"""Developer QA only. Play requires the EXE alone. Pillow checks optional PCP-OS evidence."""
from pathlib import Path
import argparse,hashlib,json,os,shutil,struct,subprocess,tempfile
sha=lambda b: hashlib.sha256(b).hexdigest()
def require(ok,message):
    if not ok: raise RuntimeError(message)
def imports(data):
    u=lambda off:struct.unpack_from('<I',data,off)[0]
    s=lambda off:struct.unpack_from('<H',data,off)[0]
    pe=u(60)
    require(data[pe:pe+4]==b'PE\0\0' and s(pe+4)==0x8664 and s(pe+24)==0x20b and s(pe+92)==2,'expected Windows x64 GUI')
    sections=[pe+24+s(pe+20)+40*i for i in range(s(pe+6))]
    def offset(rva):
        for h in sections:
            i=rva-u(h+12)
            if 0<=i<u(h+16):return i+u(h+20)
        raise ValueError('bad image offset')
    j=offset(u(pe+144))
    names=[]
    while u(j+12):
        k=offset(u(j+12))
        names.append(data[k:data.index(0,k)].decode('ascii').lower())
        j+=20
    require(not u(pe+24+112+13*8),'unexpected delayed imports')
    require(set(names)=={x+'.dll' for x in ['kernel32','user32','gdi32','winmm','xinput1_4','msvcrt']},names)
    return sorted(names)
def run(exe,guest,audio):
    data=exe.read_bytes()
    result=dict(binary=exe.name,sha256=sha(data),bytes=len(data),imports=imports(data),checks={})
    with tempfile.TemporaryDirectory(prefix='Sol Averno QA ') as root:
        test=Path(root)/'Sol Averno.exe'
        shutil.copyfile(exe,test)
        env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','WINDIR','TEMP','TMP','USERPROFILE','LOCALAPPDATA','APPDATA','SYSTEMDRIVE','COMSPEC')}
        env['PATH']=str(Path(os.environ['WINDIR'])/'System32')+';'+os.environ['WINDIR']
        for mode in ['--check','--check-loop']+(['--check-audio'] if audio else [])+['--capture']:
            require(list(Path(root).iterdir())==[test],'unexpected runtime files')
            rc=subprocess.run([test,mode],cwd=root,env=env,timeout=90).returncode
            result['checks'][mode]=rc
            require(rc==0,(mode,rc))
        require(sha(test.read_bytes())==result['sha256'],'EXE changed')
        for frame in ('Tape','Stopped'):
            raw=(Path(root)/(frame+'.bgra')).read_bytes()
            require(len(raw)==1920*1080*4,'frame length')
            result[frame+'_bgrx_sha256']=sha(raw)
        if guest:
            from PIL import Image,ImageChops
            rgb=Image.frombytes('RGB',(1920,1080),(Path(root)/'Tape.bgra').read_bytes(),'raw','BGRX')
            ref=Image.open(guest/'Tape.png').convert('RGB')
            log=(guest/'serial.log').read_text(errors='replace')
            for item in ('SOL BRIDGES driven 14 directional crossings','SOL COUNCIL PASS 4 stations 9 circles 1 council','SOL CITY PASS','SOL SPIRE PASS 31 buildings 1 lobby','SOL LAP ticks 1367 travel cm 28039 end x 226 z 2798','SOL VALET ticks 782 end x 12049 z 7735','SOL CITY IMPULSES PASS','SOL FOOT PASS','SOL QUESTS PASS','SOL VEHICLE PASS 120 Hz, five drives, full stop','SOL TAPE DONE','SolAverno ended DONE: exit 0'):
                require(item in log,item)
            require(ref.size==rgb.size and ImageChops.difference(ref,rgb).getbbox() is None,'final frame mismatch')
            views={}
            for i,tag in enumerate('123456789ABCDEFGHIJ',1):
                native=Image.frombytes('RGB',(1920,1080),(Path(root)/('World'+tag+'.bgra')).read_bytes(),'raw','BGRX')
                ref=Image.open(guest/f'{2*i:02}-scene.png').convert('RGB')
                bounds=ImageChops.difference(native,ref).getbbox()
                require(ref.size==native.size and bounds is None,('world frame mismatch',tag,bounds))
                views[tag]=sha(native.tobytes())
            require(len(set(views.values()))==len(views)==19,'repeated captures')
            result['matching_world_rgb_sha256']=views
            result.update(guest_run=guest.name,identical_final_rgb_pixels=1920*1080,common_rgb_sha256=sha(rgb.tobytes()))
        rc=subprocess.run([test,'--capture'],cwd=root,env=env,timeout=90).returncode
        require(rc==30,'must refuse to overwrite existing captures')
        result['capture_refuses_overwrite']=True
    return result
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('exe',type=Path)
    parser.add_argument('--guest',type=Path)
    parser.add_argument('--audio',action='store_true')
    a=parser.parse_args()
    print(json.dumps(run(a.exe,a.guest,a.audio),indent=2))
