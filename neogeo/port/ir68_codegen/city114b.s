    org $7000
    lea $100000.l,a0
    move.l #$00010001,d0
    moveq #21,d1
    bsr.w band
    move.l #$00020002,d0
    cmpa.l #$10000,a5
    bne.s ground
    move.l #$000c000c,d0
ground:
    moveq #19,d1
    bsr.w band
    moveq #0,d0
    moveq #7,d1
    bsr.w band
    move.w (a5)+,16(a6)
next:
    move.w 20(a5),d0
    beq.s world
    cmpi.w #6,d0
    blo.s effects
    subq.w #6,d0
    cmp.w 20(a6),d0
    bne.w skip
    bra.s world
effects:
    cmpi.w #1,d0
    beq.s fixed
    tst.w 20(a6)
    beq.w skip
    cmpi.w #5,d0
    beq.s world
fixed:
    moveq #0,d4
    moveq #0,d5
    bra.s ready
world:
    move.w 22(a6),d4
    move.w 24(a6),d5
ready:
    move.w 16(a5),12(a6)
    move.w 18(a5),14(a6)
    movea.l a5,a0
    movea.l a6,a1
    bsr.w project
    bsr.w project
    movea.l a6,a0
    lea 6(a6),a1
    move.w (a1),d2
    cmp.w (a0),d2
    bge.s forward
    exg a0,a1
forward:
    move.w (a0),d7
    move.w (a1),d2
    move.w d2,18(a6)
    sub.w d7,d2
    bne.s slopes
    moveq #1,d2
slopes:
    move.w 2(a0),d0
    move.w 4(a0),d1
    move.w 2(a1),d3
    sub.w d0,d3
    beq.s slopeR
    asl.w #4,d3
    ext.l d3
    divs.w d2,d3
slopeR:
    move.w 4(a1),d4
    sub.w d1,d4
    beq.s endpoints
    asl.w #4,d4
    ext.l d4
    divs.w d2,d4
endpoints:
    asl.w #4,d0
    asl.w #4,d1
    move.w 12(a6),d5
scan:
    tst.w d7
    bmi.w advance
    move.w d0,d2
    asr.w #4,d2
    bpl.s clip
    moveq #0,d2
clip:
    move.w d1,d6
    asr.w #4,d6
    tst.w 14(a6)
    bne.s vert
    cmpi.w #50,d7
    bge.w skip
    cmpi.w #79,d6
    ble.s right
    moveq #79,d6
right:
    sub.w d2,d6
    bmi.s advance
    lea $100000.l,a0
    adda.w d2,a0
    adda.w d2,a0
    move.w d7,d2
    mulu.w #160,d2
    adda.w d2,a0
horiz:
    move.w d5,(a0)+
    dbra d6,horiz
    bra.s advance
vert:
    cmpi.w #80,d7
    bge.s skip
    cmpi.w #49,d6
    ble.s bottom
    moveq #49,d6
bottom:
    sub.w d2,d6
    bmi.s advance
    mulu.w #160,d2
    lea $100000.l,a0
    adda.w d2,a0
    adda.w d7,a0
    adda.w d7,a0
column:
    move.w d5,(a0)
    lea 160(a0),a0
    dbra d6,column
advance:
    add.w d3,d0
    add.w d4,d1
    addq.w #1,d7
    cmp.w 18(a6),d7
    ble.w scan
skip:
    lea 22(a5),a5
    subq.w #1,16(a6)
    bne.w next
    jmp $5200.l
band:
    rept 40
    move.l d0,(a0)+
    endr
    dbra d1,band
    rts
project:
    move.w (a0)+,d0
    move.w (a0)+,d1
    move.w (a0)+,d2
    move.w (a0)+,d3
    cmpi.w #64,d3
    bne.s scaled
    tst.w d4
    bne.s scaled
    tst.w d5
    bne.s scaled
    moveq #22,d6
    moveq #40,d7
    tst.w 14(a6)
    beq.w origin
    exg d6,d7
    bra.w origin
scaled:
    asl.w #4,d3
    sub.w d5,d3
    asl.w #4,d0
    asl.w #4,d1
    asl.w #4,d2
    moveq #22,d6
    moveq #40,d7
    tst.w 14(a6)
    beq.s normal
    exg d6,d7
    sub.w d4,d0
    bra.s perspective
normal:
    sub.w d4,d1
    sub.w d4,d2
perspective:
    ext.l d0
    asl.l #6,d0
    divs.w d3,d0
    ext.l d1
    asl.l #6,d1
    divs.w d3,d1
    ext.l d2
    asl.l #6,d2
    divs.w d3,d2
origin:
    add.w d6,d0
    add.w d7,d1
    add.w d7,d2
    move.w d0,(a1)+
    move.w d1,(a1)+
    move.w d2,(a1)+
    rts
