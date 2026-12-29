"""Liaison de plans 3D statiques. Aucune liste de poses en ROM."""
from pathlib import Path
import struct,hashlib
from object51 import Object
from reuse105 import assemble

def native(folder):
    obj=Object((folder/'pulse.o').read_bytes())
    i=obj.names.index('.text.next114')
    if any(s[1] in (4,9) and s[7]==i for s in obj.sh):
        raise ValueError('relocalisation non admise')
    return bytes(obj.contents(i))

def specialize(raw,folder):
    # Dans cette version de LLVM, MOVE.W efface C sur le chemin sans
    # retenue attendue et Scc fournit 255. Ne jamais exécuter ce chemin
    # dans le lecteur. Requalifier les versions suivantes sur le banc.
    if hashlib.sha256(raw).hexdigest()!='d788fcb8a1686d2a42aed9dc99c2aa47f1766e2b0f0202ee8178c9b567094659':
        raise ValueError('profil de cadence non qualifié')
    return assemble(folder,'next',"""    movea.l 4(sp),a0
    movea.l 8(sp),a1
    moveq #2,d0
    move.w (a0),d1
    cmp.w (a1),d1
    bhs.s end114
    addq.w #1,(a0)
    moveq #1,d0
    tst.w d1
    beq.s end114
    move.w 2(a0),d1
    add.w 2(a1),d1
    cmp.w (a1),d1
    blo.s hold114
    sub.w (a1),d1
    move.w d1,2(a0)
end114:
    rts
hold114:
    subq.w #1,d1
    move.w d1,2(a0)
    moveq #0,d0
    rts
""")

def plans(records,full,base=0x30000):
    """Chaque entrée occupe 32 octets. Un plan sans modèle délègue au vol."""
    if not 1<=len(records)<=64 or base&1:raise ValueError('table')
    data=bytearray();head=bytearray()
    for ticks,count,start,end,sky,mode,objects in records:
        if not 1<=count<=ticks<=32768:raise ValueError('compte')
        if not 0<=sky<15 or mode not in (0,1,2,3) or len(objects)>192:
            raise ValueError('fond')
        for x,y,z in [start,end]:
            if abs(x)>128 or not -27<=y<=19 or abs(z)>256:raise ValueError('œil')
        delta=[b-a for a,b in zip(start,end)]
        offset=base+32*len(records)+len(data)
        head+=struct.pack('>HHI6h12x',ticks,ticks if full else count,offset,*start,*delta)
        data+=struct.pack('>3H',sky,mode,len(objects))
        for l,r,t,b,z,ink in objects:
            if not (l<=r and t<=b and 0<=ink<15):raise ValueError('surface')
            for x,y,depth in [start,end]:
                if not 32<=z-depth<=640 or max(abs(l-x),abs(r-x))>624 or max(abs(t-y),abs(b-y))>635:
                    raise ValueError('frustum')
            data+=struct.pack('>10h',l,r,t,b,z,0,ink,0,0,0)
    if base+len(head)+len(data)>0x100000:raise ValueError('ROM P')
    return bytes(head+data)
