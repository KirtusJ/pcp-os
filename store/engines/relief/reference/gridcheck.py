"""Independent full-spin split evolution in coordinate space. No Fock truncation."""
from evolve import np,check,spatial,fft2,ifft2,fftfreq,json,Path
from scipy.fft import fft
from scipy.signal import resample
from scipy.special import roots_hermitenorm
def run(sub):
    n=128;dx=20/n
    q=np.arange(-n//2,n//2)*dx
    p=2*np.pi*fftfreq(n,dx)
    t=1/(64*sub)
    pat=np.zeros((2,n,n),complex)
    pat[0]=np.exp(-.5*(q[:,None]**2+q**2))/np.sqrt(np.pi)
    pre=np.exp(-.5j*t*((q[:,None]**2+2*q**2-3)/2+2*np.arange(2)[:,None,None]))
    drift=np.exp(-1j*t*(p[:,None]**2+2*p**2)/2)
    a=t*(2.5*p[:,None]+3.2*p)
    for j in range(202*sub):
        if j==0 or j>=200*sub:
            theta=a*min(1,(202*sub-j-.5)/(2*sub))
            same=drift*np.cos(theta);flip=-1j*drift*np.sin(theta)
        v=fft2(pre*pat)
        pat=pre*ifft2(same*v+flip*v[::-1])
    diff=float(dx*np.linalg.norm(pat-spatial(np.load('evolution.npy')[-1],q)))
    g,w=roots_hermitenorm(40)
    h=lambda u:u*(3-u*u)/2
    m=h(-np.sin(np.pi*(p[:,None]+.1*g)/10))@w/np.sqrt(2*np.pi)
    l=h(np.cos(10*(q[:,None]+.1*g)))@w/np.sqrt(2*np.pi)
    def vector(state,response):
        u,v=state
        r=u.conj()*v
        return np.array([np.sum(response[:,None]*arr) for arr in [2*r.real,2*r.imag,abs(u)**2-abs(v)**2]])*dx**2
    A=vector(fft(pat,axis=1,norm='ortho'),m)
    raw=vector(pat,l)
    # The cubic contains cos(30x), folded by the coarse observation mesh.
    q2=np.arange(-n*2,n*2)*dx/4
    l2=h(np.cos(10*(q2[:,None]+.1*g)))@w/np.sqrt(2*np.pi)
    B=vector(resample(pat,4*n,axis=1),l2)/4
    S=2*(3*A[0]+B[2])/np.sqrt(10)
    out=dict(aliased=float(raw[2]),steps=202*sub,error=diff,P=A.tolist(),X=B.tolist(),chsh=float(S))
    print(out,flush=True)
    return out
out=[run(k) for k in [4,8,16]]
check(out[-1]['error']<5.e-5 and abs(out[-1]['chsh']-2.0580925)<1.e-4,'grid test')
Path('gridcheck.json').write_text(json.dumps(out,indent=2)+'\n')
