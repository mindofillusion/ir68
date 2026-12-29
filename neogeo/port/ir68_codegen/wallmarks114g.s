    org $7a00
    lea $56000.l,a0
    moveq #@COUNT@,d7
panel:
    move.w 4(a0),d2
    asl.w #4,d2
    sub.w 24(a6),d2
    move.w (a0),d0
    asl.w #4,d0
    sub.w 22(a6),d0
    ext.l d0
    asl.l #6,d0
    divs.w d2,d0
    addi.w #40,d0
    bmi.w reject
    lsr.w #1,d0
    move.w 10(a0),d3
    move.w d0,d4
    add.w d3,d4
    cmpi.w #40,d4
    bhi.w reject
    move.w 2(a0),d1
    ext.l d1
    asl.l #8,d1
    asl.l #2,d1
    divs.w d2,d1
    addi.w #22,d1
    cmpi.w #42,d1
    bhs.w reject
    lsr.w #1,d1
    mulu.w #25,d0
    add.w d1,d0
    add.w d0,d0
    lea $102000.l,a1
    adda.w d0,a1
    movea.l a1,a2
    move.w 6(a0),d5
    mulu.w #$1111,d5
    subq.w #1,d3
    move.w d3,d4
check:
    cmp.w (a2),d5
    bne.s reject
    lea 50(a2),a2
    dbra d4,check
    andi.w #$f000,d5
    or.w 8(a0),d5
write:
    move.w d5,(a1)
    addq.w #1,d5
    lea 50(a1),a1
    dbra d3,write
reject:
    lea 12(a0),a0
    dbra d7,panel
    rts
