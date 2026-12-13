"""Paired steering pulses on the production Rust car. Commands use 0..1000 permille.
Thresholds for the original 84 cases are regression checks. New cases are diagnostic.
"""
from pathlib import Path
import json,runpy,_ctypes,tempfile,math
rig=runpy.run_path("Check-Chassis.py")
def check(dll):
    report={}
    def event(n,speed,k,mu,steer):
        rows=rig['trace'](dll,[(n,steer,0,0,0),(360,0,0,0,0)],k,speed,mu)
        masks=[x[18] for x in rows]
        if max(a[17] for a in rows)>0:raise RuntimeError('force cap')
        m,y=(2180,3950) if k else (1510,2460)
        energy=[(m*(a[2]**2+a[3]**2)+y*a[6]**2)/2e6 for a in rows]
        if max(u-t for t,u in zip(energy,energy[1:]))>15:raise RuntimeError('passive energy')
        return dict(vehicle=k,speed=speed,mu=mu,steer=steer,held_ticks=n,
            request_min=min(masks),request_max=max(masks),active=sum(q!=0 for q in masks),
            deg=round(math.degrees(sum(r[6] for r in rows)/120000),3),rate3=rows[-1][6],speed3=rows[-1][4],
            peak_rate=max(abs(r[6]) for r in rows),peak_slip=max(abs(r[12]) for r in rows))
    baseline=[event(120,speed,k,mu,steer) for k in (0,1) for mu in (880,460) for speed in (8000,20000,35000) for steer in (0,90,180,300,500,750,1000)]
    report['original']=baseline
    if any(abs(e['rate3'])>50 or (e['steer']==0 and e['active']) for e in baseline):raise RuntimeError('release or straight-line regression')
    for s in [180,300,500]:
        a=event(120,20000,0,880,s);b=event(120,20000,0,880,-s)
        if min(a['request_max'],-b['request_min'])<40 or abs(a['deg']+b['deg'])>1 or min(a['speed3'],b['speed3'])<12000:raise RuntimeError('pair',a,b)
    report['left']=b
    test=[event(n,speed,k,mu,steer) for k in (0,1) for mu in (395,670,835) for speed in (12000,24000,40000) for steer in (-850,-240,145,430) for n in (72,168)]
    report['additional']=test
    report['residual']=[x for x in test if abs(x['rate3'])>50]
    for hand in (0,1):
        a=rig['trace'](dll,[(120,300,0,0,hand)],0,20000,880)
        if any(q[18] for q in a)==bool(hand):raise RuntimeError('handbrake interlock')
    mild=rig['trace'](dll,[(100,0,1000,0,0)],0,11000,880)
    if any(x[18] for x in mild):raise RuntimeError('false engagement')
    return report
with tempfile.TemporaryDirectory() as tmp:
    p=Path(tmp)/'probe.rs'
    p.write_text(rig['src'].replace('c.steer[0],c.steer[1]','c.esc,c.throttle'))
    dll=rig['build'](tmp,p)
    try:print(json.dumps(check(dll),indent=2))
    finally:_ctypes.FreeLibrary(dll._handle)
