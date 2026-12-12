"""Cross-check the native 4K mesh statistics against the source wavefunctions."""
from evolve import check,Path,np,json,hashlib,basis
q=(np.arange(512)-255.5)*11.2/512
x=basis(q,68).T;y=basis(q,48)
a=np.load('evolution.npy',allow_pickle=False)
records={};stripes={}
for par,name in enumerate(['even','odd']):
    p=Path(name)
    if not p.exists():p=Path('receipts')/name
    receipt=json.loads((p/'frames/native.json').read_text())
    if (p/'scene.c').exists():
        for item,ref in [('scene.c','source'),('modes.bin','data')]:
            check(hashlib.sha256((p/item).read_bytes()).hexdigest()==receipt[ref],ref)
    events=(p/'frames/native.log').read_text().splitlines()
    for line in events:
        if line.startswith('FIELD '):
            _,k,v,z=line.split()
            check(int(k)%2==par,'sequence')
            records[int(k)]=np.array([int(v),int(z)])*(11.2/512)**2/2**47
        if line.startswith('STRIPE '):
            _,k,v=line.split()
            check(int(k)%2==par and int(k) not in stripes,'stripe sequence')
            stripes[int(k)]=int(v)*(11.2/512)**2/2**47
    if (p/'scene.c').exists() and 'STRIPE ' in (p/'scene.c').read_text():
        check(all(j in stripes for j in range(par,193,2)),'missing stripe')
    order=[int(s.split()[1]) for s in events if s.startswith('IMAGE ')]
    check(order==[k*4+j for k in range(par,193,2) for j in range(4)] and len(order)==receipt['frames'],'tile sequence')
check(len(records)==193 and (not stripes or set(stripes)==set(records)),'incomplete fields')
errors=[];peak=[];mass=[]
for i,c in enumerate(a):
    f=x@c@y;g=f[::-1,::-1]
    s=.5*(abs(f)**2+abs(g)**2)
    v=np.array([s.sum(),(f.conj()*g).real.sum()])*(11.2/512)**2
    if stripes:check(abs(s[192:320,:].sum()*(11.2/512)**2-stripes[i])<5e-6,'x stripe')
    errors.append(abs(v-records[i]))
    peak.append(float(s.max()));mass.append(float(v[0]))
check(np.max(errors)<5e-6 and max(peak)<100000/2**18,'field error or clipping')
out=dict(meshes=len(records),tiles=4*len(records),max_error_mass_z=np.max(errors,axis=0).tolist(),
         min_display_mass=min(mass),peak=max(peak))
print(out)
Path('fields.json').write_text(json.dumps(out,indent=2)+'\n')
