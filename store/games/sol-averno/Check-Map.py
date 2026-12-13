"""Compare the compiled GPS with independent all-pairs paths. Developer check, Windows x64."""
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
pub unsafe extern "C" fn network(tag:i32,i:usize,j:usize,buf:*mut i32)->usize{
    use island::*;
    if tag==0{*buf=N as i32;return E}
    if tag==1{let p=node(i);*buf=p.0;*buf.add(1)=p.1;return 2}
    if tag==2{let p=link(i);*buf=p.0 as i32;*buf.add(1)=p.1 as i32;return 2}
    let way=route(node(i),node(j));
    for (k,a) in way.iter().enumerate(){*buf.add(k*2)=a.0;*buf.add(k*2+1)=a.1;}
    way.len()
}
''')
    lib=scratch/'routes.dll'
    subprocess.run([rust,'--edition=2021','--target=x86_64-pc-windows-msvc','--crate-type','cdylib','-Copt-level=2','-Cpanic=abort','-Ccodegen-units=1','-Clinker-flavor=lld-link','-Clinker='+str(lld),'-Clink-arg=/NOENTRY','-Clink-arg=/NODEFAULTLIB','-Cstrip=symbols',str(scratch/'src/windows.rs'),'-o',str(lib)],check=True)
    dll=ctypes.CDLL(str(lib))
    try:
        call=dll.network
        call.argtypes=[ctypes.c_int,ctypes.c_size_t,ctypes.c_size_t,ctypes.POINTER(ctypes.c_int)]
        call.restype=ctypes.c_size_t
        v=(ctypes.c_int*2)()
        m=call(0,0,0,v);n=v[0]
        def pair(tag,i):
            call(tag,i,0,v)
            return tuple(v)
        nodes=[pair(1,i) for i in range(n)]
        edges=[pair(2,i) for i in range(m)]
        index={p:i for i,p in enumerate(nodes)}
        check(len(index)==n,'duplicate position')
        dist=[[0 if i==j else math.inf for i in range(n)] for j in range(n)]
        def length(a,b):
            x,y=nodes[a];u,v=nodes[b]
            return math.isqrt((x-u)**2+(y-v)**2)
        for i,j in edges:
            check(dist[i][j]==math.inf,'self-edge or duplicate')
            dist[i][j]=dist[j][i]=length(i,j)
        direct=[row.copy() for row in dist]
        for k in range(n):
            for i in range(n):
                for j in range(n):
                    dist[i][j]=min(dist[i][j],dist[i][k]+dist[k][j])
        buf=(ctypes.c_int*(2*n+32))()
        for i in range(n):
            for j in range(n):
                count=call(3,i,j,buf)
                ids=[index[(buf[2*r],buf[2*r+1])] for r in range(count)]
                check(ids[0]==i and ids[-1]==j,(i,j,ids))
                cost=sum(direct[x][y] for x,y in zip(ids,ids[1:]))
                check(math.isfinite(cost) and cost==dist[i][j],(i,j,ids,cost,dist[i][j]))
        result=dict(vertices=n,links=m,directed_pairs=n*n,distinct_endpoint_pairs=n*(n-1),total_street_cm=sum(length(i,j) for i,j in edges),diameter_cm=max(map(max,dist)),graph_sha256=sha256(repr((nodes,edges)).encode()).hexdigest(),mismatches=0)
        print(json.dumps(result,indent=2))
    finally:
        _ctypes.FreeLibrary(dll._handle)
