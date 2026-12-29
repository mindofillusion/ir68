    org $5000
    jmp boot111
    dcb.b $5010-*,0
irq111:
    move.w #4,$3c000c.l
    movem.l d0-d2/a0-a2,-(sp)
    lea $102800.l,a2
    addq.l #1,(a2)
    cmpi.l #1,(a2)
    beq.w cold111
    subq.w #1,4(a2)
    bne.w done111
    move.w #3,4(a2)
    tst.w 6(a2)
    beq.w miss111
    move.w #1,$3c0004.l
    lea $102000.l,a0
    lea $3c0002.l,a1
    jsr upload111
    clr.w 6(a2)
    addq.w #1,8(a2)
    cmpi.w #96,8(a2)
    bne.s arm111
    clr.w 8(a2)
arm111:
    move.w #1,10(a2)
    bra.s done111
miss111:
    addq.w #1,12(a2)
    bra.s done111
cold111:
    move.w #1,$3c0004.l
    move.w #$8201,$3c0000.l
    lea $3c0002.l,a1
    moveq #0,d0
    move.w #380,d1
cold_loop:
    move.w d0,(a1)
    dbra d1,cold_loop
    lea $14000.l,a0
    lea $400000.l,a1
    move.w #127,d1
pal_loop:
    move.l (a0)+,(a1)+
    dbra d1,pal_loop
    move.w (a0),$401ffe.l
    move.w #3,4(a2)
    bra.s arm111
done111:
    movem.l (sp)+,d0-d2/a0-a2
    rte

boot111:
    move.w #$2700,sr
    lea $102800.l,a2
    clr.l (a2)
    clr.l 4(a2)
    clr.l 8(a2)
    clr.l 12(a2)
    move.w $14210.l,16(a2)
    move.b #0,$3a001b.l
    move.w #7,$3c000c.l
wait111:
    stop #$2000
    tst.w $10280a.l
    beq.s wait111
    clr.w $10280a.l
    bsr.w draw111
    move.w #1,$102806.l
    bra.s wait111

    dcb.b $5200-*,0
draw111:
    lea $102840.l,a6
    moveq #0,d7
    move.w $102808.l,d7
    move.l d7,d0
    andi.w #$fff0,d0
    lsl.l #7,d0
    movea.l #$10000,a5
    adda.l d0,a5
    andi.w #15,d7
    subq.w #8,d7
    moveq #2,d1
    movea.l a6,a0
camera111:
    move.w 6(a5),d0
    muls.w d7,d0
    add.w (a5)+,d0
    move.w d0,(a0)+
    dbra d1,camera111
    addq.l #6,a5
    move.w $102810.l,d0
    beq.s eye_ready111
    cmpi.w #1,d0
    bne.s jumps111
    move.l $102812.l,(a6)
    move.w $102816.l,4(a6)
    bra.s eye_ready111
jumps111:
    move.w $102808.l,d0
    move.w d0,d1
    muls.w #13,d1
    andi.w #31,d1
    subi.w #16,d1
    move.w d1,(a6)
    move.w d0,d1
    muls.w #7,d1
    andi.w #15,d1
    subq.w #5,d1
    move.w d1,2(a6)
    muls.w #11,d0
    andi.w #31,d0
    subi.w #16,d0
    move.w d0,4(a6)
eye_ready111:
    move.w (a5)+,d0
    ori.w #$fff0,d0
    move.w d0,d1
    swap d0
    move.w d1,d0
    lea $100000.l,a0
    moveq #49,d1
clear111:
    rept 40
    move.l d0,(a0)+
    endr
    dbra d1,clear111
    move.w (a5)+,6(a6)
    btst #0,7(a6)
    beq.w objects111
    lea $101040.l,a0
    moveq #40,d5
    sub.w 2(a6),d5
    muls.w #48,d5
    moveq #1,d4
floor111:
    move.l d5,d2
    divu.w d4,d2
    move.w d2,d0
    muls.w #-40,d0
    move.w (a6),d1
    muls.w #48,d1
    add.w d1,d0
    move.w d2,d1
    add.w 4(a6),d1
    muls.w #48,d1
    andi.w #2048,d1
    move.w d2,d3
    lsl.w #4,d3
    addq.w #3,d3
    tst.w d1
    beq.s light111
    addq.w #1,d3
light111:
    move.w d3,d6
    eori.w #7,d6
FLOOR_BLOCK
    addq.w #1,d4
    cmpi.w #25,d4
    bne.w floor111
objects111:
    move.w (a5)+,8(a6)
    beq.w hud111
next111:
    move.w 14(a5),d0
    muls.w d7,d0
    sub.w (a6),d0
    move.w 16(a5),d1
    muls.w d7,d1
    sub.w 2(a6),d1
    move.w 18(a5),d2
    muls.w d7,d2
    sub.w 4(a6),d2
    add.w 8(a5),d2
    move.w 10(a5),d6
    move.w d0,d3
    muls.w d6,d3
    sub.w d3,d2
    move.w 4(a5),d3
    add.w d1,d3
    add.w 6(a5),d1
ROW_SETUP
    muls.w #48,d3
    move.l d3,12(a6)
    muls.w #48,d1
    move.l d1,16(a6)
    move.w d0,d3
    add.w (a5),d3
    move.w d3,d4
    muls.w d6,d4
    add.w d2,d4
    muls.w #48,d3
    divs.w d4,d3
    addi.w #40,d3
    bpl.s positive111
    moveq #0,d3
positive111:
    add.w 2(a5),d0
    move.w d0,d4
    muls.w d6,d4
    add.w d2,d4
    muls.w #48,d0
    divs.w d4,d0
    addi.w #40,d0
    cmpi.w #79,d0
    ble.s right111
    moveq #79,d0
right111:
    sub.w d3,d0
    bmi.w skip111
    move.w d0,10(a6)
    move.w d3,d0
    subi.w #40,d0
    muls.w d6,d0
    moveq #48,d4
    sub.w d0,d4
    muls.w #48,d2
    move.l d2,20(a6)
    lea $100000.l,a2
    add.w d3,d3
    adda.w d3,a2
    move.w 10(a6),d5
    tst.w d6
    bne.w project111
    move.w 22(a6),d2
    andi.l #65535,d2
    divu.w #48,d2
    bra.s limits111
project111:
    move.l 20(a6),d2
    divu.w d4,d2
limits111:
ROW_LOOKUP
    move.l 12(a6),d0
    divs.w d2,d0
    addi.w #25,d0
    bpl.s top111
    moveq #0,d0
top111:
    move.l 16(a6),d1
    divs.w d2,d1
    addi.w #25,d1
    cmpi.w #49,d1
    ble.s bottom111
    moveq #49,d1
bottom111:
    sub.w d0,d1
    bpl.s visible111
    tst.w d6
    beq.s skip111
    bra.s advance111
visible111:
    mulu.w #160,d0
    lsl.w #4,d2
    or.w 12(a5),d2
    move.w d1,d3
    move.w d0,24(a6)
column111:
    lea (a2,d0.w),a1
pixels111:
DEPTH_TEST
    move.w d2,(a1)
behind111:
    lea 160(a1),a1
    dbra d1,pixels111
advance111:
    addq.l #2,a2
    sub.w d6,d4
    subq.w #1,d5
    bmi.s skip111
    tst.w d6
    bne.w project111
    move.w d3,d1
    move.w 24(a6),d0
    bra.s column111
skip111:
    lea 20(a5),a5
    subq.w #1,8(a6)
    bne.w next111
hud111:
    btst #1,7(a6)
    beq.w encode111
HUD_BLOCK
encode111:
    lea $100000.l,a0
    lea $102000.l,a1
    moveq #39,d6
    moveq #15,d5
pack111:
    movea.l a0,a2
    rept 25
    move.w (a2)+,d0
    lsl.w #4,d0
    move.w (a2),d1
    and.w d5,d1
    or.w d1,d0
    lsl.w #4,d0
    move.w 158(a2),d1
    and.w d5,d1
    or.w d1,d0
    lsl.w #4,d0
    move.w 160(a2),d1
    and.w d5,d1
    or.w d1,d0
    move.w d0,(a1)+
    lea 318(a2),a2
    endr
    addq.l #4,a0
    dbra d6,pack111
    rts
upload111:
UPLOAD_BLOCK
    rts
