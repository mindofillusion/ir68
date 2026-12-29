    org $7d00
rect:
    move.w (a0),d0
    bpl.s topok
    moveq #0,d0
topok:
    move.w (a1),d7
    cmpi.w #41,d7
    ble.s botok
    moveq #41,d7
botok:
    sub.w d0,d7
    bmi.w rectend
    move.w 2(a0),d2
    bpl.s leftok
    moveq #0,d2
leftok:
    move.w 4(a0),d6
    cmpi.w #79,d6
    ble.s rightok
    moveq #79,d6
rightok:
    sub.w d2,d6
    bmi.w rectend
    mulu.w #160,d0
    add.w d2,d2
    add.w d2,d0
    lea $100000.l,a0
    adda.w d0,a0
    move.w 12(a6),d5
    add.w d6,d6
    lea rectlast(pc),a1
    suba.w d6,a1
    move.w #158,d3
    sub.w d6,d3
rectrow:
    jmp (a1)
    rept 79
    move.w d5,(a0)+
    endr
rectlast:
    move.w d5,(a0)+
    adda.w d3,a0
    dbra d7,rectrow
rectend:
    rts
