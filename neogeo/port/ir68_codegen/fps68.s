    org 0
    movem.l d2-d7/a2-a6,-(sp)
    movea.l 48(sp),a0
    movea.l 52(sp),a1
    movea.l 56(sp),a2
    movea.l 60(sp),a3
    lea 256(a1),a5
    lea 258(a3),a6
    move.w 64(sp),d2
    cmpi.w #16384,d2
    bhs outside
    lsr.w #8,d2
    lsl.w #3,d2
    move.w 66(sp),d0
    cmpi.w #16384,d0
    bhs outside
    clr.b d0
    add.w d0,d0
    or.w d0,d2
    move.w d2,-(sp)
ray:
    move.w (sp),d2
    move.l #$00080001,d3
    move.l #$02000000,d4
    moveq #0,d0
    move.b 67(sp),d0
    tst.w (a1)
    beq.s zerox
    bpl.s plusx
    move.l #$fff80003,d3
    bra.s mulx
plusx:
    neg.w d0
    addi.w #256,d0
mulx:
    muls.w 4(a1),d0
    lsr.l #8,d0
    bra.s readyx
zerox:
    move.w #32000,d0
readyx:
    moveq #0,d1
    move.b 69(sp),d1
    tst.w 2(a1)
    beq.s zeroy
    bpl.s plusy
    move.l #$fe000002,d4
    bra.s muly
plusy:
    neg.w d1
    addi.w #256,d1
muly:
    muls.w 6(a1),d1
    lsr.l #8,d1
    bra.s readyy
zeroy:
    move.w #32000,d1
readyy:
    moveq #23,d5
step:
    cmpi.w #4096,d0
    blo.s visit
    cmpi.w #4096,d1
    bhs miss
visit:
    lea (a0,d2.w),a4
    move.l 4(a4),d6
    andi.l #$00ff1fff,d6
    beq.s choose
mark:
    move.w d2,d6
    lsr.w #3,d6
    tst.b (a6,d6.w)
    bne.s choose
    move.w (a3),d7
    cmpi.w #128,d7
    bhs.s choose
    addq.w #1,(a3)
    add.w d7,d7
    move.w d6,2(a3,d7.w)
    move.b #1,(a6,d6.w)
choose:
    cmp.w d1,d0
    bhi.s north
    moveq #0,d6
    move.b (a4,d3.w),d6
    beq.s xopen
    move.w d6,d7
    andi.w #62,d7
    beq.s xopen
    cmpi.w #32,d7
    beq.s xopen
    cmpi.w #38,d7
    beq.s xopen
    cmpi.w #54,d7
    bne hitx
xopen:
    add.w 4(a1),d0
    move.w d2,d6
    swap d3
    add.w d3,d2
    swap d3
    eor.w d2,d6
    btst #9,d6
    bne.s miss
    dbra d5,step
    bra.s miss
north:
    moveq #0,d6
    move.b (a4,d4.w),d6
    beq.s yopen
    move.w d6,d7
    andi.w #62,d7
    beq.s yopen
    cmpi.w #32,d7
    beq.s yopen
    cmpi.w #38,d7
    beq.s yopen
    cmpi.w #54,d7
    bne.s hity
yopen:
    add.w 6(a1),d1
    swap d4
    add.w d4,d2
    bmi.s miss
    swap d4
    dbra d5,step
miss:
    move.l #$10000000,(a2)+
    move.l #$ffff0000,(a2)+
    bra.s advance
hitx:
    move.w d0,(a2)+
    muls.w 2(a1),d0
    lsr.w #8,d0
    add.w 68(sp),d0
    or.w d3,d2
    cmpi.w #1,d3
    beq.s invert
    bra.s orient
hity:
    move.w d1,(a2)+
    move.w d1,d0
    muls.w (a1),d0
    lsr.w #8,d0
    add.w 66(sp),d0
    or.w d4,d2
    tst.w d4
    beq.s orient
invert:
    not.w d0
orient:
    btst #0,d6
    beq.s finish
    not.w d0
finish:
    lsr.w #2,d0
    andi.w #63,d0
    move.w d0,(a2)+
    move.w d2,(a2)+
    move.w d6,(a2)+
advance:
    addq.l #8,a1
    cmpa.l a5,a1
    bne ray
    addq.l #2,sp
done:
    movem.l (sp)+,d2-d7/a2-a6
    rts
outside:
    moveq #31,d0
blank:
    move.l #$10000000,(a2)+
    move.l #$ffff0000,(a2)+
    dbra d0,blank
    bra.s done
