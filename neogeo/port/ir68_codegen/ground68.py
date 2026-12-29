"""Sélection bornée du transfert de plans pour 20 colonnes et deux surfaces."""
from pathlib import Path
import ctypes as C
import os,hashlib,struct,subprocess,tempfile,random
from verify68 import require,run,core
from object51 import Object
from lower import Keep

NAME='ir68_fps_ground140'
DIGEST='32992a3e31a4976e79656acdc08a70ea6fc88d93f2e47c6d3d5679715a0eeb82'
# Rust 1.85.1, après réassemblage IR68. L’audit reste obligatoire.
DIGESTS=(DIGEST,'526ce399155889bf187afcd9d0c0c0560846ceca9b9158fd7e7e12331b1c46b7')

def audit(before,after):
    lib=core()
    lib.ir68_trace.argtypes=[C.POINTER(C.c_uint32),C.c_uint]
    lib.ir68_trace.restype=C.c_uint
    memory=bytearray(0x110000)
    sp=0x10fe80
    regs=[0x15701900+i for i in range(15)]+[sp]
    trace=(C.c_uint32*580)()
    costs=[[0,0],[0,0]]
    rng=random.Random(680140)
    for start,block in [(0x1000,before),(0x2000,after)]:
        memory[start:start+len(block)]=block
    for case in range(256):
        mode=case//128
        theme=case%8
        slots=[(rng.randrange(49153 if k<2 else 59393),(151+k%2)*256+16*rng.randrange(8)) for k in range(4)]
        struct.pack_into('>8H',memory,0x5000,*(w for pair in slots for w in pair))
        first=1+96*((case//8)%2)
        xy=[0,65535,0x1fe0,0xe01f,0x20ff,0xff20,0xff00,0x00ff][(case//16)%8]
        expected=[]
        for col in range(20):
            expected.append((first+col)*64)
            tiles=[[],[]]
            for row in range(7):
                near=row==0
                n=16 if near else 8
                group=rng.randrange(64 if near else 96)
                x,y=rng.randrange(256),rng.randrange(256)
                if mode and near:
                    x,y=16*(col%16),16*((case+col)%16)
                struct.pack_into('>BBH',memory,0x4000+4*(col*7+row),x,y,group*n*n)
                a=((x+(xy>>8))%256)//(256//n)
                b=((y+(xy&255))%256)//(256//n)
                for side in range(2):
                    start,pal=slots[(0 if near else 2)+side]
                    width=8 if near and side==0 and theme==7 else n
                    tiles[side].append((start+group*width*width+(a%width)*width+b%width,pal))
            for tile,pal in tiles[0]+tiles[1][::-1]:
                expected.extend([65536+tile,65536+pal])
        for j in range(2):
            memory[sp-512:sp]=bytes(512)
            struct.pack_into('>5I',memory,sp,0x600,0x4000,(theme<<24)|(case<<16)|xy,0x5000,first)
            lib.ir68_trace(trace,len(trace))
            try:
                out=run(memory,regs,0x1000*(j+1),0x600,0x100000,0x100000,sp-512)
            finally:
                n=lib.ir68_trace(None,0)
            require(out[2:8]+out[10:15]==regs[2:8]+regs[10:15] and out[15]==sp+4,'ABI ground140')
            require(n==580 and trace[:n]==expected,f'Plans SCB {case}/{j}, {n} mots')
            costs[mode][j]+=out[16]
    return dict(cases=256,port_words=256*580,cycles_rust=sum(v[0] for v in costs),
                cycles_selected=sum(v[1] for v in costs),by_set=costs)

def specialize(obj,name):
    if name!=NAME or os.getenv('IR68_FPS_GENERIC')=='1':return None
    section='.text.'+NAME
    if obj.names.count(section)!=1:return None
    ix=obj.names.index(section)
    src=obj.contents(ix)
    if hashlib.sha256(src).hexdigest() not in DIGESTS:return None
    if any(h[1] in (4,9) and h[7]==ix for h in obj.sh):return None
    asm=Path(__file__).with_suffix('.s')
    with tempfile.TemporaryDirectory() as td:
        dest=Path(td)/'code.bin'
        subprocess.run([os.environ.get('IR68_VASM','./vasmm68k_mot'),'-quiet','-m68000','-Fbin','-o',dest,asm],check=True)
        block=dest.read_bytes()
    checks=audit(src,block)
    if any(selected>=rust for rust,selected in checks["by_set"]):return None
    staged=Object(bytes(obj.raw))
    try:staged.replace(name,block,False)
    except Keep:return None
    obj.raw[:]=staged.raw
    return dict(kind='verified-ground140',before=len(src),after=len(block),checks=checks,asm=asm.read_text())

