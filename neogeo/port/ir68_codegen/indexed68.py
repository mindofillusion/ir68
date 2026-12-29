"""Spécialisation MC68000 des colonnes SCB. Vérifier chaque mot en ordre."""
from pathlib import Path
import ctypes as C
import os,hashlib,struct,subprocess,tempfile,random
from verify68 import require,run,core
from object51 import Object
from lower import Keep

NAME='ir68_fps_wall64'
DIGEST='ff00005d4a4258cdcf85edf6168d4af5af94c5944c384501496e6c63bbf8d4e2'
# Rust 1.85.1, après réassemblage IR68. L’audit reste obligatoire.
DIGESTS=(DIGEST,'1caf1c56ce0acc744bb6c4993e0276511d8dcd94f7800d9184ae5916b902c660')

def audit(before,after):
    lib=core()
    lib.ir68_trace.argtypes=[C.POINTER(C.c_uint32),C.c_uint]
    lib.ir68_trace.restype=C.c_uint
    memory=bytearray(0x110000)
    lo,sp=0x100100,0x10fe80
    regs=[0x15701900+i for i in range(15)]+[sp]
    trace=(C.c_uint32*(35*64))()
    costs=[0,0]
    rng=random.Random(68018)
    for start,block in [(0x1000,before),(0x2000,after)]:
        memory[start:start+len(block)]=block
    addresses=[rng.randrange(65536) for _ in range(32768)]
    struct.pack_into('>32768H',memory,0x8000,*addresses)
    total=0
    for case in range(96):
        theme=case%8
        bank=16 if theme in (0,1,4,7) else 0
        first=[21,32,117,128,1,317][case//8%6]
        near,far=[(375,1050),(0,0),(4096,4097),(900,900),(1,65535),(225,4020)][case//8%6]
        table=bytearray(rng.randint(1,255) for _ in range(4097))
        table[4096]=0
        table[:4]=bytes([1,2,254,255])
        memory[0x4000:0x5001]=table
        expected=[]
        heights=bytearray()
        for i in range(64):
            z=[0,1,2,3,374,375,376,1049,1050,1051,4095,4096][i] if i<12 else rng.randrange(4096)
            if case>=48 and i%3==0 or case==95:z=4096
            face=2*(1+(case+i)%31)+(i&1)
            edge=(i*17+case)&32767
            u=[0,63,rng.randrange(64)][i%3]
            struct.pack_into('>4H',memory,0x6000+i*8,z,u,edge,face)
            h=table[z]
            heights+=struct.pack('>H',((384+h//2)*128+16) if h else 0)
            if not h:continue
            material=(face>>1)-1
            base=1024*material+16*u
            pal=(48 if (z>=far or edge&1) else 16)+material
            attr=pal*256+(32 if material>=29 else bank)+int(z<near or face&1)
            slot=i+first
            expected.extend([32768+slot,0x10000+1023+h,slot*64])
            for t in range(16):
                expected.extend([0x10000+addresses[base+t],0x10000+attr])
        total+=len(expected)
        for j in range(2):
            memory[lo:lo+128]=bytes([0xa5])*128
            memory[sp-512:sp]=bytes(512)
            struct.pack_into('>7I',memory,sp,0x600,0x6000,lo,0x4000,bank<<16|first,near<<16|far,0x8000)
            lib.ir68_trace(trace,len(trace))
            try:
                out=run(memory,regs,0x1000*(j+1),0x600,lo,lo+128,sp-512)
            finally:
                n=lib.ir68_trace(None,0)
            require(out[2:8]+out[10:15]==regs[2:8]+regs[10:15] and out[15]==sp+4,'ABI wall64')
            require(memory[lo:lo+128]==heights,f'Hauteurs wall64 {case}/{j}')
            require(trace[:n]==expected,f'Transferts SCB wall64 {case}/{j}, {n} mots')
            costs[j]+=out[16]
    require(costs[1]<costs[0],'Coût wall64')
    return dict(cases=96,port_words=total,cycles_rust=costs[0],cycles_selected=costs[1])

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
    staged=Object(bytes(obj.raw))
    try:staged.replace(name,block,False)
    except Keep:return None
    obj.raw[:]=staged.raw
    return dict(kind='verified-wall64',before=len(src),after=len(block),checks=checks,asm=asm.read_text())

