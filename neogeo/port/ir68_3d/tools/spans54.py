"""Génération du pilote 68000 à partir du noyau de référence IR68 46."""
from pathlib import Path
src=Path('port/ir68_3d/tools/spans46.s')
def make(fill=True,shade=True,video=True):
    s=src.read_text()
    if fill:
        # Deux intersections déjà en Q8. Le premier octet est la partie entière signée.
        s=s.replace("""    move.w (a1)+,d0
    move.w (a1)+,d1
    asr.w #8,d0
    asr.w #8,d1""","""    move.b (a1),d0
    ext.w d0
    move.b 2(a1),d1
    ext.w d1
    addq.l #4,a1""")
        # Deux constantes de segment ne changent pas pendant le parcours d'une face.
        s=s.replace('    move.w 2(a6),d3\n.line:', '    move.w 2(a6),d3\n    move.w d7,d4\n    addi.w #16,d4\n.line:')
        s=s.replace('    move.w d7,d2\n    cmpi.w #16,d1','    cmpi.w #16,d1').replace('    addi.w #16,d2\n    move.w d2,(a2)+','    move.w d4,(a2)+').replace('    add.w d1,d2\n    move.w d2,(a2)+','    add.w d7,d1\n    move.w d1,(a2)+')
    if shade:
        # Si le matériau est imposé, éviter entièrement les produits d'éclairage.
        s=s.replace('    move.w (a0)+,38(a6)','    move.w (a0)+,d6')
        s=s.replace('.front:\n',""".front:
    tst.w d6
    beq.s .light54
    move.w d6,d0
    subq.w #1,d0
    bra.s .plain
.light54:
""")
        s=s[:s.index('    tst.w 38(a6)\n    beq.s .plain')]+s[s.index('.plain:'):]
    if video:
        a=s.index('    move.w #1,$102098.l',s.index('flush46:'))
        b=s.index('.off:',a)
        old=s[a:s.index('.live:',a)]
        s=s[:a]+old+"""    clr.w $108328.l
.live:
    move.w #128,d0
    sub.w $108326.l,d0
    sub.w $10209c.l,d0
    add.w d0,d0
    move.w $108328.l,d1
    move.w d0,$108328.l
    cmp.w d0,d1
    bls.s .clear54
    move.w d0,d1
.clear54:
    move.w d0,d2
    lsl.w #5,d2
    addi.w #15424,d2
    lea $108000.l,a0
    adda.w d0,a0
    move.w d2,(a2)
    jmp .tiles54(pc,d0.w)
.tiles54:
    rept 128
    move.w (a0)+,(a1)
    endr
    move.w #1,4(a2)
    adda.w d1,a0
    move.w d1,d2
    lsr.w #1,d2
    addi.w #$82f1,d2
    move.w d2,(a2)
    jmp .y54(pc,d1.w)
.y54:
    rept 128
    move.w (a0)+,(a1)
    endr
    adda.w d0,a0
    move.w d0,d2
    lsr.w #1,d2
    addi.w #$84f1,d2
    move.w d2,(a2)
    jmp .x54(pc,d0.w)
.x54:
    rept 128
    move.w (a0)+,(a1)
    endr
    rts
"""+s[b:]
    return s

