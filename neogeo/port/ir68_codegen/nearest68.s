    org 0
    movem.l d2-d7/a2-a3,-(sp)
    movea.l 36(sp),a0
    movea.l 40(sp),a1
    movea.l 44(sp),a2
    move.w 50(sp),d7
    move.w 54(sp),d5
    move.w 58(sp),d6
    moveq #0,d0
    moveq #0,d1
    tst.w d7
    beq done
    cmpi.w #134,d7
    bls.s point
    move.w #134,d7
point:
    move.w (a0),d2
    muls.w d5,d2
    lsl.l #4,d2
    swap d2
    move.w 2(a0),d3
    muls.w d6,d3
    lsl.l #4,d3
    swap d3
    add.w d3,d2
    cmpi.w #40,d2
    ble next
    cmpi.w #12,d0
    bne.s lateral
    cmp.w 44(a1),d2
    bhs next
lateral:
    move.w (a0),d3
    muls.w d6,d3
    lsl.l #4,d3
    swap d3
    move.w 2(a0),d4
    muls.w d5,d4
    lsl.l #4,d4
    swap d4
    sub.w d4,d3
    muls.w #208,d3
    move.l d3,d4
    asr.l #7,d4
    tst.w d4
    bpl.s positive
    neg.w d4
positive:
    addi.w #96,d2
    cmp.w d2,d4
    bge.s next
    subi.w #96,d2
    move.l d3,(a2)
    move.w d0,d4
    cmpi.w #12,d4
    beq.s full
    addq.w #1,d0
    bra.s start
full:
    subq.w #1,d4
start:
    lsl.w #2,d4
    lea (a1,d4.w),a3
search:
    cmpa.l a1,a3
    beq.s insert
    cmp.w -4(a3),d2
    bhs.s insert
    move.l -4(a3),(a3)
    subq.l #4,a3
    bra.s search
insert:
    move.w d2,(a3)
    move.w d1,2(a3)
next:
    addq.l #4,a0
    addq.l #4,a2
    addq.w #1,d1
    cmp.w d7,d1
    blo point
done:
    movem.l (sp)+,d2-d7/a2-a3
    rts
