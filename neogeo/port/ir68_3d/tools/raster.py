"""Préparation hors ligne des astres et vues de coques, puis entrelacement de tuiles C."""
from math import sin,cos,pi,sqrt,atan2
from PIL import Image,ImageDraw
import math,random,struct
rnd=random.Random(680030)
def stars():
 im=Image.new('P',(512,256));d=ImageDraw.Draw(im)
 for _ in range(6200):
    x=rnd.randrange(512);y=round(40+.43*x+11*sin(x*.05)+rnd.gauss(0,14))%256
    d.point((x,y),fill=rnd.choices([1,2,3,4,5,6],[42,26,12,5,2,1])[0])
 for i in range(490):
    x=rnd.randrange(512);y=rnd.randrange(256)
    if i<9:
        d.line((x-1,y,x+1,y),fill=5);d.line((x,y-1,x,y+1),fill=5)
    d.point((x,y),fill=rnd.choice([3,5,6,6,7,8,9,10,11,12,13,14]))
 return im
# Bruit de valeur périodique pour la topographie à plusieurs échelles.
v=[rnd.uniform(-1,1) for i in range(65536)]
def noise(x,y):
 i=int(x//1);j=int(y//1);s=x-i;t=y-j
 s=s*s*(3-2*s);t=t*t*(3-2*t)
 h=(i+j*256)&65535
 return ((1-s)*v[h]+s*v[(h+1)&65535])*(1-t)+t*((1-s)*v[(h+256)&65535]+s*v[(h+257)&65535])
def fract(x,y):return noise(x,y)+.48*noise(2.2*x,2.2*y)+.23*noise(5*x,5*y)+.12*noise(12*x,12*y)
def body(mode):
 w,h,rad=[(256,256,123),(352,192,79),(256,256,124),(64,64,29)][mode]
 im=Image.new('P',(w,h));pix=im.load()
 for j in range(h):
    for i in range(w):
        x=(i+.5-w/2)/rad;y=(j+.5-h/2)/rad
        r=x*x+y*y
        if mode==1:
            a=.962*x-.272*y; b0=.272*x+.962*y
            rr=sqrt(a*a+(b0/.219)**2)
            if 1.26<rr<2.21 and (r>1 or b0>0):
                k=int(rr*rad)
                if k not in [103,112,128,129,130,132,161,165,166,168,169]:
                    pix[i,j]=[12,13,12,14,13,13,11,14,15,13,14][k%11] if a<.74 or b0<-.25 or a>1.47 else 11
                continue
        if r>1:
            if mode in (0,2) and r<1.035:pix[i,j]=15 if r<1.011 and x+y<.4 else (5 if x+y<.4 else 3)
            continue
        z=sqrt(1-r)
        l=-.70*x-.51*y+.49*z
        u=x/(.65+z);q=y/(.65+z)
        shade=l+(.035 if (i+j)%2 else -.035)
        if mode==0:
            coast=fract(5*u+3,4*q+7)+.18*noise(u*24,q*20)
            c=1 if l<-.12 else 2 if l<0 else min(7,3+int(4.5*shade))
            if l>=0 and coast>.27:c=9+min(2,max(0,int(2.9*shade)))
            cloud=fract(9*u+3*q,16*q+1.6*noise(6*u,5*q)+.55*u)
            if cloud>.53 and l>.03:c=12+min(2,int(2*l+cloud-.55))
            elif cloud>.34 and l>.16 and (i+j)%2:c=12
            if z<.22 and l>-.1:c=15 if z<.13 else 8
        elif mode==1:
            f=.272*x+.962*y+.028*noise(u*3,q*5)
            band=sin(f*27)+.6*sin(f*75)+.32*sin(f*127)
            c=max(1,min(10,round(3+shade*5+band)))
            if ((x+.31)*5)**2+((f-.12)*16)**2<1:c=5 if shade>.2 else 3
        else:
            c=max(1,min(10,round(2.6+shade*6+1.6*fract(8*u,9*q)+noise(u*39,q*39))))
            if mode==2 and l>.18 and z<.16:c=14
        pix[i,j]=c
 return im
def sun():
 im=Image.new('P',(64,64));draw=ImageDraw.Draw(im)
 for k in range(31,0,-1):
    for j in range(64):
        x=(j-32);y=k
        r=math.hypot(x,y)
        if r<22 and rnd.random()<(1-r/22)**2:
            for a in [-1,1]:draw.point((j,32+a*y),fill=max(1,int(6-r*.28)))
 for r,c in [(24,2),(14,4),(9,6)]:
    draw.line((32-r,32,32+r,32),fill=c);draw.line((32,32-r,32,32+r),fill=c)
 draw.ellipse((26,26,38,38),fill=6);draw.ellipse((27,27,37,37),fill=7)
 return im
def dot(a,b):return sum(x*y for x,y in zip(a,b))
def sub(a,b):return tuple(x-y for x,y in zip(a,b))
def add(a,b):return tuple(x+y for x,y in zip(a,b))
def scale(a,s):return tuple(x*s for x in a)
def length(a):return sqrt(dot(a,a))
def unit(a):return scale(a,1/length(a))
def cross(a,b):
 x,y,z=a;u,v,w=b
 return (y*w-z*v,z*u-x*w,x*v-y*u)
def centre(ps):return tuple(sum(a)/len(a)for a in zip(*ps))
def ship(m,a,alt=False):
 im=Image.new('P',(128,96));d=ImageDraw.Draw(im)
 yaw=a*pi/64;tilt=.42+.17*sin(yaw*2);bank=.21*cos(yaw)
 if alt:tilt=-.32+.14*cos(yaw);bank=.29*sin(yaw)
 def spin(p):
    x,y,z=p
    xx=x*cos(yaw)+z*sin(yaw);zz=z*cos(yaw)-x*sin(yaw)
    yy=y*cos(tilt)-zz*sin(tilt);zz=y*sin(tilt)+zz*cos(tilt)
    return (xx*cos(bank)-yy*sin(bank),yy*cos(bank)+xx*sin(bank),zz)
 def proj(v):
    x,y,z=v;s=1.09*240/(240-z)
    return (round(64+x*s),round(49-y*s))
 pts=list(map(spin,m['points']))
 def loop(poly):
    p=centre(poly);u=unit(sub(poly[0],p));n=max([cross(u,sub(t,p))for t in poly],key=length)
    n=unit(n)
    if dot(n,p)<0:n=scale(n,-1)
    v=cross(n,u)
    return sorted(poly,key=lambda t:atan2(dot(v,sub(t,p)),dot(u,sub(t,p)))),n,p
 def line(vs,k):d.line([proj(t) for t in vs],fill=k)
 def face(vs,k):d.polygon([proj(t)for t in vs],fill=k)
 def mix(t,u,r):return add(scale(t,1-r),scale(u,r))
 faces=[]
 for j,f in enumerate(m['faces0']):
    vs,n,p=loop([pts[x]for x in dict.fromkeys(f)])
    if dot(n,sub((0,0,240),p))<=0:continue
    light=dot(n,(-.63,.69,.36))
    col=max(2,min(10,round(5.3+light*4.5)))
    faces.append((p[2],j,vs,n,p,col))
 for _,j,vs,n,p,col in sorted(faces):
    if m['id']==26 and j>=13:continue
    face(vs,col)
    # Joints et bandes de livrée calculés sur la coque en coordonnées objet.
    if length(sub(vs[0],vs[1]))>20:
        inset=[mix(t,p,.12)for t in vs]
        line(inset+inset[:1],max(2,col-1))
    top=dot(n,spin((0,1,0)))>.5
    rear=dot(n,spin((0,0,-1)))>.96
    if rear:
        face([mix(t,p,.14)for t in vs],2)
        for side in (-1,1):
            q=add(p,spin((side*(8 if m['id']!=28 else 6),0,0)))
            for w,h,c in [(5,3.8,11),(4.5,2.7,12),(3.8,1.8,13),(2.6,.9,10)]:
                face([add(q,spin((x*w,y*h,0)))for x,y in [(-1,-1),(1,-1),(1,1),(-1,1)]],c)
    elif top and len(vs)>=3:
        if abs(dot(p,spin((1,0,0))))>14:
            edge=max(zip(vs,vs[1:]+vs[:1]),key=lambda t:length(sub(*t)))
            t,u=edge
            if dot(sub(t,u),spin((1,0,0)))<0:t,u=u,t
            for r,k in [(.22,11),(.265,12),(.31,13),(.44,2)]:
                line([mix(t,p,r),mix(u,p,r)],k)
        elif dot(p,spin((0,0,1)))>4:
            face([mix(t,p,.36)for t in vs],1)
            face([mix(t,p,.50)for t in vs],14)
            line([mix(vs[0],p,.55),mix(vs[1],p,.55)],15)
    for k,t in enumerate(vs):
        u=vs[(k+1)%len(vs)]
        line([t,u],max(1,col-2) if t[1]+u[1]<2*p[1] else min(10,col+1))
 # Feux de navigation
 for s,k in [(-1,12),(1,15)]:
    at=max(range(len(pts)),key=lambda i:s*m['points'][i][0])
    x,y=proj(pts[at])
    if pts[at][2]>-8:d.rectangle((x-1,y,x+1,y+1),fill=k)
 return im
# Tuiles indexées pour le compilateur Rust ir68_3d::tiles.
crom=bytearray(65536*256)
def emit(im,base):
 width,height=im.size
 assert width%16==height%16==0
 for x in range(0,width,16):
    for y in range(0,height,16):
        assert base<65536
        crom[base*256:(base+1)*256]=im.crop((x,y,x+16,y+16)).tobytes()
        base+=1
 return base

