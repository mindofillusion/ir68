; Si dy × pas dépasse 32767, décaler après la division.
    cmpi.w #@MAX_DY@,d5
    bgt.s wide
    asl.w #@SHIFT@,d5
    cmpi.w #4,d6
    blt.s walk
; Deux divisions par arête longue. Les restes sont normalisés pour
; garder le même résultat à chaque ligne, y compris pour dx négatif.
    divs.w d5,d2
    move.w d2,d1
    swap d2
    tst.w d2
    bpl.s startready
    add.w d5,d2
    subq.w #1,d1
startready:
    divs.w d5,d4
    move.w d4,d3
    swap d4
    tst.w d4
    bpl.s dda
    add.w d5,d4
    subq.w #1,d3
dda:
    move.w d1,d0
    bsr.w bound
    add.w d3,d1
    add.w d4,d2
    cmp.w d5,d2
    blo.s march
    sub.w d5,d2
    addq.w #1,d1
march:
    dbra d6,dda
    bra.s nextedge
wide:
    move.l d2,d0
    divs.w d5,d0
    asr.w #@SHIFT@,d0
    bsr.w bound
    add.l d4,d2
    dbra d6,wide
    bra.s nextedge
