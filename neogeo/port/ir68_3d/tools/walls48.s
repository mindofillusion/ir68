    even
; Entrées préparées par city::submit. Les six champs temporaires commencent à +16.
; D0 à D7 et A0 à A5 sont disponibles après le retour de FRAME_RUST.
walls48:
    cmpi.w #5,$102060.l
    bne.w .done
    lea $109400.l,a0
    movea.l 12(a0),a2
    movea.l 28(a0),a1
    lea $109540.l,a3
    move.w (a0),d0
    addi.w #1920,d0
    cmpi.w #4095,d0
    ble.s .limit
    move.w #4095,d0
.limit:
    cmpi.w #192,d0
    bge.s .profile
    move.w #192,d0
.profile:
    move.w 2(a0),d5
    sub.w d0,d5
    move.w d0,d6
    mulu.w #3277,d6
    addi.l #16384,d6
    add.l d6,d6
    swap d6
    add.w d0,d0
    move.w (a2,d0.w),d4
    moveq #20,d7
.peak:
    move.w d5,d0
    lsr.w #8,d0
    add.w d0,d0
    andi.w #126,d0
    move.w (a1,d0.w),d1
    addq.w #2,d0
    andi.w #126,d0
    move.w (a1,d0.w),d2
    sub.w d1,d2
    moveq #0,d0
    move.b d5,d0
    muls.w d2,d0
    addi.l #128,d0
    asr.l #8,d0
    add.w d1,d0
    sub.w 4(a0),d0
    muls.w d4,d0
    addi.l #1024,d0
    asr.l #8,d0
    asr.l #3,d0
    bpl.s .above
    moveq #0,d0
.above:
    cmpi.w #15,d0
    ble.s .save
    moveq #15,d0
.save:
    move.w d0,(a3)+
    add.w d6,d5
    dbra d7,.peak
    ; Trois balises par section. Une seule focale, un seul zoom et un pied commun.
    lea $106040.l,a3
    move.w (a0),d6
    subi.w #144,d6
    moveq #11,d7
.row:
    cmpi.w #192,d6
    blt.w .behind
    move.w d6,d0
    cmpi.w #4095,d0
    ble.s .focal
    move.w #4095,d0
.focal:
    add.w d0,d0
    move.w (a2,d0.w),d0
    move.w d0,d4
    addi.w #32,d4
    lsr.w #6,d4
    addq.w #3,d4
    cmpi.w #16,d4
    ble.s .size
    moveq #16,d4
.size:
    move.w 4(a0),d3
    muls.w d0,d3
    addi.l #1024,d3
    asr.l #8,d3
    asr.l #3,d3
    addi.w #88,d3
    sub.w d4,d3
    cmpi.w #216,d3
    bge.w .behind
    cmpi.w #-112,d3
    blt.w .behind
    neg.w d3
    lsl.w #7,d3
    addq.w #1,d3
    move.w 2(a0),d2
    muls.w d0,d2
    addi.l #1024,d2
    asr.l #8,d2
    asr.l #3,d2
    neg.w d2
    addi.w #160,d2
    move.w d4,d1
    lsr.w #1,d1
    sub.w d1,d2
    move.w d0,d5
    lsl.w #4,d5
    sub.w d0,d5
    addi.w #128,d5
    lsr.w #8,d5
    move.w d4,d1
    lsl.w #8,d4
    lsl.w #4,d1
    add.w d1,d4
    subi.w #257,d4
    move.w d2,d0
    sub.w d5,d0
    bsr.s .beacon
    move.w d2,d0
    add.w d5,d0
    bsr.s .beacon
    move.w d2,d0
    bsr.s .beacon
    bra.s .advance
.behind:
    clr.w 2(a3)
    clr.w 10(a3)
    clr.w 18(a3)
    lea 24(a3),a3
.advance:
    subi.w #128,d6
    dbra d7,.row
    bra.s .district
.beacon:
    move.w d4,(a3)
    moveq #0,d1
    cmpi.w #-96,d0
    blt.s .outside
    cmpi.w #320,d0
    bge.s .outside
    move.w d3,d1
.outside:
    move.w d1,2(a3)
    lsl.w #7,d0
    move.w d0,4(a3)
    addq.l #8,a3
    rts
.district:
    movea.l 8(a0),a1
    movea.l 12(a0),a2
    lea 32(a0),a3
    lea magnify48.l,a4
    moveq #11,d7
.block:
    move.w 2(a1),d0
    add.w (a0),d0
    cmpi.w #192,d0
    blt.w .hide
    move.w d0,d1
    add.w 6(a1),d1
    move.w (a1),d5
    sub.w 2(a0),d5
    move.w d5,d2
    bpl.s .pos
    neg.w d2
.pos:
    cmp.w d1,d2
    bge.w .hide
    cmpi.w #4095,d0
    ble.s .near
    move.w #4095,d0
.near:
    cmpi.w #4095,d1
    ble.s .far
    move.w #4095,d1
.far:
    add.w d0,d0
    add.w d1,d1
    move.w (a2,d0.w),d4
    move.w (a2,d1.w),d6
    move.w d5,d0
    muls.w d4,d0
    addi.l #1024,d0
    asr.l #8,d0
    asr.l #3,d0
    addi.w #160,d0
    move.w d0,16(a0)
    muls.w d6,d5
    addi.l #1024,d5
    asr.l #8,d5
    asr.l #3,d5
    addi.w #160,d5
    sub.w d0,d5
    bpl.s .side
    neg.w d5
.side:
    cmpi.w #32,d5
    ble.s .width
    moveq #32,d5
.width:
    move.w d5,18(a0)
    move.w 4(a0),d2
    muls.w d4,d2
    addi.l #1024,d2
    asr.l #8,d2
    asr.l #3,d2
    move.w 4(a0),d5
    muls.w d6,d5
    addi.l #1024,d5
    asr.l #8,d5
    asr.l #3,d5
    sub.w d2,d5
    move.w d5,20(a0)
    addi.w #88,d2
    move.w d2,22(a0)
    move.w 8(a1),d3
    muls.w d4,d3
    addi.l #1024,d3
    asr.l #8,d3
    asr.l #3,d3
    muls.w 8(a1),d6
    addi.l #1024,d6
    asr.l #8,d6
    asr.l #3,d6
    sub.w d3,d6
    move.w d6,24(a0)
    move.w d3,26(a0)
    muls.w 4(a1),d4
    addi.l #1024,d4
    asr.l #8,d4
    asr.l #3,d4
    cmpi.w #32,d4
    ble.s .front
    moveq #32,d4
.front:
    tst.w (a1)
    bpl.s .split
    sub.w d4,d0
.split:
    move.w d4,d1
    lsr.w #1,d1
    sub.w d1,d4
    move.w d0,d5
    add.w d1,d5
    bsr.w .strip
    move.w d5,d0
    move.w d4,d1
    bsr.w .strip
    move.w 16(a0),d0
    move.w 18(a0),d4
    move.w d4,d1
    addq.w #1,d1
    lsr.w #1,d1
    move.w d0,d5
    tst.w (a1)
    bpl.s .right
    add.w d1,d5
    bra.s .oblique
.right:
    sub.w d1,d0
    sub.w d4,d5
.oblique:
    move.w 20(a0),d2
    move.w 24(a0),d3
    addq.w #2,d2
    addq.w #2,d3
    asr.w #2,d2
    asr.w #2,d3
    add.w 22(a0),d2
    add.w 26(a0),d3
    bsr.s .strip
    move.w d5,d0
    move.w d4,d1
    lsr.w #1,d1
    move.w 20(a0),d2
    move.w 24(a0),d3
    add.w d2,d2
    add.w d3,d3
    add.w 20(a0),d2
    add.w 24(a0),d3
    addq.w #2,d2
    addq.w #2,d3
    asr.w #2,d2
    asr.w #2,d3
    add.w 22(a0),d2
    add.w 26(a0),d3
    bsr.s .strip
    bra.s .next
.hide:
    clr.l 96(a3)
    clr.l 100(a3)
    addq.l #8,a3
.next:
    lea 10(a1),a1
    dbra d7,.block
.done:
    rts
; D0 abscisse, D1 largeur, D2 pied, D3 hauteur. D4 et D5 restent intacts.
.strip:
    tst.w d1
    beq.s .blank
    cmpi.w #320,d0
    bge.s .blank
    move.w d0,d6
    add.w d1,d6
    ble.s .blank
    cmpi.w #16,d2
    ble.s .blank
    move.w d3,d6
    cmpi.w #96,d6
    ble.s .high
    moveq #96,d6
.high:
    sub.w d2,d6
    cmpi.w #-224,d6
    ble.s .blank
    lsl.w #7,d0
    move.w d0,192(a3)
    move.w d6,d0
    lsl.w #7,d0
    ori.w #6,d0
    move.w d0,96(a3)
    add.w d2,d6
    subq.w #1,d1
    lsl.w #8,d1
    move.b (a4,d6.w),d1
    move.w d1,(a3)+
    rts
.blank:
    clr.w 96(a3)
    addq.w #2,a3
    rts
magnify48:
    dc.b 2,2,4,7,10,12,15,18,20,23,26,28,31,34,36,39,42,44,47,50,52,55,58,60,63,66,68,71,74,76,79,82,84,87,90,92,95,98,100,103,106,108,111,114,116,119,122,124,127,130,132,135,138,140,143,146,148,151,154,156,159,162,164,167,170,172,175,178,180,183,186,188,191,194,196,199,202,204,207,210,212,215,218,220,223,226,228,231,234,236,239,242,244,247,250,252,255
    even
