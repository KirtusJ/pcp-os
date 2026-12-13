"""Unpowered 1 s turn-in, 11 s release. Dynamic diagnostic, not vehicle validation.
Usage: python -B -O Check-Release.py [path-to-rustc] from a Veloce source directory.
"""
from pathlib import Path
import runpy,tempfile,json,math,_ctypes
api=runpy.run_path(str(Path("Check-Chassis.py")))
def experiment(dll):
 def drive(script,speed=20000,kind=0,mu=880):
  return api['trace'](dll,script,kind,speed,mu)
 def passive(n=360):return (n,0,0,0,0)
 def energy(a,k):
  return ((2180 if k else 1510)*(a[2]**2+a[3]**2)+(3950 if k else 2460)*a[6]**2)/2e6
 cases=[]
 for k in (0,1):
  for mu in (880,460):
   for speed in (8000,20000,35000):
    for steer in (0,90,180,300,500,750,1000):
     run=drive([(120,steer,0,0,0),passive(1320)],speed,k,mu)
     e=[energy(a,k) for a in run]
     gain=max(b-a for a,b in zip(e,e[1:]))
     yaw=[abs(a[6]) for a in run]
     # First time after release after which |yaw rate| stays under .05 rad/s
     # through 12 seconds. A stop can satisfy this criterion.
     last=max([119]+[i for i in range(120,len(run)) if yaw[i]>50])
     settle=(last-119)/120 if last<len(run)-1 else None
     if gain>15 or e[-1]>e[0]+1 or max(r[17] for r in run)>0:raise RuntimeError((k,speed,steer,mu,gain))
     if steer==0 and max(yaw)>0:raise RuntimeError('straight line')
     cases.append(dict(kind=['coupe','SUV'][k],mu=mu/1000,speed_ms=speed/1000,rack_request=steer/1000,
        peak_yaw_rad_s=max(yaw)/1000,yaw_3s_after_release_rad_s=run[479][6]/1000,
        heading_change_at_3s_deg=round(sum(r[6] for r in run[:480])/120000*180/math.pi,2),
        settle_s_from_release=settle,max_step_energy_gain_J=round(max(0,gain),4),
        speed_3s_after_release_ms=run[479][4]/1000,end_speed_ms=run[-1][4]/1000))
 print(json.dumps(dict(steps=len(cases)*1440,cases=cases),indent=2))

with tempfile.TemporaryDirectory() as tmp:
 path=Path(tmp)/"test.rs";path.write_text(api["src"])
 dll=api['build'](tmp,path)
 try:experiment(dll)
 finally:_ctypes.FreeLibrary(dll._handle)
