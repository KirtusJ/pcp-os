"""Evolve two coupled oscillator modes and a spin, with no intermediate read."""
from pathlib import Path
import numpy as np, json, hashlib
from scipy.sparse import eye,diags,kron
from scipy.sparse.linalg import expm_multiply
from scipy.special import gammaln
from scipy.fft import fft2,ifft2,fftfreq
L=np.array([2.5,3.2]); O=np.array([1.,2.])
TIMES=np.linspace(0,2*np.pi,161)
def check(ok,label):
    if not ok:raise ArithmeticError(label)
def evolve(nx,ny,gap):
    # The even sector of Z times joint oscillator parity has one spin per site.
    i,j=np.indices((nx,ny))
    H=diags((i+2*j+gap*((i+j)%2)).ravel(),format='csr',dtype=complex)
    for a,n in enumerate([nx,ny]):
        v=1j*L[a]*np.sqrt(np.arange(1,n)/2)
        p=diags([v,-v],[-1,1])
        H+=kron(p,eye(ny),format='csr') if a==0 else kron(eye(nx),p,format='csr')
    check((H-H.getH()).nnz==0,'Hermiticity')
    psi=np.zeros(nx*ny,complex);psi[0]=1
    states=expm_multiply(-1j*H,psi,start=0,stop=TIMES[-1],num=len(TIMES))
    norm=np.sum(abs(states)**2,axis=1)
    energy=(states.conj()*(H@states.T).T).sum(1)
    out=states.reshape(-1,nx,ny)
    edge=np.sum(abs(out[:,-1])**2,axis=1)+np.sum(abs(out[:,:,-1])**2,axis=1)
    z=np.sum(abs(out)**2*(1-2*((i+j)%2)),axis=(1,2))
    return out,dict(nx=nx,ny=ny,gap=gap,max_norm_error=float(max(abs(norm-1))),
        max_energy_drift=float(max(abs(energy))),max_outer_mass=float(max(edge)),
        Z_at_half=float(z[80]),Z_at_end=float(z[-1]),return_fidelity=float(abs(out[-1,0,0])**2))
def product(nx,ny):
    alpha=(L/O)/np.sqrt(2)*(1-np.exp(-1j*TIMES[:,None]*O))/1j
    phase=np.sum((L/O)**2/2*(TIMES[:,None]*O-np.sin(TIMES[:,None]*O)),axis=1)
    def coeff(a,n):
        k=np.arange(n)
        return a[:,None]**k*np.exp(-.5*(abs(a[:,None])**2+gammaln(k+1)))
    return np.exp(1j*phase[:,None,None])*coeff(alpha[:,0],nx)[:,:,None]*coeff(alpha[:,1],ny)[:,None,:]
def basis(q,n):
    v=[np.pi**(-.25)*np.exp(-q*q/2)]
    if n>1:v.append(np.sqrt(2)*q*v[0])
    for k in range(1,n-1):
        v.append(np.sqrt(2/(k+1))*q*v[k]-np.sqrt(k/(k+1))*v[k-1])
    return np.array(v)
def spatial(C,q):
    i,j=np.indices(C.shape)
    x,y=basis(q,len(C)),basis(q,C.shape[1])
    return np.stack([x.T@(C*((i+j)%2==s))@y for s in (0,1)])
def coordinates(C,gap,nstep,n=128):
    # Independent full two-component wavefunction on a periodic square.
    q=np.arange(-n//2,n//2)*20/n
    step=20/n;tau=2*np.pi/nstep
    x,y=np.meshgrid(q,q,indexing='ij')
    p,k=np.meshgrid(2*np.pi*fftfreq(n,step),2*np.pi*fftfreq(n,step),indexing='ij')
    psi=np.zeros((2,n,n),complex);psi[0]=np.exp(-(x*x+y*y)/2)/np.sqrt(np.pi)
    # Symmetric potential / kinetic / potential. Subtract both zero points.
    half=np.exp(-.5j*tau*((x*x+2*y*y-3)/2+gap*np.arange(2)[:,None,None]))
    motion=np.exp(-1j*tau*(p*p+2*k*k)/2)
    a=tau*(L[0]*p+L[1]*k)
    same=motion*np.cos(a);swap=-1j*motion*np.sin(a)
    err=[]
    for i in range(nstep):
        v=fft2(half*psi)
        psi=half*ifft2(same*v+swap*v[::-1])
        if (i+1)%(nstep//8)==0:
            V=spatial(C[(i+1)*160//nstep],q)
            err.append(float(np.linalg.norm(psi-V)*step))
    return dict(nstep=nstep,grid=n,max_complex_L2=max(err),errors=err)
if __name__=='__main__':
    tests={}
    for gap in [0,2]:
        coarse,a=evolve(52,36,gap)
        states,b=evolve(68,48,gap)
        delta=states.copy();delta[:,:52,:36]-=coarse
        e=float(np.linalg.norm(delta.reshape(161,-1),axis=1).max())
        rec=dict(coarse=a,production=b,max_truncation_delta=e)
        print(gap,rec,flush=True)
        check(max(b['max_norm_error'],b['max_energy_drift'])<2e-10,'invariants')
        check(e<1.e-5,'cutoff')
        if gap==0:
            exact=product(68,48)
            err=float(np.max(np.linalg.norm((exact-states).reshape(161,-1),axis=1)))
            check(err<1.e-8,'coherent reference')
            rec['coherent_error']=err
        else:
            coords=[coordinates(states,2,n) for n in [768,1536,3072]]
            print(coords,flush=True)
            check(coords[-1]['max_complex_L2']<2e-4 and
                  all(3.8<c['max_complex_L2']/d['max_complex_L2']<4.2 for c,d in zip(coords,coords[1:])),'independent FFT')
            rec['coordinate_checks']=coords
        tests[str(gap)]=rec
        np.save(f'coeff{gap}.npy',states,allow_pickle=False)
        rec['coeff_sha256']=hashlib.sha256(Path(f'coeff{gap}.npy').read_bytes()).hexdigest()
    Path('solver.json').write_text(json.dumps(tests,indent=2)+'\n')
