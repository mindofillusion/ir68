"""Initialisation progressive des colonnes. La plage allouée est croissante
jusqu'à la prochaine remise à zéro du contexte. SCB3 est masqué au départ."""
from draw60 import burst
def emit(shrink):
    body=burst(shrink)
    a='    move.w #64,4(a2)\n'
    assert body.count(a)==1
    # D0 porte le dernier indice, déjà décrémenté. Réserver par pas de huit.
    init="""    move.w $100006.l,d2
    cmp.w d2,d0
    blo.w ready60
    move.w d0,d4
    addq.w #8,d4
    andi.w #-8,d4
    cmpi.w #381,d4
    bls.s fit60
    move.w #381,d4
fit60:
    move.w d4,$100006.l
    move.w d2,d5
    lsl.w #6,d5
    addi.w #65,d5
    move.w d5,(a2)
    sub.w d2,d4
    neg.w d4
    lsl.w #2,d4
    lea end60(pc),a4
    moveq #0,d1
    jsr (a4,d4.w)
"""
    if not shrink:init+="""    move.w #1,4(a2)
    addi.w #32769,d2
    move.w d2,(a2)
    move.w #4095,d1
    jsr (a4,d4.w)
    move.w #64,4(a2)
"""
    body=body.replace(a,a+init+'ready60:\n')
    return body+'    move.w d1,(a1)\n    nop\n'*381+'end60:\n    rts\n'
def start():
    return """    move.l #$100100,$100000.l
    clr.l $100004.l
    move.w #1,$3c0004.l
    rts
"""

