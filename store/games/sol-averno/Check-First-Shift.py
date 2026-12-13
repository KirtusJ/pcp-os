"""Replay the induction in the compiled game with input masks only. Developer check, Windows x64."""
from pathlib import Path
import sys,ctypes,subprocess,shutil,json,math,tempfile,_ctypes
from hashlib import sha256
root=Path(__file__).resolve().parent
def check(flag,what):
    if not flag:raise ValueError(what)
rust=sys.argv[1] if len(sys.argv)>1 else "rustc"
tc=Path(subprocess.check_output([rust,'--print','sysroot'],text=True).strip())
lld=tc/'lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe'
with tempfile.TemporaryDirectory(prefix="Port map ") as tmp:
    scratch=Path(tmp)
    for part in ('src','data'):shutil.copytree(root/part,scratch/part)
    with (scratch/'src/game.rs').open('a') as f:f.write(r'''

#[no_mangle]
pub unsafe extern "C" fn visit(key:i32,n:i32,buf:*mut i32){
    if key<0 { island::cook();init(); }
    else {for i in 0..n{step(key as u32,if i==0{key as u32}else{0});}}
    let w=&*(&raw const WORLD);
    let out=[w.player.x,w.player.s as i32,w.city.yaw,w.street.mob.foot as i32,w.city.docket.lessons as i32,w.city.docket.seals as i32,w.tick as i32,w.collisions,w.street.struck,w.gates_cleared,w.city.map as i32,w.city.pin.unwrap_or((0,0)).0,w.city.pin.unwrap_or((0,0)).1];
    for (i,v) in out.into_iter().enumerate(){*buf.add(i)=v;}
}
''')
    lib=scratch/'routes.dll'
    subprocess.run([rust,'--edition=2021','--target=x86_64-pc-windows-msvc','--crate-type','cdylib','-Copt-level=2','-Cpanic=abort','-Ccodegen-units=1','-Clinker-flavor=lld-link','-Clinker='+str(lld),'-Clink-arg=/NOENTRY','-Clink-arg=/NODEFAULTLIB','-Cstrip=symbols',str(scratch/'src/windows.rs'),'-o',str(lib)],check=True)
    dll=ctypes.CDLL(str(lib))
    try:

        call=dll.visit
        call.argtypes=[ctypes.c_int,ctypes.c_int,ctypes.POINTER(ctypes.c_int)]
        call.restype=None
        v=(ctypes.c_int*13)()
        call(-1,0,v)
        states=[]
        def press(key,n=1):
            call(key,n,v)
            states.append(dict(key=key,frames=n,x=v[0],z=v[1],yaw=v[2],foot=v[3],progress=v[4],statements=v[5],tick=v[6],collisions=v[7],struck=v[8],gates=v[9],atlas=v[10],pin=[v[11],v[12]]))
        for k,t in [(32,1),(131072,1),(16,1),(32,1),(4,65),(8,42),(4096,1),(2,14),(260,82),(264,82),(131072,1),(256,1),(32,1),(1,14),(260,275),(2,14),(260,190),(512,1)]:press(k,t)

        check(v[4]==15 and v[5]==1 and v[7]==v[8]==v[9]==0,states[-1])
        induction=states
        states=[]
        for taps in range(1,10):
            press(131072)
            for _ in range(taps):press(256)
            press(32)
            saved=list(v[11:13])
            check(saved != [0,0] and not v[10], saved)
            press(131072)
            check(v[10], "Open map")
            press(32)
            check(list(v[11:13])==saved and not v[10],("pin moved",taps,saved,states[-1]))
        check(len({tuple(s['pin']) for s in states if s['key']==32})==9, "destinations must be distinct")
        print(json.dumps(dict(first_shift=induction,reconfirm_circles=states,preserved=9),indent=2))
    finally:
        _ctypes.FreeLibrary(dll._handle)
