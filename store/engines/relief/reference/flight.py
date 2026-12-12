"""Ballistic expansion in oscillator length units, with finite shot counts."""
from evolve import basis,np,json,check,Path,hashlib
from scipy.fft import fft2,ifft2,fftfreq
# The spin is read along Z. Both components are retained until sampling.
def direct(c,t,q):
    # Free propagation of each Hermite function by the exact scaling identity.
    def modes(s,n):
        w=np.hypot(1,s)
        return (basis(q/w,n)/np.sqrt(w)*np.exp(1j*(q/w)**2*s/2)
                *np.exp(-1j*(np.arange(n)[:,None]+.5)*np.arctan(s)))
    x=modes(t,len(c));y=modes(2*t,c.shape[1])
    m=np.indices(c.shape).sum(axis=0)%2
    return np.array([x.T@(c*(m==j))@y for j in range(2)])
def simulate():
    fn=Path('endpoint.npy')
    check(hashlib.sha256(fn.read_bytes()).hexdigest()==json.loads(Path('residual.json').read_text())['endpoint'],'endpoint')
    v=np.load(fn)
    c=(v[...,0]+1j*v[...,1])/2**34
    c/=np.linalg.norm(c)
    # The grid spans 40 units. Refinement is used to test convergence at the endpoints.
    dx=40/768;q=np.arange(-384,384)*dx
    p=2*np.pi*fftfreq(len(q),dx)
    init=direct(c,0,q)
    fft=fft2(init)
    rng=np.random.default_rng(4559971)
    out=[];frames=[]
    for k,t in enumerate(np.linspace(0,1.25,97)):
        psi=direct(c,t,q)
        mass=(abs(psi)**2*dx**2)
        check(abs(mass.sum()-1)<1e-5,'propagation lost norm')
        row={'t':float(t),'z':float(mass[0].sum()-mass[1].sum()),'x2':float(mass.sum(axis=(0,2))@(q**2))}
        if k%24==0:
            f=ifft2(fft*np.exp(-.5j*t*(p[:,None]**2+2*p**2)))
            row['complex_error']=float(np.linalg.norm(f-psi)*dx)
            check(row['complex_error']<1.e-4,'free FFT')
            print(k,row,flush=True)
        # Draw independently prepared position and spin outcomes. Pixel size 1/48.
        spin,i,j=np.unravel_index(np.searchsorted(np.cumsum(mass.ravel()),rng.random(12000)*mass.sum()),mass.shape)
        x,y=(np.rint(48*(q[m]+rng.normal(0,.06,len(i)))).astype(int) for m in [i,j])
        x+=640;y=368-y
        inside=(x>=0)&(x<1280)&(y>=78)&(y<658)
        row['recorded']=int(inside.sum());row['outside']=int((~inside).sum())
        # Store a signed one-based detector address. 0 means outside.
        frames.append(np.where(inside,(1-2*spin)*(y*1280+x+1),0).astype('<i4'))
        out.append(row)
    check(np.ptp([r['z'] for r in out])<1e-5,'Z conservation')
    Path('events.bin').write_bytes(np.stack(frames).tobytes())
    result=dict(seed=4559971,shots=12000,grid=768,sigma=.06,event_sha=hashlib.sha256(Path('events.bin').read_bytes()).hexdigest(),rows=out)
    Path('flight.json').write_text(json.dumps(result,indent=2)+'\n')
if __name__=='__main__':simulate()
