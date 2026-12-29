"""Sélection stable Q12, comparaison au tri complet et au binaire Rust."""
from pathlib import Path
import os,hashlib,struct,subprocess,tempfile,random
from verify68 import require,run
from object51 import Object
from lower import Keep
from fps68 import MUL

NAME='ir68_fps_nearest'
DIGEST='4eec04d474315b1c40730d6a5ff74c1d1eeab6d623fa3aa5e7f459a561269325'

def signed(value):
    return ((value+32768)&65535)-32768

def audit(before,after):
    rng=random.Random(68006)
    memory=bytearray(0x110000)
    sp=0x10fe80
    regs=[0x15701900+i for i in range(15)]+[sp]
    for pc,code in [(0x810,MUL),(0x1000,before),(0x2000,after)]:
        memory[pc:pc+len(code)]=code
    costs=[0,0]
    src,lo,out,xs,hi=0x7800,0x100000,0x100016,0x100056,0x100284
    cases=0
    angles=((0,4096),(4096,0),(-2896,2896),(4095,-3),(-4096,0),(-32768,32767))
    for c,s in angles:
        for count in (0,1,11,12,13,64,128,134,65535):
            for mode in range(4):
                data=[(rng.randrange(-32768,32768),rng.randrange(-32768,32768)) for _ in range(134)]
                if mode==1:data=[(500-i,0) for i in range(134)]
                if mode==2:data=[(200,20)]*134
                if mode==3:data[:10]=[(40,0),(41,0),(41,84),(41,85),(-32768,32767),(32672,2),(0,0),(100,0),(32767,1),(200,-300)]
                target=bytearray([0xa5])*(hi-lo)
                best=[]
                for i,(x,y) in enumerate(data):
                    struct.pack_into('>hh',memory,src+4*i,x,y)
                    if i>=count:continue
                    d=signed((x*c>>12)+(y*s>>12))
                    z=208*signed((x*s>>12)-(y*c>>12))
                    if d<=40 or signed(abs(signed(z>>7)))>=signed(d+96):continue
                    best=sorted(best+[(d,i)])[:12]
                    if (d,i) in best:struct.pack_into('>i',target,xs-lo+4*i,z)
                for k,entry in enumerate(best):
                    struct.pack_into('>HH',target,out-lo+4*k,*entry)
                for j in range(2):
                    memory[lo:hi]=bytes([0xa5])*(hi-lo)
                    struct.pack_into('>5Iii',memory,sp,0x600,src,out,xs,count,c,s)
                    r=run(memory,regs,0x1000*(j+1),0x600,lo,hi,sp-512)
                    require(r[2:8]+r[10:15]==regs[2:8]+regs[10:15] and r[15]==sp+4,'ABI nearest')
                    require((r[0]&65535)==len(best) and memory[lo:hi]==target,f'Sélection {count,c,s,mode} voie {j} trouvé {r[0]&65535} attendu {len(best)}')
                    costs[j]+=r[16]
                cases+=1
    require(costs[1]<costs[0],"Coût nearest")
    return dict(cases=cases,cycles_rust=costs[0],cycles_selected=costs[1])

def specialize(obj,name):
    if name!=NAME or os.getenv('IR68_FPS_GENERIC')=='1':return None
    section='.text.'+NAME
    if obj.names.count(section)!=1:return None
    ix=obj.names.index(section)
    src=bytearray(obj.contents(ix))
    if hashlib.sha256(src).hexdigest()!=DIGEST:return None
    rel=[i for i,h in enumerate(obj.sh) if h[1]==4 and h[7]==ix]
    if len(rel)!=1:return None
    r=rel[0]
    syms=obj.syms[obj.sh[r][6]]
    links=list(struct.iter_unpack('>IIi',obj.contents(r)))
    if [(p,t&255,a) for p,t,a in links]!=[(p,1,0) for p in (180,208,338,360,382)]:return None
    for p,t,_ in links:
        n,s,*_=syms[t>>8]
        if s or n!='__mulsi3':return None
        struct.pack_into('>I',src,p,0x810)
    asm=Path(__file__).with_suffix('.s')
    with tempfile.TemporaryDirectory() as td:
        dest=Path(td)/'code.bin'
        subprocess.run([os.environ.get('IR68_VASM','./vasmm68k_mot'),'-quiet','-m68000','-Fbin','-o',dest,asm],check=True)
        block=dest.read_bytes()
    checks=audit(src,block)
    staged=Object(bytes(obj.raw))
    try:staged.replace(name,block,False,vector=True)
    except Keep:return None
    obj.raw[:]=staged.raw
    return dict(kind='verified-nearest',before=len(src),after=len(block),checks=checks,asm=asm.read_text())
