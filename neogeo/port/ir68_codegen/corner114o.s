    tst.w d6
    beq.w plain
    cmpi.w #39,d6
    beq.w plain
    cmpa.l a0,a2
    beq.w plain
    move.l a2,d5
    sub.l a0,d5
    cmpi.w #6400,d5
    beq.w plain
    cmp.w d0,d1
    bne.s top
    cmp.w d0,d2
    bne.s left
    move.w d0,d1
    move.w d3,d0
    moveq #12,d2
    bra.s check
left:
    cmp.w d0,d3
    bne.s plain
    move.w d2,d0
    moveq #8,d2
    bra.s check
top:
    cmp.w d2,d3
    bne.s plain
    cmp.w d1,d2
    bne.s right
    moveq #0,d2
    bra.s check
right:
    cmp.w d0,d2
    bne.s plain
    exg d0,d1
    moveq #4,d2
check:
    tst.w d0
    beq.s plain
    tst.w d1
    beq.s plain
    lea adjacent(pc),a4
    move.w 0(a4,d2.w),d3
    cmp.w 0(a2,d3.w),d0
    beq.s bevel
    move.w 2(a4,d2.w),d3
    cmp.w 0(a2,d3.w),d0
    bne.s plain
bevel:
    ror.w #4,d0
    lsl.w #2,d2
    or.w d2,d0
    or.w d1,d0
    ori.w #$0f00,d0
    rts
adjacent:
    dc.w 158,-158,164,-160,-2,322,4,320
