"""Record keyboard-only verification routes in the game without editing vehicle states."""
import ctypes, sys, shutil, subprocess, tempfile, _ctypes, json, math
from pathlib import Path
root=Path(__file__).resolve().parent
rust=sys.argv[1] if len(sys.argv)>1 else 'rustc'
tc=Path(subprocess.check_output([rust,'--print','sysroot'],text=True).strip())
def compile_driver():
    (root/'build').mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        p=Path(temp)
        for sub in ['src','data']:shutil.copytree(root/sub,p/sub)
        with (p/'src/game.rs').open('a') as f:f.write(r'''
#[no_mangle] pub unsafe extern "C" fn trace(key:i32,n:i32,buf:*mut i32){
 if key==-1 {island::cook();init();}
 else if key==-2 {init();}
 else if key==-3 { *buf=selftest();return; }
 else if key==-4 { *buf=city::tests(&mut *(&raw mut WORLD));return; }
 else if key==-5 { *buf=buildings::checks(&mut *(&raw mut WORLD)) as i32;return; }
 else { for j in 0..n {step(key as u32,if j==0{key as u32}else{0});} }
 let w=&*(&raw const WORLD);let c=&w.city.car;
 let a=[w.player.x,w.player.s as i32,c.body.yaw,c.body.rate,c.body.speed(),c.rack,c.body.x,c.body.z,w.tick as i32,w.collisions,w.street.struck,w.street.mob.foot as i32,w.quests.active_quest as i32,w.quests.completed as i32,w.city.travel as i32,w.city.yaw,w.player.hull,w.mode,w.gates_cleared,w.city.docket.lessons as i32];
 for (j,u) in a.into_iter().enumerate(){ *buf.add(j)=u; }
}
''')
        lld=tc/'lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe'
        subprocess.run([rust,'--edition=2021','--target=x86_64-pc-windows-msvc','--crate-type','cdylib','-Copt-level=1','-Cpanic=abort','-Clinker-flavor=lld-link','-Clinker='+str(lld),'-Clink-arg=/NOENTRY','-Clink-arg=/NODEFAULTLIB','-Cstrip=symbols',str(p/'src/windows.rs'),'-o',str(root/'build/test-drive.dll')],check=True)
if '--reuse' not in sys.argv:compile_driver()
lib=ctypes.CDLL(str(root/'build/test-drive.dll'))
lib.trace.argtypes=[ctypes.c_int,ctypes.c_int,ctypes.POINTER(ctypes.c_int)]
lib.trace.restype=None
buf=(ctypes.c_int*20)()
def run(key,n=1):
    lib.trace(key,n,buf)
    return list(buf)
run(-1)
def reset():
    run(-2)
    return run(32)
if __name__=='__main__':
    reset()
    for key,n in [(4,65),(8,42),(4096,1),(512,1),(4096,1)]:
        print(run(key,n))
    print("city",run(-4)[0])
    print("building",run(-5)[0])
