"""Build three sign correlations from energy gaps and transition amplitudes."""
import numpy as np
from renderer import Figure
fig=Figure(1800,np.pi/600)
H=np.diag([0.,3.,1.,2.]);H[1,2]=H[2,1]=1
X=np.array([[0.,1.],[1.,0.]])
Q=np.kron(np.eye(2),X)
def waves(angle):
    E,U=np.linalg.eigh(H)
    r=np.zeros((4,4),complex)
    for s in [1,-1]:
        state=np.kron([np.cos(angle/2),-1j*s*np.sin(angle/2)],[1,s])/2
        r+=s*np.outer(state,state.conj())
    c=(U.T@r@U)*(U.T@Q@U).T
    return [(E[j]-E[i],2*c[i,j]) for i in range(4) for j in range(i+1,4) if abs(c[i,j])>1.e-13]
spin=fig.harmonic([(2,1)])
project=fig.harmonic(waves(0.))
rotate=fig.harmonic(waves(.7))
bg='F8F8F4';ink='142F3E';muted='446170';rust='BE461E';sea='00796E';grid='CFD9D8'
b=fig.box;t=fig.text
b(0,0,1920,1080,bg);b(0,0,1920,10,sea)
t(77,54,'FROM PREPHYSICAL HYPOTHESES TO PHYSICAL MODELS',21,sea,True)
t(1844,54,'PCP-OS     /     SIGN MEASUREMENTS',21,muted,True,'right')
t(74,108,'Three delays expose the extra levels',60,ink,True)
t(78,195,'Two systems have the same static response. A timed sign measurement separates them.',30,muted)
b(75,269,1767,2,grid)
for x,col,txt in [(84,ink,'Two levels'),(370,rust,'Four levels, projection'),(803,sea,'Four levels, 0.7 rad rotation')]:
    b(x,324,50,6,col);t(x+66,313,txt,24,ink,True)
x=154;w=1080;y=636;h=218
for j,l in enumerate(['+1.0','+0.5','0','−0.5','−1.0']):
    v=y-h+109*j
    b(x,v,w,2,grid if j!=2 else '95A9AB');t(x-21,v-9,l,21,muted,False,'right')
for i,l in enumerate(['0','π','2π','3π']):
    u=x+360*i
    b(u,y-h,2,2*h,'ABBDBF')
    t(u,880,l,25,ink,True,'center')
for id,col in [(spin,ink),(project,rust),(rotate,sea)]:fig.plot(id,x,w,y,h,2,col)
for j in range(1,4):
    u=x+360*j
    for k in (spin,project):
        fig.marker(k,j*600,u,y,h,12,bg);fig.marker(k,j*600,u,y,h,9,ink if k==spin else rust)
    fig.marker(rotate,j*600,u,y,h,6,sea)
t(x+w//2,934,'Free delay between reads  (model time units)',23,muted,False,'center')
b(1313,305,2,647,grid)
t(1371,313,'Random delay protocol',31,ink,True)
t(1372,373,'Choose the delay after the first read.',24,muted)
for i,(name,p) in enumerate([('π',.3948650666),('2π',.2102698667),('3π',.3948650666)]):
    yy=444+63*i
    t(1374,yy,name,23,ink,True);b(1445,yy+5,261,14,'E2E9E7')
    b(1445,yy+5,round(261*p/.4),14,sea);t(1833,yy,f'{100*p:.2f}%',23,ink,True,'right')
b(1372,643,462,2,grid)
t(1371,686,'Signs agree',29,ink,True)
t(1372,750,'Two levels',23,muted);t(1833,736,'100%',40,ink,True,'right')
t(1372,821,'Four levels',23,muted);t(1833,808,'50%',40,sea,True,'right')
t(1372,888,'Both four-level updates give the',23,muted)
t(1372,922,'same average across the three delays.',23,muted)
b(75,991,1767,2,grid)
t(77,1022,'Vertical axis   /   Mean product of the two signs',22,ink,True)
t(1841,1022,'Repeatable first read   •   Calibrated clock   •   Sharp second read',22,muted,False,'right')
fig.build()
