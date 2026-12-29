"""MC68000. Table préparée par bands::Layout, volumes visibles dans A0,
sortie non publiée dans A1, mémoire temporaire dans A2. D0 indique le succès
(zéro) ou l'échec. Ne publier la sortie qu'en cas de succès."""
import struct,subprocess
from pathlib import Path
def decode(layout):
    if len(layout)<8:raise ValueError("En-tête absent")
    version,n,priority,rows=struct.unpack_from('>4H',layout)
    if version!=1 or not 1<=n<=381 or not 0<=priority<=n or not 1<=rows<=224 or len(layout)!=8+n*8:
        raise ValueError("Dimensions incompatibles")
    seen=set()
    for i,top,dy,width in struct.iter_unpack('>4H',layout[8:]):
        if not (i<n and i not in seen and top+dy<rows and 1<=width<=381):
            raise ValueError("Groupe invalide")
        seen.add(i)
    return n,priority,rows
def lower(layout,folder,name):
    n,priority,rows=decode(layout)
    # Contrat du banc. Les 3 pointeurs sont chaînés à des zones distinctes.
    s=f"""    movem.l d2-d7/a2-a4,-(sp)
    lea $100300.l,a0
    lea $100500.l,a1
    lea $100700.l,a2
    lea table(pc),a3
    movea.l a2,a4
    move.w #{rows-1},d0
    moveq #96,d1
clear:
    move.b d1,(a4)+
    dbra d0,clear
    move.w #381,d7
    move.w #{n-1},d6
group:
    movem.w (a3)+,d0-d3
    clr.b (a1,d0.w)
    tst.b (a0,d0.w)
    beq.s advance
    cmp.w d3,d7
    bcs.s reject
    cmpi.w #96,d3
    bhi.s reject
    lea (a2,d1.w),a4
    move.w d2,d4
check:
    cmp.b (a4)+,d3
    bhi.s reject
    dbra d4,check
    lea (a2,d1.w),a4
commit:
    sub.b d3,(a4)+
    dbra d2,commit
    sub.w d3,d7
    move.b #1,(a1,d0.w)
advance:
    dbra d6,group
    moveq #0,d0
restore:
    movem.l (sp)+,d2-d7/a2-a4
    rts
reject:
    cmpi.w #{n-priority},d6
    bcs.s advance
    moveq #1,d0
    bra.s restore
table:
"""
    asm=Path(folder)/(name+'.s')
    asm.write_text(s)
    subprocess.run(['./vasmm68k_mot','-quiet','-m68000','-Fbin','-o',asm.with_suffix('.bin'),asm],check=True)
    return asm.with_suffix('.bin').read_bytes()+layout[8:]
