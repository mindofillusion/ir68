    org $7c00
    lea $57200.l,a0
    moveq #0,d6
    move.w 20(a6),d6
    tst.w $43000.l
    beq.s initial
    move.w $102816.l,d6
    subi.w #307,d6
    divu.w #3,d6
    andi.l #65535,d6
    divu.w #5,d6
    swap d6
initial:
    moveq #2,d7
vent:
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
    cmpi.w #80,d0
    bhs.w skip
    lsr.w #1,d0
    move.w 2(a0),d1
    ext.l d1
    asl.l #8,d1
    asl.l #2,d1
    divs.w d2,d1
    addi.w #22,d1
    cmpi.w #42,d1
    bhs.s skip
    lsr.w #1,d1
    move.w 6(a0),d3
    cmp.w d3,d1
    blo.s skip
    mulu.w #25,d0
    add.w d1,d0
    add.w d0,d0
    lea $102000.l,a1
    adda.w d0,a1
    movea.l a1,a2
    move.w d6,d5
    lsl.w #2,d5
    addi.w #$1ff0,d5
    sub.w d3,d5
    subq.w #1,d3
    move.w d3,d4
test:
    move.w -(a2),d0
    cmpi.w #$1111,d0
    beq.s valid
    tst.w 24(a6)
    bne.s skip
    subi.w #$1fec,d0
    cmpi.w #20,d0
    bhs.s skip
valid:
    dbra d4,test
place:
    move.w d5,-(a1)
    addq.w #1,d5
    dbra d3,place
skip:
    addq.l #8,a0
    addq.w #1,d6
    cmpi.w #5,d6
    blo.s ready
    moveq #0,d6
ready:
    dbra d7,vent
    rts
