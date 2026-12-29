"""Résolution de paires de tuiles directement composées par les segments.
A6 = blocs 16 x 8, A5 = dictionnaire, A4 = offsets, A3 = carte.
Le bloc résolu est effacé pour la vue suivante. Le fond est nul à l'entrée.
"""
def resolve():
    src="""    move.l a6,d4
cell60:
    movea.l a6,a0
    adda.w (a4)+,a0
    movea.l a0,a2
    moveq #0,d5
    move.l (a2)+,d6
"""+"    or.l (a2)+,d6\n"*7+"""    beq.w emit60
    movea.l a0,a2
    moveq #0,d1
"""
    src+="    move.w (a2)+,d0\n    rol.w #1,d1\n    eor.w d0,d1\n"*16
    return src+"""    move.w d1,d0
    lsr.w #6,d0
    eor.w d0,d1
    andi.w #1023,d1
    add.w d1,d1
    moveq #0,d2
    move.w (a5,d1.w),d2
    movea.l a5,a1
    adda.l d2,a1
try60:
    move.w (a1)+,d5
    bmi.s miss60
    move.w (a1)+,d6
    movea.l a0,a2
    movea.l a1,a6
    moveq #7,d2
match60:
    cmpm.l (a2)+,(a1)+
    dbne d2,match60
    beq.s clear60
    lea 32(a6),a1
    bra.s try60
clear60:
    movea.l d4,a6
    moveq #0,d2
"""+"    move.l d2,(a0)+\n"*8+"""emit60:
    move.w (a4)+,d3
    move.w d5,(a3,d3.w)
    move.w d6,64(a3,d3.w)
    dbra d7,cell60
    moveq #0,d0
    rts
miss60:
    moveq #-1,d0
    rts
"""

