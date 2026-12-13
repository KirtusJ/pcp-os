"""Offline street and parcel authoring for Sol Averno. Python 3 + Shapely 2.
Run from the source folder. The game uses the checked-in Rust output, never Python."""
import re, math, hashlib, random, json
from pathlib import Path
from shapely.geometry import Polygon,LineString,Point,box
from shapely.ops import unary_union
from shapely.prepared import prep
src=Path('src')
raw=(src/'sol_island.rs').read_text()
tide=src/'sol_tidal.rs'
shore=tide.read_text() if tide.exists() else raw
def demand(test,msg):
    if not test: raise ValueError(msg)
def items(name,doc=raw):
    s=re.sub(r'//[^\n]*','',doc)
    part=s.split('const '+name+':')[1].split('=',1)[1].split('];',1)[0].replace('_','')
    return [(int(a),int(b)) for a,b in re.findall(r'\(\s*(-?\d+),\s*(-?\d+)',part)]
isles=['PORT','LUCERO','SUR','CINDER']
# Shape long bays around each headland. Keep the material of each control edge.
raw_coasts=[items(k+'_COAST',shore) for k in isles]
def refine(poly,j):
    rng=random.Random(817+j)
    q=[]
    for i,(x,z) in enumerate(poly):
        px,pz=poly[i-1]
        u,v=poly[(i+1)%len(poly)]
        f=.18 if j!=3 else .11
        a=(x+(px-x)*f,z+(pz-z)*f)
        b=(x+(u-x)*f,z+(v-z)*f)
        c=(u+(x-u)*f,v+(z-v)*f)
        for step in range(4):
            s=step/4
            q.append((round(a[0]*(1-s)**2+2*x*s*(1-s)+b[0]*s*s),round(a[1]*(1-s)**2+2*z*s*(1-s)+b[1]*s*s)))
        dx,dz=c[0]-b[0],c[1]-b[1];d=max(1,math.hypot(dx,dz))
        sway=rng.uniform(-1,1)*min(1060,d*.14)
        for step in range(8):
            s=step/8
            h=math.sin(math.pi*s)*(sway+rng.uniform(-.05,.05)*d)
            q.append((round(b[0]+dx*s+dz/d*h),round(b[1]+dz*s-dx/d*h)))
    return q
boundaries=[refine(p,j) for j,p in enumerate(raw_coasts)]
areas=[Polygon(p) for p in boundaries]
demand(all(not a.intersects(b) for i,a in enumerate(areas) for b in areas[:i]),"island overlap")

for poly in areas:demand(poly.is_valid,'invalid shoreline')
nodes=[(x*8000,z*8000) for z in range(-3,4) for x in range(-3,4)]
roads=[(j*7+i,j*7+i+1) for j in range(1,6) for i in range(6)]
roads+=[(j*7+i,j*7+i+7) for j in range(6) for i in range(1,6)]
for k in isles:
    ring=items(k+'_LOOP')
    roads.extend((len(nodes)+j,len(nodes)+(j+1)%len(ring)) for j in range(len(ring)))
    nodes+=ring+items(k+'_INNER')
roads.remove((103,104)) # Wide open bay between the two spits
bridges=items('BRIDGES')
roads+=items('SECONDARY_LINKS')+items('EXTRA_SECONDARY')
# Convert corners into junctions on routes leading to the hinterland.
for i,pt in zip([0,6,42,48],[(-27900,-19400),(21300,-26400),(-17200,32600),(21300,29100)]):nodes[i]=pt
def bend(*chain):
    ids=[]
    for v in chain:
        if isinstance(v,tuple):
            if v not in nodes:nodes.append(v)
            ids.append(nodes.index(v))
        else:ids.append(v)
    roads.extend(zip(ids,ids[1:]))
# The original port grid stops in stages. Only the old town keeps a grid.
bend(1,(-19400,-26800),64)
bend(2,(-9700,-26900),(-4100,-27800),3)
bend(4,(10200,-26600),66)
bend(5,6,67)
bend(7,0,(-30300,-14200),78)
bend(0,63)
bend(14,(-27500,-6200),78)
bend(28,(-28200,11400),77)
bend(35,(-29400,19500),(-31400,25100),58)
bend(43,42,57)
bend(44,(-11100,30500),42)
bend(46,(7800,28000),74)
bend(47,48,72)
bend(41,(25300,22200),48)
bend(34,(27100,11600),70)
bend(20,(27400,-11100),68)
bend(13,(26900,-18000),67)
bend(57,(-11700,42400),(-8700,56300),75)
bend(50,(16500,51100),(14900,58200),76)
bend(75,(-14400,77800),(-11900,91800),54)
bend(76,(20700,77200),52)
bend(58,(-39200,21400),(-47200,18100),59)
bend(78,(-41300,-11200),(-49500,-8600),61)
# Inland bypasses, a hot spring road, beachfront backstreets and quarry villages.
bend(80,(63200,22600),(72000,28900),94)
bend(93,(72700,15400),(63200,22600))
bend(94,(90100,42200),(102000,34500),85)
bend(96,(103000,14200),(102000,34500))
bend(91,(68100,-19200),95)
bend(112,(-48000,-78500),(-52000,-68000),108)
bend(112,(-30600,-93000),(-21000,-98500),(-5800,-97600))
bend(99,(54900,-67100),(47000,-75500),114)
bend(115,(53300,-94700),102)
bend(126,(-99900,76400),(-102000,86400),119)
bend(127,(-76700,93200),(-90100,102800),121)
bend(125,(-60500,69300),(-64500,80200),128)
def line(pair):return LineString([nodes[q] for q in pair])
bend(60,(-65200,13100),(-78300,11700),(-86100,16800),(-81000,21100),(-70900,18600),(-65200,13100))
bend(61,(-64100,-14100),(-74100,-13500),(-81000,-11400))
bend(107,(-95600,-96200),(-106300,-98400),(-114800,-89600))
# The sheltered side of the strait, the causeway and the drag strip stay straight.
# Other routes have switchbacks and forks through the interior.
def replace_leg(a,b,*way):
    if (b,a) in roads:a,b=b,a;way=way[::-1]
    i=roads.index((a,b))
    chain=[a]
    for pt in way:
        if pt not in nodes:nodes.append(pt)
        chain.append(nodes.index(pt))
    chain.append(b)
    roads[i]=(chain[0],chain[1]);roads.extend(zip(chain[1:],chain[2:]))
replace_leg(109,112,(-34300,-65100),(-36200,-72400))
replace_leg(112,105,(-40600,-91500),(-42600,-97300),(-39300,-103000))
replace_leg(97,113,(2800,-63800),(2700,-71800))
replace_leg(113,104,(-7300,-90600),(-5800,-97600))
replace_leg(98,114,(30600,-62400),(28500,-71600))
bend(114,(42000,-88300),(53300,-94700))
bend(103,(48600,-109000),(53300,-94700))
replace_leg(105,104,(-26300,-108000),(-15900,-106000))
bend(82,(71600,81200),(65400,97600),(59600,112100))
replace_leg(107,106,(-75100,-92000),(-72400,-96800))
replace_leg(93,94,(84000,11000),(83100,18400),(79800,24000),(81000,34400))
replace_leg(93,95,(75500,-6100),(75200,-11200),(79000,-18100))
replace_leg(86,96,(106000,8000),(102000,7800))
replace_leg(76,53,(10100,79400),(10800,87100),(14200,94200))
replace_leg(75,76,(-3500,71500),(3200,71700))
replace_leg(49,75,(-6100,47800),(-5300,56400))
replace_leg(77,58,(-32200,16600),(-32600,21000))
replace_leg(56,75,(-18400,59500))
replace_leg(120,121,(-97900,102300),(-89600,106000))
# Never paint a fake junction. Detect road crossings and make them navigable.
for iteration in range(50):
    lines=[line(r) for r in roads]
    cut=None
    for i in range(60,len(roads)):
        for j in range(i):
            if lines[i].crosses(lines[j]):
                p=lines[i].intersection(lines[j])
                demand(j>=60,('crosses downtown',i,j))
                cut=i,j,(round(p.x),round(p.y));break
        if cut: break
    if not cut:break
    i,j,p=cut
    n=len(nodes);nodes.append(p)
    for k in (i,j):
        a,b=roads[k];roads[k]=(a,n);roads.append((n,b))
else:raise ArithmeticError
demand(len(roads)+len(bridges)-60<=248,'tile index width')
demand(set(range(len(nodes)))=={u for a,b in roads for u in (a,b)},'orphan')
demand(len(set(nodes))==len(nodes),'duplicate nodes')
for i,edge in enumerate(roads):
    seg=line(edge)
    demand(any(a.covers(seg) for a in areas),("coast cut",edge))
    if i>=60:
        for k in range(36):
            if k in (2,10,18,24,27):continue
            x=(k%6-3)*8000+1200;z=(k//6-3)*8000+1200
            demand(seg.distance(box(x,z,x+5600,z+5600))>=875,("downtown",edge,k))
    if seg.length < 1500: print("short segment",edge,seg.length)
for i,bridge in enumerate(bridges):
    span=line(bridge)
    demand(all(not a.contains(span.interpolate(.5,normalized=True)) for a in areas),('bridge midpoint dry',bridge))
    demand(not any(span.crosses(line(q)) for q in roads),('crossing bridge',bridge))
roadbed=unary_union([line(e) for e in roads+bridges])
print('nodes, roads, bridges',len(nodes),len(roads),len(bridges))

# Headquarters entrances. Public squares face south. The fifth is the open court.
courts=[(4200,10400),(68000,3700),(18500,-81300),(-74400,56600),(-81700,79900)]
names=['First Precinct','Lucero Watch','Harbour Division','Cinder Patrol','Cocytus Hall']
deeds=[]
for t in re.findall(r'footprint:\s*\[([-0-9, ]+)\]',raw):
    a,b,c,d=map(int,t.split(','));deeds.append(box(a,c,b,d))
demand(len(deeds)==13, 'landmark count')
lots=[]
def add(title,area,a,b,c,d,n,arch,glow,tower):
    block=box(a,c,b,d)
    demand(block.distance(roadbed)>872,('street encroachment',title, a,c))
    demand(all(block.distance(q)>180 for q in deeds),('lot collision',title))
    demand(areas[area].covers(block),('coast',title))
    deeds.append(block)
    lots.append(f'Outpost{{label:"{title}",island:{area},footprint:[{a},{b},{c},{d}],floors:{n},arch:{arch},store_arch:{arch},crown_col:0x{glow:06x},has_tower:{str(tower).lower()}}}')
for i,(x,z) in enumerate(courts):
    add(names[i],min(i,3),x-1750,x+1750,z+650,z+2750,[5,4,4,6,15][i],[1,2,1,3,3][i],[0xb0daff,0x8aeeef,0xffb475,0xe74b35,0xb3ffff][i],True)
for q in deeds:
    demand(q.distance(roadbed)>=870,("building",q.bounds,q.distance(roadbed)))
# District centres have different construction density, heights and masonry palettes.
# Coordinates and radius in metres. Thin the fringe and keep gaps between communities.
centres=[
(0,'Darsena',-755,140,139,6),(2,'Mirage',-1035,-965,141,3),(0,'Los Arcos',-356,129,201,9),(0,'Northmarket',-72,333,165,7),
(0,'Observatory',34,661,178,5),(0,'Quay',175,-262,137,6),
(0,'Corso',-154,-209,150,7),(0,'Eastbank',268,96,112,6),
(1,'Strada',760,188,223,7),(1,'Windward',967,403,161,4),
(1,'Cala',817,-264,156,4),(1,'Bellini',681,512,130,6),
(2,'Market',-192,-660,238,5),(2,'Sundown',369,-836,211,9),
(2,'Saltworks',-495,-846,161,3),(2,'Hollows',-18,-1075,95,4),
(3,'Ashcourt',-771,833,198,7),(3,'Quarry',-950,710,135,4),
(3,'Cinders',-641,655,135,6)]
blocked=[box(-25000,-25000,25000,25000)]
blocked.extend(box(x-2250,z-4100,x+2250,z+3000) for x,z in courts)
for u,v in items('LIGHTS')+[(-76000,81600),(-12400,-56750),(108200,62800),(-15800,-56750),(-9200,-56750),(-5200,-56750),(56700,22400),(107500,60800)]:
    blocked.append(Point(u,v).buffer(950))
roadzone=prep(roadbed.buffer(960))
exclusions=prep(unary_union(blocked))
from collections import Counter
stats=Counter()
for area,title,xx,zz,radius,high in centres:
    rng=random.Random(10773+xx*1000+zz)
    loc=Point(xx*100,zz*100);radius*=100
    paths=[line(e) for e in roads[60:] if line(e).distance(loc)<radius+3100]
    candidates=[]
    for way in paths:
        a,b=way.coords
        dx,dz=[(b[k]-a[k])/way.length for k in (0,1)]
        for side in (-1,1):
            for step in range(1200,int(way.length),1900):
                x,z=way.interpolate(step).coords[0]
                gap=side*rng.randint(2350,3900)
                u,v=int(x-dz*gap),int(z+dx*gap)
                f=Point(u,v).distance(loc)/radius
                if f<1 and rng.random()<1.1-.48*f:
                    candidates.append((f+rng.random()*.37,u,v))
    for f,u,v in sorted(candidates):
        if stats[title]>=17:break
        w=rng.choice([1050,1050,1400]);h=rng.choice([1050,1400])
        q=box(u-w,v-h,u+w,v+h)
        if exclusions.intersects(q) or roadzone.intersects(q) or not areas[area].contains(q.buffer(250)):continue
        if any(q.distance(j)<450 for j in deeds):continue
        stats[title]+=1
        add(f'{title} {u//100}.{v//100}',area,u-w,u+w,v-h,v+h,
           max(2,round(high*(1-f*.49)*rng.uniform(.6,1.2))),rng.choice([[0,1,3],[0,2,2],[0,2,1],[3,3,1]][area]),
           [0xdb966c,0x85caca,0xe9b086,0xb46558][area],rng.random()<.16)
print(stats,'New structures',len(lots))
def emit(name,ty,values):
    return f'pub const {name}: [{ty}; {len(values)}] = [\n'+',\n'.join(map(str,values))+',\n];\n'
out='// Generated by Plan-Districts.py. Positions in cm.\n'
for k,chain in zip(isles,boundaries):out+=emit(k+'_SURF','Point',chain)
out+=emit('JUNCTIONS','Point',nodes)+emit('STREETS','(usize,usize)',roads+bridges)
out+=emit('COURTS','Point',courts)+emit('INFILL','Outpost',lots)
out+="""
pub static OUTPOSTS:[Outpost;LANDMARK_MODELS.len()+INFILL.len()]={
    let mut a=[LANDMARK_MODELS[0];LANDMARK_MODELS.len()+INFILL.len()];
    let mut i=0;
    while i<LANDMARK_MODELS.len(){a[i]=LANDMARK_MODELS[i];i+=1;}
    while i<a.len(){a[i]=INFILL[i-LANDMARK_MODELS.len()];i+=1;}
    a
};
"""
(src/'sol_growth.rs').write_text(out)
Path('build').mkdir(exist_ok=True)
Path('build/plan.json').write_text(json.dumps(dict(neighbourhoods=stats,structures=len(deeds)+31,shore_m2=[round(p.area/10000) for p in areas],graph_nodes=len(nodes),road_edges=len(roads),bridges=len(bridges)),indent=2))
