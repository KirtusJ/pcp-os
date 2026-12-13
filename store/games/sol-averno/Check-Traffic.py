"""Drive the compiled AI around each loop, then test the full fleet with the player at spawn."""
from pathlib import Path
from tempfile import TemporaryDirectory
import ctypes,sys,subprocess,shutil,json
root=Path(__file__).resolve().parent
with TemporaryDirectory(prefix='Sol traffic ') as d:
    path=Path(d)
    for item in ['src','data']:shutil.copytree(root/item,path/item)
    shutil.copyfile(root/'Probe.py',path/'Probe.py')
    with (path/'src/sol_city.rs').open('a') as fp:fp.write(r'''
// Offline probe entry points. Never linked into the playable version.
#[no_mangle]
pub unsafe extern "C" fn free_lane(i:usize,out:*mut i32){
 let mut w=World::new(); w.start_contract(CITY);
 let mut t=w.traffic[i];let mut car=w.city.drivers[i];
 let n=LANE[i].len() as i32;
 let mut ticks=0;let mut travel=0;let mut worst=0;let mut worst_rate=0;let mut peak_move=0;let mut heading=0;
 let mut hits=0;let mut first_bad=(0,0);let mut ay=0;let mut low=100000;
 while ticks<32000 && travel<n+5{
    let old=t;
    let e=pilot(i,&mut t,&mut car,6000);
    travel+=(t.lane_timer-old.lane_timer+n/2).rem_euclid(n)-n/2;
    worst=worst.max(e);
    worst_rate=worst_rate.max(car.body.rate.abs());
    peak_move=peak_move.max(chassis::length(t.x-old.x,(t.s-old.s) as i32));
    heading=heading.max(((t.yaw_vis-old.yaw_vis+512)&1023).abs_diff(512) as i32);
    ay=ay.max(car.ay.abs());low=low.min(car.body.speed());
    if !fits(t.x,t.s as i32,t.yaw_vis){
      if hits==0{first_bad=(t.x,t.s as i32);}
      hits+=1;
    }
    ticks+=1;
 }
 for (j,val) in [ticks,n,travel,worst,worst_rate,peak_move,heading,hits,first_bad.0,first_bad.1,ay,low].iter().enumerate(){*out.add(j)=*val;}
}
#[no_mangle]
pub unsafe extern "C" fn busy_lanes(out:*mut i32){
 let mut w=World::new();w.start_contract(CITY);w.player.x=685;w.player.s=5440;
 let mut progress=[0i32;12];let mut hits=0;let mut wall=0;let mut stopped=[0;12];let mut longest=0;
 let mut first=[0;5];
 for tick in 0..13000{
    w.tick+=1;
    let prior=w.traffic;
    traffic(&mut w);secondary_contacts(&mut w);
    for i in 0..12{
        let t=w.traffic[i];
        let n=LANE[i].len() as i32;
        if w.city.loose[12+i].is_some(){hits+=1;}
        progress[i]+=(t.lane_timer-prior[i].lane_timer+n/2).rem_euclid(n)-n/2;
        if t.speed==0 {stopped[i]+=1;longest=longest.max(stopped[i]);}else{stopped[i]=0;}
        if !fits(t.x,t.s as i32,t.yaw_vis){wall+=1;}
        for (j,a) in w.traffic.iter().chain(w.street.mob.cars.iter()).enumerate().skip(i+1){
           if a.active && overlap(a,t.x,t.s as i32,t.yaw_vis,false){
              if hits==0{first=[tick,i as i32,j as i32,t.x,t.s as i32];}
              hits+=1;
           }
        }
    }
 }
 for (j,val) in [hits,wall,longest,w.collisions].iter().chain(first.iter()).chain(progress.iter()).enumerate(){*out.add(j)=*val;}
}
''')
    sys.path.insert(0,d)
    from Probe import lib
    info=[]
    for i in range(12):
        buf=(ctypes.c_int*12)();lib.free_lane(i,buf)
        row=dict(zip("ticks lane_m advance_m max_rear_sample_cm max_yaw_mrad_s max_step_cm max_heading_units blocked_frames first_block_x first_block_z max_lateral_mm_s2 min_speed_mm_s".split(),buf))
        info.append(row)
        print(i,list(buf),flush=True)
    buf=(ctypes.c_int*21)();lib.busy_lanes(buf)
    import _ctypes
    _ctypes.FreeLibrary(lib._handle)
    print("fleet",list(buf),flush=True)
    result=dict(routes=info,fleet=dict(ticks=13000,overlap_or_loss_of_control_frames=buf[0],blocked=buf[1],max_stop_ticks=buf[2],hits_player=buf[3],first=buf[4:9],advance_m=buf[9:]))
    for i,r in enumerate(info):
        if r['advance_m']<r['lane_m'] or r['max_rear_sample_cm']>145 or r['max_heading_units']>6 or r['max_step_cm']>60 or r['blocked_frames']:raise RuntimeError((i,r))
    if buf[0] or buf[1] or buf[3] or min(buf[9:])<1000:raise RuntimeError('mixed traffic validation failed')
    (root/'build'/'traffic.json').write_text(json.dumps(result,indent=2))
