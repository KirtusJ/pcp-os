"""Replay the exact recorded inputs with different call grouping and with Shift held.
Use the archived trial results as fixed expectations. No search for a new line.
"""
from Probe import run,reset,root,json
import re
def require(test,label):
    if not test:raise RuntimeError(label)
data=root/'evidence' if (root/'evidence').exists() else root/'build'
trials=json.loads((data/'trials.json').read_text())
require(len(trials)==3,'trial count')
report=[]
for i,r in enumerate(trials):
    require(r['tour']==i,'order')
    for shift in [0,256]:
        run(-2)
        for j in range(i+1):run(2)
        state=run(32)
        for key,count in r['tape']:
            # Split each recorded hold into one-frame calls. This also
            # supplies repeated edges. No mode-changing keys in this tape.
            require(key&~15==0 and count>0,'bad control')
            for _ in range(count):state=run(key|shift)
        require(state==r['finish'] and state[17:19]==[3,[10,12,14][i]],(i,shift,state))
        require(state[9:11]==[0,0] and state[16]==1000,'impact')
        report.append(dict(route=i,shift=bool(shift),ticks=state[8],finish=state))
recorded=(root/'src'/'sol_recorded.rs').read_text()
for name in ['DROP','LAP']:
    section=recorded.split('pub const '+name+':')[1].split('];')[0]
    keys=[(int(k),int(n)) for k,n in re.findall(r'\((\d+),(\d+)\)',section)]
    reset()
    history=[]
    for key,count in keys:
        for _ in range(count):history.append(run(key))
    # The export samples the end of each original uncompressed press.
    snapshots=json.loads((data/(name+'.json')).read_text())
    require(history and len(history)==snapshots[-1][8],name+' length')
    for row in snapshots:require(history[row[8]-1]==row,(name,row[8]))
    require(history[-1][4]==history[-1][9]==history[-1][10]==0,name+' final')
    report.append(dict(route=name,ticks=len(history),states_checked=len(snapshots)))
reset()
parked=run(0,2400)
require(parked[:2]==[236,2850] and parked[4]==parked[9]==0 and parked[16]==1000,'parked')
report.append(dict(route='idle',ticks=2400,finish=parked))
print(json.dumps(report,indent=2))
