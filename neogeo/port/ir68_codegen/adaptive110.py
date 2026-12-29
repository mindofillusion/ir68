"""Transition IR68 sans allocation. D0.w = série × 256 + niveau, D1.b = masque.
Retour D0.l, détruit D1 et CCR. L'appelant valide les offres et le repli."""
from object51 import Object
from reuse105 import assemble
import struct
def lower(elf,u):
    obj=Object(elf)
    name='.ir68.adaptive'
    if obj.names.count(name)!=1:raise ValueError('Profil adaptatif absent ou dupliqué')
    idx=obj.names.index(name)
    if any(t[1] in (4,9) and t[7]==idx for t in obj.sh):raise ValueError('Profil relogeable')
    raw=bytes(obj.contents(idx))
    if len(raw)!=24:raise ValueError('Longueur de profil')
    version,n,wait,d,cycles,irq=struct.unpack('>6I',raw)
    if (version,n)!=(110,4) or not 1<=wait<=255 or not 1<=d<=255 or cycles!=202752*d or not 1<=irq<=17634:
        raise ValueError('Profil incompatible avec le banc à 12 MHz')
    rows=[]
    for level in range(5):
        row=[]
        for mask in range(16):
            legal=[i for i in range(5) if (mask|16)&(1<<i)]
            better=[i for i in legal if i<level]
            row.append(128+max(better) if level in legal and better else min(legal))
        rows.append('    dc.b '+','.join(map(str,row)))
    return assemble(u,'transition110',f"""    andi.w #15,d1
    lsl.b #4,d0
    or.b d0,d1
    lsr.b #4,d0
    move.b state110(pc,d1.w),d1
    bpl.s instant
    addi.w #256,d0
    cmpi.w #{wait*256},d0
    bhs.s promote
    andi.l #65535,d0
    rts
promote:
    andi.w #15,d1
instant:
    moveq #0,d0
    move.b d1,d0
    rts
state110:
""" + '\n'.join(rows)+'\n')

