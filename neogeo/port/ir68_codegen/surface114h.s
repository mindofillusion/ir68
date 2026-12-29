    org $7a00
    lea $57000.l,a0
    moveq #19,d7
panel:
    move.w 4(a0),d2
    asl.w #4,d2
    sub.w 24(a6),d2
    move.w (a0),d0
    asl.w #4,d0
    sub.w 22(a6),d0
    ext.l d0
    move.w 8(a0),d6
    cmpi.w #4050,d6
    bne.s regular
    asl.l #8,d0
    divs.w d2,d0
    move.w d0,d4
    andi.w #7,d4
    tst.w d0
    bpl.s subcell
    cmpi.w #4,d4
    bhi.s keep
subcell:
    andi.w #6,d4
    beq.s keep
    lsr.w #1,d4
    move.w d4,d6
    add.w d4,d6
    add.w d4,d6
    addi.w #4064,d6
keep:
    ext.l d0
    divs.w #4,d0
    bra.s position
regular:
    asl.l #6,d0
    divs.w d2,d0
position:
    movea.w d6,a4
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
    move.w d1,d4
    mulu.w #320,d4
    add.w d0,d4
    add.w d0,d4
    add.w d0,d4
    add.w d0,d4
    lea $100000.l,a3
    adda.w d4,a3
    mulu.w #25,d0
    add.w d1,d0
    add.w d0,d0
    lea $102000.l,a1
    adda.w d0,a1
    movea.l a1,a2
    move.l 12(a0),d6
    move.w 6(a0),d5
    mulu.w #$1111,d5
    subq.w #1,d3
    move.w d3,d4
check:
    cmp.w (a2),d5
    bne.s reject
    cmp.l (a3),d6
    bne.s reject
    cmp.l 160(a3),d6
    bne.s reject
    addq.l #4,a3
    lea 50(a2),a2
    dbra d4,check
    andi.w #$f000,d5
    move.w a4,d4
    or.w d4,d5
write:
    move.w d5,(a1)
    addq.w #1,d5
    lea 50(a1),a1
    dbra d3,write
reject:
    lea 16(a0),a0
    dbra d7,panel
    rts
