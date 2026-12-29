    org $7e00
    lea $59200.l,a4
    move.w 4(a4),d0
    muls.w 24(a6),d0
    asr.l #8,d0
    add.w 2(a4),d0
    sub.w 22(a6),d0
    ext.l d0
    asl.l #8,d0
    asl.l #3,d0
    divs.w (a4),d0
    cmpi.w #-2304,d0
    blt.w finish
    cmpi.w #-1280,d0
    bgt.w finish
    move.w d0,d1
    move.w 4(a4),d0
    addi.w #160,d0
    lsl.w #8,d0
    addi.w #128,d0
    add.w d1,d0
    add.w d1,d0
    add.w d1,d0
    lea $58000.l,a3
    moveq #14,d7
    move.w #$2222,d6
row:
    move.w d0,d2
    lsr.w #8,d2
    add.w d1,d0
    move.w d0,d3
    lsr.w #8,d3
    sub.w d2,d3
    addi.w #9,d3
    lsl.w #6,d3
    move.w d2,d4
    andi.w #7,d4
    lsl.w #3,d4
    add.w d4,d3
    lea (a3,d3.w),a1
    lsr.w #3,d2
    subq.w #1,d2
    mulu.w #50,d2
    add.w d7,d2
    add.w d7,d2
    lea $102000.l,a0
    adda.w d2,a0
    cmpi.w #20,d7
    bne.s regular
    move.w #$2244,d6
regular:
@CELLS@
    lea 320(a3),a3
    addq.w #1,d7
    cmpi.w #21,d7
    blo.w row
    lea 8(a4),a4
    lea 2240(a3),a3
    moveq #1,d7
lip:
    move.w 2(a4),d2
    lsl.w #4,d2
    sub.w 24(a6),d2
    move.w (a4),d0
    ext.l d0
    asl.l #8,d0
    divs.w d2,d0
    addi.w #88,d0
    move.w 6(a4),d1
    move.w d1,d2
    lsl.w #3,d2
    sub.w d2,d0
    cmpi.w #8,d0
    bhs.s skip
    add.w d0,d0
    move.w (a3,d0.w),d5
    move.w 8(a4),d0
    mulu.w #50,d0
    add.w d1,d0
    add.w d1,d0
    lea $102000.l,a0
    adda.w d0,a0
    move.w 4(a4),d6
    move.w 10(a4),d3
    subq.w #1,d3
paint:
    cmp.w (a0),d6
    bne.s next
    move.w d5,(a0)
next:
    lea 50(a0),a0
    dbra d3,paint
skip:
    lea 12(a4),a4
    lea 16(a3),a3
    dbra d7,lip
finish:
    rts
