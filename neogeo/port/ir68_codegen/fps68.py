"""Spécialisation vérifiée du parcours de grille IR68. Aucune adresse de jeu."""
from pathlib import Path
import os,hashlib,struct,subprocess,tempfile,math,random
from verify68 import require,run
from object51 import Object
from lower import Keep
NAME='ir68_fps_strip32'
DIGEST='095e9ba90c088d8a75e2dad1c47095d32c5a71d1cc60a2861d396c5abfa208c7'
RELOCATIONS={DIGEST:(412,478,720),
    'e33492af577e139302d282cef2ca7fa5f49286d8e400d54fd29379968269f5c0':(450,502,754)}
MUL=bytes.fromhex('322f0004c2ef000a302f0006c0ef0008d24048414241302f0006c0ef000ad0814e75')
PASS=bytes(int(i in (0,16,19,27)) for i in range(32))
def audit(before,after):
    rng=random.Random(68000)
    memory=bytearray(0x110000)
    def put(p,data):memory[p:p+len(data)]=data
    put(0x810,MUL)
    put(0x1000,before)
    put(0x2000,after)
    put(0x3000,PASS)
    lo=0x100000
    hi=lo+256+4354
    sp=0x10fe80
    regs=[0x15701900+i for i in range(15)]+[sp]
    costs=[0,0]
    for k in range(152):
        if k%8==0:
            world=bytearray(32768)
            for i in range(4096):
                if k>=16:
                    for side in range(4):
                        if rng.randrange(5)==0:world[8*i+side]=rng.randrange(256)
                if k%16 or rng.randrange(7)==0:world[8*i+5:8*i+8]=rng.randbytes(3)
            put(0x4000,world)
        x,y=[(0,0),(16383,16383),(1,16383),(16384,3),(8192,8192),(255,256),(16200,200),(7936,7936)][k] if k<8 else (rng.randrange(16384),rng.randrange(16384))
        for i in range(32):
            a=math.tau*(i+k*19)/32
            dx,dy=round(math.cos(a)*256),round(math.sin(a)*256)
            if k<88:
                if i==31:dx=dy=0
            else:
                # Demi-vues cohérentes et passages par les composantes nulles.
                a=math.tau*(k-88)/64
                side=(i+32*(k%2)-31.5)*5/208
                dx=round((math.cos(a)+math.sin(a)*side)*256)
                dy=round((math.sin(a)-math.cos(a)*side)*256)
                if k%11==0 and i in (0,15,16,31):dx=0
                if k%13==0 and i in (1,14,17,30):dy=0
            step=lambda v:min(32000,round(65536/max(1,abs(v))))
            struct.pack_into('>4h',memory,0xc000+8*i,dx,dy,step(dx),step(dy))
        struct.pack_into('>6I',memory,sp,0x600,0x4000,0xc000,lo,lo+256,x<<16|y)
        start=bytearray(hi-lo)
        if k%3==2:
            struct.pack_into('>H',start,256,127)
            for i in range(127):
                struct.pack_into('>H',start,258+2*i,i)
                start[514+i]=1
        put(lo,start)
        prev=None
        for j in range(2):
            put(lo,start)
            put(sp-512,bytes(512))
            out=run(memory,regs,0x1000*(j+1),0x600,lo,hi,sp-512)
            require(out[2:8]+out[10:15]==regs[2:8]+regs[10:15] and out[15]==sp+4,'ABI strip32')
            costs[j]+=out[16]
            if j:require(memory[lo:hi]==prev,'Divergence strip32, scénario '+str(k))
            prev=memory[lo:hi]
    require(costs[1]<costs[0],"Coût strip32")
    return dict(rays=152*32,cycles_rust=costs[0],cycles_selected=costs[1])

def specialize(obj,name):
    if name!=NAME or os.getenv('IR68_FPS_GENERIC')=='1':return None
    section='.text.'+NAME
    if obj.names.count(section)!=1:return None
    ix=obj.names.index(section)
    src=bytearray(obj.contents(ix))
    positions=RELOCATIONS.get(hashlib.sha256(src).hexdigest())
    if positions is None:return None
    rel=[i for i,h in enumerate(obj.sh) if h[1]==4 and h[7]==ix]
    if len(rel)!=1:return None
    r=rel[0]
    syms=obj.syms[obj.sh[r][6]]
    links=list(struct.iter_unpack('>IIi',obj.contents(r)))
    if sorted((p,t&255) for p,t,a in links)!=[(p,1) for p in positions]:return None
    for p,t,offset in links:
        n,s,v,_,ty,_=syms[t>>8]
        if p==positions[2]:
            if ty!=3 or v or not obj.names[s].startswith('.rodata.'):return None
            # LLVM peut ranger plusieurs constantes de 32 octets dans la même
            # section. Seul l'élément référencé doit être la table exacte.
            pool=obj.contents(s)
            if (obj.names[s],obj.sh[s][9])!=('.rodata.cst32',32):
                if offset or pool!=PASS:return None
            elif (obj.sh[s][2]!=0x12 or len(pool)%32 or offset<0 or offset%32 or
                  pool[offset:offset+32]!=PASS):return None
            if any(h[1] in (4,9) and h[7]==s and h[5] for h in obj.sh):return None
            struct.pack_into('>I',src,p,0x3000)
        else:
            if offset or s or n!='__mulsi3':return None
            struct.pack_into('>I',src,p,0x810)
    asm=Path(__file__).with_suffix('.s')
    from grid_variants import variant
    source=asm.read_text()
    trials={}
    winner=None
    with tempfile.TemporaryDirectory() as td:
        dest=Path(td)/'code.bin'
        candidate=Path(td)/'candidate.s'
        for grouped,mask,label in [(False,False,'base'),(False,True,'mask'),
                                   (True,False,'quadrants'),(True,True,'quadrants-mask')]:
            if label!='base' and os.getenv('IR68_GRID_BASE')=='1':continue
            code=variant(source,grouped,mask)
            candidate.write_text(code)
            subprocess.run([os.environ.get('IR68_VASM','./vasmm68k_mot'),'-quiet','-m68000','-Fbin','-o',dest,candidate],check=True)
            blob=dest.read_bytes()
            if len(blob)>len(src):continue
            report=audit(src,blob)
            cost=report['cycles_selected']
            trials[label]=cost
            if winner is None or cost<winner[0]:
                winner=(cost,label,blob,report,code)
    if winner is None:return None
    _,choice,block,checks,selected=winner
    checks.update(grid_variant=choice,grid_cycles=trials)
    temp=Object(bytes(obj.raw))
    off,size=temp.sh[r][4:6]
    temp.raw[off:off+size]=bytes(size)
    struct.pack_into('>I',temp.raw,temp.base+40*r+20,0)
    staged=Object(bytes(temp.raw))
    try:staged.replace(name,block,False)
    except Keep:return None
    obj.raw[:]=staged.raw
    return dict(kind='verified-grid',before=len(src),after=len(block),checks=checks,asm=selected)
