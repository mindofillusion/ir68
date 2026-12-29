    org $6d20
    cmpi.w #66,$102816.l
    beq.w redraw
    cmpi.w #1,$1027d4.l
    bhi.w redraw
    move.l 22(a6),d1
    cmp.l $1027d0.l,d1
    bne.w redraw
    move.w 20(a6),d3
    cmp.w $1027d4.l,d3
    beq.w ready
    cmpi.l #$VIEW,d1
    bne.w redraw
    lea $59800.l,a0
    lea $102000.l,a1
    move.w (a0)+,d7
    subq.w #1,d7
    bmi.s commit
    move.w d7,d6
    movea.l a0,a2
; Validation des mots sources en RAM. La liaison a déjà validé la ROM.
check:
    move.w (a0)+,d0
    move.w (a0)+,d1
    move.w (a0)+,d2
    tst.w d3
    bne.s forward
    exg d1,d2
forward:
    cmp.w (a1,d0.w),d1
    bne.s redraw
    dbra d7,check
    tst.w d3
    beq.s dark
light:
    move.w (a2)+,d0
    addq.l #2,a2
    move.w (a2)+,(a1,d0.w)
    dbra d6,light
    bra.s commit
dark:
    move.w (a2)+,d0
    move.w (a2)+,(a1,d0.w)
    addq.l #2,a2
    dbra d6,dark
    bra.s commit
redraw:
    move.l a5,-(sp)
    jsr $9800.l
    movea.l (sp)+,a5
    jsr $8200.l
    jsr $7e00.l
    jsr $7a00.l
    move.l 22(a6),$1027d0.l
commit:
    move.w 20(a6),$1027d4.l
ready:
    moveq #0,d0
    add.w d0,d0
    rts
