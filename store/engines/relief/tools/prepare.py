"""Optional offline packer. NumPy only. The shipped Rust builds need no Python."""
import argparse
from pathlib import Path
import numpy as np


def basis():
    q = (np.arange(512) - 255.5) * 11.2 / 512
    v = [np.pi**(-.25)*np.exp(-q*q/2)]
    v.append(np.sqrt(2)*q*v[0])
    for k in range(1, 67):
        v.append(np.sqrt(2/(k+1))*q*v[k] - np.sqrt(k/(k+1))*v[k-1])
    return np.rint(np.stack(v, axis=1)*2**18).astype('<i4')


def tables():
    rgb = lambda r: np.rint(r).astype(int) @ np.array([65536, 256, 1])
    stops = np.array([[255,115,66],[249,200,127],[231,235,216],[110,219,222],[37,225,222]])
    palette = rgb(np.column_stack([np.interp(np.arange(257),np.arange(5)*64,s) for s in stops.T]))
    sky = rgb(np.array([7,13,24])+np.exp(-((np.arange(2160)[:,None]-1210)/625)**2)*np.array([4,11,16]))
    y,x = np.mgrid[-96:97,-96:97]
    x,y = x/14, y/10
    norm = np.sqrt(1+x*x+y*y)
    diffuse = np.maximum(0,(.74+.49*x-.46*y)/norm)
    specular = np.maximum(0,(.931+.273*x-.242*y)/norm)**14
    light = np.rint(102+139*diffuse+54*specular+28*(1-1/norm))
    height = np.rint(810*np.sqrt(np.pi*np.arange(100001)/2**18))
    return b''.join(a.astype(t).tobytes() for a,t in (
        (height,'<u2'), (light,'<u2'), (palette,'<u4'), (sky,'<u4')))


def pack(coefficients):
    c = np.asarray(coefficients)
    if c.ndim != 3 or c.shape[1:] != (68,48) or len(c)==0 or c.dtype.kind != 'c':
        raise ValueError('expected a nonempty complex array of shape (frames,68,48)')
    if not np.isfinite(c).all() or np.max(np.abs(c))>1+1e-8:
        raise ValueError('non-finite or out-of-range amplitude')
    c = np.ascontiguousarray(c,dtype='<c16')
    if np.max(np.abs(np.sum(np.abs(c)**2,axis=(1,2))-1))>1e-6:
        raise ValueError('expected unit norm per frame')
    return np.rint(c.view('<f8')*2**23).astype('<i4').tobytes()


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('trajectory', type=Path)
    parser.add_argument('output', type=Path, help='new directory')
    args=parser.parse_args()
    states=pack(np.load(args.trajectory,allow_pickle=False))
    args.output.mkdir(parents=True,exist_ok=False)
    for name,data in [('states',states),('basis',basis().tobytes()),('tables',tables())]:
        (args.output/(name+'.bin')).write_bytes(data)
