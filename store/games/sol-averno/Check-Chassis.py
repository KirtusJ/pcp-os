"""Run the shipped integer contact solver in isolation. Windows x64, with Rust's lld."""
from pathlib import Path
import json,ctypes,sys,tempfile,subprocess,_ctypes,math
root=Path(__file__).resolve().parent
rust=sys.argv[1] if len(sys.argv)>1 else "rustc"
tc=Path(subprocess.check_output([rust,"--print","sysroot"],text=True).strip())
lld=tc/'lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe'
def require(test,msg):
    if not test: raise RuntimeError(msg)
def build(temp,src,flags=()):
    lib=Path(temp)/'probe.dll'
    subprocess.run([rust,'--edition=2021','--target=x86_64-pc-windows-msvc','--crate-type','cdylib','-Copt-level=2','-Cpanic=abort','-Coverflow-checks=yes','-Ccodegen-units=1','-Clinker-flavor=lld-link','-Clinker='+str(lld),'-Clink-arg=/NOENTRY','-Clink-arg=/NODEFAULTLIB','-Cstrip=symbols',*flags,str(src),'-o',str(lib)],check=True)
    return ctypes.CDLL(str(lib))
src=r'''
#![no_std]
#![allow(dead_code)]
#[link(name="msvcrt",kind="raw-dylib")] extern "C"{fn memcpy(a:*mut u8,b:*const u8,n:usize)->*mut u8;fn memset(a:*mut u8,c:i32,n:usize)->*mut u8;fn memcmp(a:*const u8,b:*const u8,n:usize)->i32;fn __CxxFrameHandler3();}
#[no_mangle] pub static _fltused:i32=0;
mod math {
    static SINE:[i32;1024]=include!("DATA/wave.rs");
    pub fn sin14(x:i32)->i32{SINE[(x & 1023) as usize]}
}
#[path="SRC/sol_chassis.rs"] mod car;
use car::*;
#[no_mangle] pub unsafe extern "C" fn crash(z:i32,offset:i32,kind:i32,vx:i32,out:*mut i32) {
    let mut a=Body::REST;let mut b=Body::REST;
    a.z=z;a.x=vx;
    let (n,ra,rb)=manifold(0,0,(offset,-424)).unwrap();
    let j=collision(&mut a,COUPE,ra,&mut b,spec(kind as u8),rb,n,false);
    for (i,val) in [j,a.x,a.z,a.rate,b.x,b.z,b.rate].into_iter().enumerate(){*out.add(i)=val;}
}
#[panic_handler] fn panic(_:&core::panic::PanicInfo)->! { unsafe { core::arch::asm!("ud2",options(noreturn)); } }
#[no_mangle] pub unsafe extern "C" fn test(r:*const i32,n:usize,result:*mut i32,kind:i32,start:i32){
 let s=spec(kind as u8);let mut c=Car::NEW;
 c.body.z=start;
 let (mut x,mut z)=(0,0);
 for j in 0..n{
    let p=r.add(j*8);
    let input=Input{steer:*p,gas:*p.add(1),brake:*p.add(2),hand:*p.add(3)!=0};
    let grip=[*p.add(4),*p.add(5),*p.add(6),*p.add(7)];
    let (a,b)=c.drive(s,input,grip);
    x+=a;z+=b;
    let (v,u)=c.body.velocity();
    let mut excess=-30000;
    for i in 0..4{excess=excess.max(length(c.fx[i],c.fy[i])-c.normal[i]*grip[i]/1000);}
    let out=[x,z,c.body.x,c.body.z,c.body.speed(),c.body.yaw,c.body.rate,c.ax,c.ay,c.gear as i32,c.rpm,c.rack,c.slip,v,u,c.normal[0]+c.normal[1],c.normal[2]+c.normal[3],excess,c.steer[0],c.steer[1],c.wheel[0],c.wheel[2]];
    for (k,y) in out.into_iter().enumerate(){*result.add(j*22+k)=y;}
 }
}
'''.replace('DATA',(root/'data').as_posix()).replace('SRC',(root/'src').as_posix())
def trace(dll,keys,kind=0,start=0,mu=880):
    raw=[]
    for ticks,steer,gas,brake,hand in keys:
        packet=[steer,gas,brake,hand]+([mu]*4 if isinstance(mu,int) else list(mu))
        raw.extend(packet*ticks)
    n=len(raw)//8
    out=(ctypes.c_int*22*n)()
    dll.test((ctypes.c_int*len(raw))(*raw),n,out,kind,start)
    return [list(row) for row in out]
def checks(dll):
    results={}
    events=[]
    for kind,mass in enumerate((1510,2180)):
        cls='coupe' if kind==0 else 'SUV'
        accel=trace(dll,[(1800,0,1000,0,0)],kind)
        t100=next(k+1 for k,r in enumerate(accel) if r[4]>=27778)
        events.extend(accel)
        require(all(a[0]==0 and a[6]==0 for a in accel),'symmetry')
        require(len({a[9] for a in accel})>=4,'automatic shifts')
        require(accel[80][15]<accel[0][15],'load transfer under throttle')
        grip={}
        for mu in (880,460):
            stop=trace(dll,[(1200,0,0,1000,0)],kind,27778,mu)
            events.extend(stop)
            k=next(k for k,p in enumerate(stop) if p[4]==0)
            ideal=(27.778**2)/(2*mu*.001*9.81)
            end=stop[-1][1]/100
            require(abs(end-ideal)<.04*ideal,(mu,end,ideal))
            require(stop[100][15]>stop[0][15],'load transfer under braking')
            require(all(p[4]==0 and p[9]==1 for p in stop[k:]),'held brake selected reverse')
            grip[mu]=dict(distance_m=end,constant_grip_no_drag_m=round(ideal,3),time_s=round((k+1)/120,3))
        coast=trace(dll,[(600,0,0,0,0)],kind,20000)
        expected=(0.014*9.81+.6125*(.66 if not kind else 1.0)*400/mass)
        observed=(20000-coast[119][4])/1000
        require(abs(expected-observed)<.01 and coast[-1][4]>17000,'coasting resistance')
        gas=trace(dll,[(240,0,450,0,0)],kind)
        require(0<gas[-1][4]<accel[239][4],'pedal')
        rev=trace(dll,[(120,0,0,1000,0)],kind)
        require(rev[-1][3]<0 and rev[-1][9]==0,'reverse')
        split=trace(dll,[(95,0,0,1000,0)],kind,24000,(400,880,400,880))
        require(split[-1][6]>0,'split friction yaw')
        events.extend(split)
        results[cls]=dict(seconds_0_100=round(t100/120,4),stop_from_100=grip,coast_mean_decel=observed,expected_initial_coast_decel=expected,split_mu_rate_mrad_s=split[-1][6])
    right=trace(dll,[(240,500,0,0,0)],0,6000)
    left=trace(dll,[(240,-500,0,0,0)],0,6000)
    require(abs(left[-1][0]+right[-1][0])<4 and abs(left[-1][1]-right[-1][1])<4,'mirrored path')
    require(right[-1][19]>right[-1][18]>0,'Ackermann')
    actual=right[-1][4]/right[-1][6]
    expected=math.hypot(2.66/math.tan(.270),1.29)
    require(abs(actual/expected-1)<.05,'steady turn')
    locked=trace(dll,[(120,320,0,0,1)],0,16000)
    free=trace(dll,[(120,320,0,0,0)],0,16000)
    require(locked[-1][4]<free[-1][4] and all(a[21]==0 for a in locked),'handbrake')
    require(locked[-1][6]>free[-1][6] and abs(locked[-1][12])>abs(free[-1][12]),'lateral slip')
    require(all(a[4]<=16000 for a in locked),'brake accelerated')
    results['turn']=dict(reference_radius_m=round(expected,3),measured_radius_m=round(actual,3),inner=right[-1][19],outer=right[-1][18],angle_units_per_turn=1024,handbrake_rate=locked[-1][6],free_rate=free[-1][6])
    events.extend(right+left+locked+free)
    for j in range(120):
        keys=[(60,0,1000,0,0),(100,((j*371)%2001)-1000,(j*37)%1001,(j*253)%1001,int(j%7==0)),(200,0,0,1000,0)]
        events.extend(trace(dll,keys,j%2,5000+(j*1777)%45000,390+(j*117)%585))
    require(max(p[17] for p in events)<=0,'patch exceeded grip')
    results["contact_patch_samples"]=4*len(events)
    contacts=[]
    for name,v,offset,kind,side in [('square',15000,0,0,0),('off_center',15000,110,0,0),('heavy',15000,0,1,0),('separating',-5000,0,0,0),('oblique',15000,90,0,5100)]:
        out=(ctypes.c_int*7)()
        dll.crash(v,offset,kind,side,out)
        j,x,z,w,x2,z2,w2=out
        m=2180 if kind else 1510
        inertia=3950 if kind else 2460
        momentum=math.hypot(1510*(x-side)+m*x2,1510*(z-v)+m*z2)*.001
        E0=1510*(side**2+v**2)/2e6
        E=(1510*(x*x+z*z)+m*(x2*x2+z2*z2)+2460*w*w+inertia*w2*w2)/2e6
        require(E<=E0+1 and momentum<4,(name,E,E0,momentum))
        if name=='square':require(abs(z-6750)<3 and abs(z2-8250)<3 and w==w2==0,'equal masses')
        if name=='off_center':require(w*w2!=0 and j<contacts[0]['impulse_Ns'],'rotation')
        if name=='heavy':require(z<6750,'mass')
        if name=='separating':require(j==0,'separation')
        contacts.append(dict(name=name,impulse_Ns=j,final_mm_s_mrad_s=list(out)[1:],momentum_error_kg_m_s=round(momentum,4),initial_J=E0,final_J=round(E,3)))
    results["contacts"]=contacts
    return results
if __name__=='__main__':
    with tempfile.TemporaryDirectory() as tmp:
        path=Path(tmp)/'rig.rs'
        path.write_text(src)
        dll=build(tmp,path)
        try:print(json.dumps(checks(dll),indent=2))
        finally:_ctypes.FreeLibrary(dll._handle)
