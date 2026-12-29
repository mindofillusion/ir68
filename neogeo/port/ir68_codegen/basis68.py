"""Rotation de caméra Q12. Vérifier les deux arrondis par axe sur 68000."""
from pathlib import Path
import os,hashlib,struct,subprocess,tempfile,random,itertools
from verify68 import require,run
from object51 import Object
from lower import Keep
from fps68 import MUL

NAME='ir68_fps_basis'
DIGEST='bc992cea0712dd49042225e809a745ad4fdd67049a462fa5e7d499c2fc484468'

def audit(before,after):
    rng=random.Random(68005)
    memory=bytearray(0x110000)
    sp=0x10fe80
    regs=[0x15701900+i for i in range(15)]+[sp]
    for pc,code in [(0x810,MUL),(0x1000,before),(0x2000,after)]:
        memory[pc:pc+len(code)]=code
    costs=[0,0]
    values=(-32768,-16383,-1,0,1,16383,32767)
    angles=((0,4096),(4096,0),(-2896,2896),(4095,-3),(-4096,0),(-32768,32767))
    cases=[(x,y,c,s) for x,y in itertools.product(values,repeat=2) for c,s in angles]
    cases.extend(tuple(rng.randint(-32768,32767) for _ in range(4)) for i in range(256))
    for x,y,c,s in cases:
        depth=(x*c>>12)+(y*s>>12)
        side=(x*s>>12)-(y*c>>12)
        expected=(depth&65535)<<16 | (side&65535)
        for j in range(2):
            struct.pack_into('>I4i',memory,sp,0x600,x,y,c,s)
            out=run(memory,regs,0x1000*(j+1),0x600,0x100000,0x100000,sp-512)
            require(out[2:8]+out[10:15]==regs[2:8]+regs[10:15] and out[15]==sp+4,'ABI basis')
            require(out[0]==expected,f'Rotation Q12 {x,y,c,s} voie {j}')
            costs[j]+=out[16]
    require(costs[1]<costs[0],"Coût basis")
    return dict(cases=len(cases),cycles_rust=costs[0],cycles_selected=costs[1])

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
    if [(p,t&255,a) for p,t,a in links]!=[(p,1,0) for p in (32,58,72,100)]:return None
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
    return dict(kind='verified-basis',before=len(src),after=len(block),checks=checks,asm=asm.read_text())
