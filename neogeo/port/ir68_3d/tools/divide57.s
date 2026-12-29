; ABI C m68k. Division signée 32 / 32 tronquée vers zéro.
; Préconditions de sdiv LLVM, diviseur non nul et quotient représentable.
; D2-D4 préservés. Utilisé pour les cas hors domaine de DIVS.W.
    movem.l d2-d4,-(sp)
    move.l 16(sp),d0
    move.l 20(sp),d1
    move.l d0,d4
    eor.l d1,d4
    tst.l d0
    bpl.s dividend
    neg.l d0
dividend:
    tst.l d1
    bpl.s divisor
    neg.l d1
divisor:
    moveq #0,d2
    moveq #31,d3
step:
    add.l d0,d0
    addx.l d2,d2
    cmp.l d1,d2
    blo.s next
    sub.l d1,d2
    addq.l #1,d0
next:
    dbra d3,step
    tst.l d4
    bpl.s positive
    neg.l d0
positive:
    movem.l (sp)+,d2-d4
    rts
