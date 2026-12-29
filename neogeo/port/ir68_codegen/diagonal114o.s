; A2 pointe sur le second échantillon de la tuile. Entre deux bords
; successifs, demander au moins un voisin dans le prolongement oblique.
guard:
    tst.w d6
    beq.s keep
    cmpi.w #39,d6
    beq.s keep
    move.l a2,d1
    sub.l a0,d1
    cmpi.w #2,d1
    beq.s keep
    cmpi.w #6402,d1
    bhs.s keep
    move.w (a4),d1
    move.w d1,d2
    lsr.w #2,d2
    andi.w #12,d2
    rol.w #4,d1
    andi.w #15,d1
    lea offsets(pc),a4
    move.w (a4,d2.w),d3
    cmp.w (a2,d3.w),d1
    beq.s adopt
    move.w 2(a4,d2.w),d3
    cmp.w (a2,d3.w),d1
    bne.s keep
adopt:
    movea.l a3,a4
    adda.l d0,a4
    adda.l d0,a4
    move.w (a4),d0
keep:
    rts
offsets:
    dc.w 156,-160,162,-162,-4,320,2,318
