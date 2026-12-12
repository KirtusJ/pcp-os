"""Independently check orientation on all states with archived guest data."""
import sys, json, hashlib
import numpy as np
from pathlib import Path
from scipy.special import eval_hermite, gammaln

def require(ok):
    if not ok:
        raise ArithmeticError('field, scale, coverage or payload mismatch')

def stripe_values():
    archive=json.loads(Path('mesh_receipts.json').read_bytes())
    results=[None]*193
    n=512
    k=np.arange(68)[None,:]
    q=(np.arange(n)[:,None]-255.5)*11.2/n
    basis=eval_hermite(k,q)*np.exp(-.5*(q*q+k*np.log(2.)+gammaln(k+1)))/np.pi**.25
    B=np.rint(basis*2**18)
    def dot(x,y):
        require(x.shape[1]*abs(x).max()*abs(y).max()+131072<2**53)
        return np.floor((x@y+131072)/262144)
    def mid(x):
        return dot(B[192:320],dot(x,B[:,:48].T))
    for r,key in enumerate(['even','odd']):
        data=Path(f'finish{r}/modes.bin').read_bytes()
        require(hashlib.sha256(data).hexdigest()==archive[key]['meta']['data'])
        a=np.frombuffer(data,dtype='<i4').astype(float)
        require(np.array_equal(B,a[:B.size].reshape(B.shape)))
        values=a[B.size:].reshape(-1,68,48,2)
        require(len(values)==len(range(r,193,2)))
        for j,w in enumerate(values):
            x,y=mid(w[:,:,0]),mid(w[:,:,1])
            require(max(abs(x).max(),abs(y).max())<2**24)
            # Central stripe is closed under reversal. Sum both spin terms.
            results[2*j+r]=2*int((x.astype(np.int64)**2+y.astype(np.int64)**2).sum())
    require(all(results[i]==v for i,v in archive['border5']['stripes']))
    return results

if __name__=='__main__':
    target=Path(sys.argv[1])
    target.mkdir(parents=True,exist_ok=True)
    (target/'stripes.json').write_text(json.dumps(stripe_values(),indent=1)+'\n',encoding='utf8')
