# HLW's quarterly stage-3 filter written apart from crates/ceteris-econ/src/hlw.rs: observations
# predicted from the equations by name, generic solve, Joseph-form covariance. Prints r*, trend
# growth and the output gap at each fourth quarter, the numbers of the test
# `the_filter_equals_an_independent_writing_of_the_model` (#1314).
import numpy as np
p=dict(a1=1.53,a2=-0.594,ar=-0.079,bpi=0.69,by=0.073,c=1.128,sy=.00452,spi=.00787,sys=.005,sg=.00145,sz=.00118)
g0=0.03; rs0=0.028; z0=rs0-p['c']*g0
A=np.array([[1.0 if i==j else 0.3/(1+abs(i-j)) for j in range(9)] for i in range(9)])
sd=np.array([.006,.006,.006,.004,.004,.004,.005,.005,.005])
P=A*np.outer(sd,sd)
past=[(0.004,0.021,0.030),(0.001,0.024,0.027),(-0.002,0.019,0.0),(-0.006,0.022,0.0)]
x=np.array([past[0][0],past[1][0],past[2][0],g0,g0,g0,z0,z0,z0])
ys=[a[0] for a in past]; pis=[a[1] for a in past]; rs=[a[2] for a in past]
F=np.zeros((9,9)); F[0,0]=1;F[0,3]=.25;F[1,0]=1;F[2,1]=1;F[3,3]=1;F[4,3]=1;F[5,4]=1;F[6,6]=1;F[7,6]=1;F[8,7]=1
Q=np.diag([p['sys']**2,0,0,p['sg']**2,0,0,p['sz']**2,0,0]); R=np.diag([p['sy']**2,p['spi']**2])
for t in range(24):
    obs=(round(0.004+0.0065*(t+1)+0.01*np.sin(t/3),6), round(0.022+0.006*np.cos(t/2),6), round(0.03-0.0008*t+0.004*np.sin(t),6))
    x=F@x; P=F@P@F.T+Q
    y1,y2=ys[0],ys[1]
    gap1,gap2=y1-x[1],y2-x[2]
    r1=p['c']*x[4]+x[7]; r2=p['c']*x[5]+x[8]
    yhat=x[0]+p['a1']*gap1+p['a2']*gap2+p['ar']/2*(rs[0]-r1+rs[1]-r2)
    pihat=p['bpi']*pis[0]+(1-p['bpi'])*np.mean(pis[1:4])+p['by']*gap1
    h=p['ar']/2
    H=np.array([[1,-p['a1'],-p['a2'],0,-h*p['c'],-h*p['c'],0,-h,-h],[0,-p['by'],0,0,0,0,0,0,0]])
    S=H@P@H.T+R; K=np.linalg.solve(S,H@P).T
    x=x+K@np.array([obs[0]-yhat,obs[1]-pihat])
    I=np.eye(9)-K@H; P=I@P@I.T+K@R@K.T
    ys=[obs[0]]+ys; pis=[obs[1]]+pis; rs=[obs[2]]+rs
    if t%4==3: print(t, repr(float(p['c']*x[3]+x[6])),repr(float(x[3])),repr(float(obs[0]-x[0])))
