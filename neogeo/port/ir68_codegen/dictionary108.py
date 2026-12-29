"""Index de signatures côté programme. Aucune lecture des ROM graphiques par le CPU."""
from pathlib import Path
import struct
from reuse105 import assemble

def offsets(index,bits=10):
    if bits not in (8,10,12):raise ValueError("Préfixe invalide")
    if len(index) not in (6*2048,6*4096,6*8192):raise ValueError('Taille de banque')
    rows=list(struct.iter_unpack('>IH',index))
    if sorted(slot for _,slot in rows)!=list(range(len(rows))):raise ValueError('Emplacements')
    if not all(a[0]<b[0]for a,b in zip(rows,rows[1:])):raise ValueError('Ordre des clés')
    bounds=[]
    j=0
    for i in range((1<<bits)+1):
        while j<len(rows) and rows[j][0]>>(32-bits)<i:j+=1
        bounds.append(j)
    return struct.pack('>'+str(len(bounds))+'H',*bounds)

def lookup(folder,index,bits=10):
    """D0 signature, A0 table des préfixes, A1 index. D0 numéro ou -1.
    D1..D3 et A1 sont volatils. Réserver la validation aux formes connues.
    """
    prefix=offsets(index,bits)
    code=assemble(Path(folder),'lookup108_'+str(bits),f"""    move.l d0,d1
    swap d1
    lsr.w #{16-bits},d1
    add.w d1,d1
    move.w (a0,d1.w),d2
    move.w 2(a0,d1.w),d3
    sub.w d2,d3
    beq.s absent
    subq.w #1,d3
    mulu.w #6,d2
    adda.l d2,a1
seek108:
    cmp.l (a1),d0
    beq.s found
    blo.s absent
    addq.l #6,a1
    dbra d3,seek108
absent:
    moveq #-1,d0
    rts
found:
    moveq #0,d0
    move.w 4(a1),d0
    rts
""")
    return code,prefix

