"""Inspect the actual Rust geometry, including tire radius, orientation and pool use.
Run python -B -O Check-Geometry.py [rustc.exe]. Compiles only in a temporary folder.
"""
import json,struct,hashlib,sys,shutil,ctypes,tempfile,_ctypes
from pathlib import Path
base=Path(__file__).resolve().parent
root=Path(sys.argv[2]).resolve() if len(sys.argv)>2 else base
def check(q,msg):
    if not q:raise ValueError(msg)
def minus(x,y):return tuple(a-b for a,b in zip(x,y))
def cross(u,v):return tuple(u[i-2]*v[i-1]-u[i-1]*v[i-2] for i in range(3))
def dot(u,v):return sum(a*b for a,b in zip(u,v))
def topology(vs,faces):
    # Join coincident position seams for this diagnostic. Decorative parts can touch.
    from collections import defaultdict, Counter
    edges=Counter()
    parent=list(range(len(faces)))
    index={}
    def find(i):
        while i!=parent[i]:
            parent[i]=parent[parent[i]]
            i=parent[i]
        return i
    volumes=[]
    for i,f in enumerate(faces):
        a,b,c=[vs[j] for j in f]
        volumes.append(dot(a,cross(b,c)))
        for u,v in ((a,b),(b,c),(c,a)):
            e=tuple(sorted((u,v)))
            parent[find(i)]=find(index.setdefault(e,i))
            edges[u,v]+=1
    components=defaultdict(int)
    for i,vol in enumerate(volumes):components[find(i)]+=vol
    return dict(parts=len(components),negative_volumes=[v for v in components.values() if v<0],
                unpaired=sum(abs(edges[u,v]-edges[v,u]) for u,v in index),
                nonmanifold=sum(edges[u,v]+edges[v,u]>2 for u,v in index))

def inspect(lib):
    ptr=(ctypes.c_size_t*6)()
    lib.parts.argtypes=[ctypes.c_int,ctypes.POINTER(ctypes.c_size_t)]
    lib.parts.restype=None
    lib.parts(-1,ptr)
    count,vm,tm,partlimit,cv,ct=ptr
    sizes=[];errors=[];hashes=[];shapes={}
    for i in range(count):
        lib.parts(i,ptr)
        a,n,b,m,r,closed=ptr
        check(n%9==m%6==0 and n>0 and m>0 and n<=9*partlimit,(i,n,m))
        vb=ctypes.string_at(a,n); tri=ctypes.string_at(b,m)
        hashes.append(hashlib.sha256(vb+tri).hexdigest())
        vs=[p[:3] for p in struct.iter_unpack('<hhhbbb',vb)]
        faces=list(struct.iter_unpack('<HHH',tri))
        sizes.append((len(vs),len(faces)))
        check(max(dot(v,v) for v in vs)<=r*r,(i,'radius'))
        total=zero=0
        for f in faces:
            check(max(f)<len(vs),(i,f))
            a,b,c=[vs[j] for j in f]
            prod=cross(minus(b,a),minus(c,a))
            zero+=prod==(0,0,0)
            total+=dot(a,prod)
        if zero:errors.append([i,zero])
        if closed:check(total>0,(i,'inverted'))
        if i<10:
            shapes[str(i)]=dict(vertices=len(vs),triangles=len(faces),bounds_cm=[[min(a),max(a)] for a in zip(*vs)],zero_area=zero,volume6=total,topology=topology(vs,faces))
    check(sum(s[0] for s in sizes)==cv<vm and sum(s[1] for s in sizes)==ct<tm,'pool mismatch')
    ids=[0,1,2,3,4,5,6]+[8,9]*4
    coupe=[sum(sizes[i][j] for i in ids) for j in (0,1)]
    return dict(all_parts=count,pool=[cv,ct],limits=[vm,tm],max_vertices=max(a for a,b in sizes),per_part_limit=partlimit,
                coupe=coupe,details=shapes,zero_area_counts=errors,hashes=hashes)
with tempfile.TemporaryDirectory(prefix='Sol geometry ') as folder:
    p=Path(folder)
    for sub in ['src','data']:shutil.copytree(root/sub,p/sub)
    shutil.copyfile(base/'Probe.py',p/'Probe.py')
    with (p/'src/game.rs').open('a') as f:f.write(r'''
#[no_mangle]
pub unsafe extern "C" fn parts(i:i32,p:*mut usize){
    ensure_cooked();
    let x=if i<0{
        let (v,t)=pool_usage();
        [MESH_COUNT,MAX_POOL_VERTS,MAX_POOL_TRIS,MAX_MESH_VERTS,v,t]
    }else{
        let m=get_mesh(i as usize);
        [m.vertices.as_ptr() as usize,m.vertices.len(),m.indices.as_ptr() as usize,m.indices.len(),m.radius as usize,get_span(i as usize).closed_shell as usize]
    };
    p.copy_from_nonoverlapping(x.as_ptr(),6);
}
''')
    sys.path.insert(0,folder)
    from Probe import lib
    try:print(json.dumps(inspect(lib),indent=2))
    finally:_ctypes.FreeLibrary(lib._handle)
