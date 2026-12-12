"""Finite switch-off. Polynomial proposal and integer a posteriori test."""
from pathlib import Path
import math,numpy as np,json,hashlib
from evolve import check
M,N=68,48
U=1<<34
D=1<<24
h=1/64
K=19
def ceiling_norm(a):
    # Nonnegative upper bound on Euclidean norm in integer units.
    v=np.abs(a)
    shift=max(0,int(v.max()).bit_length()-23)
    w=(v+((1<<shift)-1))>>shift
    check(w.size<=10000 and int(w.max())<=1<<23,'norm range')
    return (math.isqrt(int((w*w).sum()))+1)<<shift
def edge(n,num,den):
    # D/2 times h times lambda times sqrt(i/2), rounded down
    return np.array([math.isqrt((D//128*num)**2*i//(2*den**2)) for i in range(1,n+1)],dtype=np.int64)
def move(a,x,y):
    b=np.zeros_like(a)
    b[1:]+=x*a[:-1];b[:-1]-=x*a[1:]
    b[:,1:]+=y*a[:,:-1];b[:,:-1]-=y*a[:,1:]
    return b
def turn(a,diag):
    r=a[...,::-1]*diag
    r[...,1]*=-1
    return r
def certify(path):
    # Check each polynomial using int64. The true equations live on the infinite lattice.
    check(path.shape==(202,K+1,M,N,2) and path.dtype==np.int64,'path')
    check(int(path.min())>=-U and int(path.max())<=U,'coefficient bound')
    X=edge(M,5,2)[:,None,None];Y=edge(N,16,5)[None,:,None]
    i,j=np.indices((M+1,N+1))
    diag=((i+2*j+2*((i+j)%2))*(D//64))[...,None]
    check(max(X.max(),Y.max())<D//4 and diag.max()<3*D,'generator range')
    # Largest residual entry < (K+3+4+4)DU < 2^63.
    check((K+11)*D*U<2**63 and (K+1)*U<2**62,'overflow')
    prev=np.zeros((M,N,2),np.int64);prev[0,0,0]=U
    budget=0;table=[]
    for step,terms in enumerate(path):
        check(np.array_equal(prev,terms[0]),'endpoint continuity')
        b=2 if step<201 else 1
        r=int(step>=200)
        coeff=np.zeros((K+3,M+1,N+1,2),np.int64)
        coeff[:K+1,:M,:N]=terms
        old=np.zeros_like(coeff[0])
        before=budget
        for k in range(K+2):
            a=coeff[k]
            off=move(a,X,Y)
            res=D*(k+1)*coeff[k+1]-turn(a,diag)-b*off+r*old
            # <= 8/D for the norm of the off-diagonal rounding error at each s.
            budget+=(ceiling_norm(res)+8*ceiling_norm(a)+k)//(k+1)
            old=off
        prev=terms.sum(axis=0)
        table.append((step,budget-before))
    return prev,dict(numerator=budget,denominator=U*D,upper=budget/(U*D),worst_step=max(table,key=lambda a:a[1]))
def proposal():
    i,j=np.indices((M,N))
    diag=(i+2*j+2*((i+j)%2))[...,None]*h
    x=2.5*h*np.sqrt(np.arange(1,M)/2)[:,None,None]
    y=3.2*h*np.sqrt(np.arange(1,N)/2)[None,:,None]
    terms=np.zeros((202,K+1,M,N,2),np.int64)
    p=terms[0,0].copy();p[0,0,0]=U
    for step in range(202):
        terms[step,0]=p
        a=p.astype(float)/U
        old=np.zeros_like(a)
        for k in range(K):
            off=move(a,x,y)
            a=(turn(a,diag)+(1 if step<201 else .5)*off-(.5 if step>=200 else 0)*old)/(k+1)
            terms[step,k+1]=np.rint(U*a).astype(np.int64)
            old=off
        p=terms[step].sum(0)
    return terms
def samples(path):
    # Evaluate the continuous polynomial at equally spaced instants.
    out=[]
    for k in range(193):
        j,r=divmod(202*k,192)
        if j==202:j=201;r=192
        state=np.polynomial.polynomial.polyval(r/192,path[j]/U)
        out.append(state[...,0]+1j*state[...,1])
    return np.array(out)
if __name__=='__main__':
    path=proposal()
    last,cert=certify(path)
    print(cert,flush=True)
    check(cert['numerator']*2000<cert['denominator'],'residual budget')
    a=samples(path)
    check(np.max(abs(np.sum(abs(a)**2,(1,2))-1))<.001,'norm')
    check(np.array_equal(a[-1],(last[...,0]+1j*last[...,1])/U),'sampled endpoint')
    np.save('endpoint.npy',last)
    np.save('evolution.npy',a)
    cert['path_sha256']=hashlib.sha256(path.tobytes()).hexdigest()
    for name in ['endpoint','evolution']:
        cert[name]=hashlib.sha256(Path(name+'.npy').read_bytes()).hexdigest()
    np.savez_compressed('path.npz',coeff=path)
    Path('residual.json').write_text(json.dumps(cert,indent=2)+'\n')
