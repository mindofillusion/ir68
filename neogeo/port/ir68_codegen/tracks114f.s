    org $6a00
    lea $102a00.l,a6
    lea 32(a6),a4
    lea $54000.l,a0
    move.w d6,d7
    cmpi.w #660,d7
    bls.s seek
    move.w #660,d7
seek:
    cmp.w 8(a0),d7
    bls.s found
    addq.l #8,a0
    bra.s seek
found:
    move.w 8(a0),d2
    sub.w (a0),d2
    sub.w (a0),d7
    movea.l a4,a1
    moveq #8,d3
actor:
    moveq #2,d4
axis:
    move.w 2(a0),d1
    move.w 10(a0),d0
    sub.w d1,d0
    muls.w d7,d0
    divs.w d2,d0
    add.w d1,d0
    move.w d0,(a1)+
    addq.l #2,a0
    dbra d4,axis
    lea 74(a0),a0
    dbra d3,actor
    move.w $1028a8.l,d0
    move.w $1028aa.l,d1
    asl.w #3,d0
    asl.w #3,d1
    add.w d0,(a4)
    add.w d1,2(a4)
    movem.w (a4),d0-d2
    lea 6(a4),a1
    moveq #7,d3
subtract:
    sub.w d0,(a1)+
    sub.w d1,(a1)+
    sub.w d2,(a1)+
    dbra d3,subtract
    lea $55000.l,a5
    bra.w drawflight
drawflight:
    lea $100000.l,a0
    move.l #$00010001,d0
    moveq #41,d1
    bsr.w band
    moveq #0,d0
    moveq #7,d1
    bsr.w band
    move.w (a5)+,16(a6)
next:
    move.w 16(a5),12(a6)
    move.w 18(a5),14(a6)
    movea.l a5,a0
    movea.l a6,a1
    move.w 20(a5),d0
    lea (a4,d0.w),a3
    bsr.w project
    move.w 22(a5),d0
    lea (a4,d0.w),a3
    bsr.w project
@SCAN@
project:
    move.w (a0)+,d0
    move.w (a0)+,d1
    move.w (a0)+,d2
    move.w (a0)+,d3
    asl.w #4,d3
    add.w 4(a3),d3
    asl.w #4,d0
    asl.w #4,d1
    asl.w #4,d2
    moveq #22,d6
    moveq #40,d7
    move.w (a3),d4
    move.w 2(a3),d5
    tst.w 14(a6)
    beq.s normal
    exg d6,d7
    exg d4,d5
normal:
    add.w d5,d0
    add.w d4,d1
    add.w d4,d2
@DIV@
