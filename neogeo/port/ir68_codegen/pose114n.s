; Positionner huit sommets locaux i16. Les sinus et cosinus sont en Q14.
; a0 = entrée, a1 = sortie XYZ i32, a5 = paramètres, d7 = phase de tangage.
    move.w $102808.l,d0
    add.w 10(a5),d0
    bsr.w sincos
    move.w d1,d4
    move.w d2,d5
    move.w d7,d0
    bsr.w sincos
    move.w d1,d6
    move.w d2,d7
    move.w $102808.l,d0
    add.w d0,d0
    move.w (a2,d0.w),d0
    muls.w 8(a5),d0
    asl.l #2,d0
    swap d0
    add.w 2(a5),d0
    move.w d0,-(sp)
    moveq #7,d0
    move.w d0,-(sp)
rotate:
    move.w (a0)+,d0
    move.w (a0)+,d1
    move.w (a0)+,d2
    move.w d0,d3
    muls.w d4,d0
    muls.w d5,d3
    move.w d1,a3
    move.w d2,d1
    muls.w d5,d1
    sub.l d1,d0
    muls.w d4,d2
    add.l d3,d2
    asl.l #2,d0
    swap d0
    add.w 2(sp),d0
    ext.l d0
    move.l d0,(a1)+
    asl.l #2,d2
    swap d2
    move.w a3,d1
    move.w d1,d3
    muls.w d6,d1
    muls.w d7,d3
    move.w d2,d0
    muls.w d7,d0
    sub.l d0,d1
    muls.w d6,d2
    add.l d3,d2
    asl.l #2,d1
    swap d1
    add.w 4(a5),d1
    ext.l d1
    move.l d1,(a1)+
    asl.l #2,d2
    swap d2
    add.w 6(a5),d2
    ext.l d2
    move.l d2,(a1)+
    subq.w #1,(sp)
    bpl.s rotate
    addq.l #4,sp
    rts
sincos:
    lea $11000.l,a2
reduce:
    cmpi.w #96,d0
    blo.s sine
    subi.w #96,d0
    bra.s reduce
sine:
    add.w d0,d0
    move.w (a2,d0.w),d2
    addi.w #48,d0
    cmpi.w #192,d0
    blo.s cosine
    subi.w #192,d0
cosine:
    move.w (a2,d0.w),d1
    rts
