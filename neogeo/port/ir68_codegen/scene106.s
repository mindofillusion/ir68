    movem.l d2-d7/a2-a6,-(sp)
    moveq #1,d0
    move.l 56(sp),d7
    cmpi.l #256,d7
    bhi.w end106
    move.l 64(sp),d6
    cmpi.l #512,d6
    bhi.w end106
    movea.l 48(sp),a3
    movea.l 52(sp),a0
    movea.l 68(sp),a1
    lea 6(a3),a2
    moveq #8,d5
checkcam:
    move.w (a2)+,d4
    addi.w #16384,d4
    cmpi.w #32768,d4
    bhi.w domain106
    dbra d5,checkcam
    subq.w #1,d7
    bmi.w draw106
next106:
@relative
    lea 6(a3),a2
@transform
    dbra d7,next106
draw106:
    movea.l 60(sp),a4
    movea.l 68(sp),a5
    movea.l 72(sp),a6
    subq.w #1,d6
    bmi.w success106
    move.l 56(sp),d5
    suba.w #104,sp
    move.w d5,96(sp)
    move.w d6,98(sp)
triangle:
    clr.w (a6)
    movea.l sp,a2
    lea 48(sp),a3
    movea.l a2,a1
    moveq #2,d6
gather:
    moveq #0,d0
    move.b (a4)+,d0
    cmp.w 96(sp),d0
    bhs.w index106
    move.w d0,d1
    add.w d0,d0
    add.w d1,d0
    add.w d0,d0
    lea (a5,d0.w),a0
    move.l (a0)+,(a1)+
    move.w (a0),(a1)+
    dbra d6,gather
    moveq #3,d5
    moveq #0,d7
plane106:
    movea.l a2,a0
    movea.l a3,a1
    move.w d5,d0
    add.w d0,d0
    add.w d5,d0
    add.w d0,d0
    lea -6(a2,d0.w),a2
    move.w d5,d6
    subq.w #1,d6
    moveq #0,d2
    exg a0,a2
    bsr.w dist106
    move.w d3,d4
    exg a0,a2
edge106:
    bsr.w dist106
    tst.w d3
    beq.s add106
    bmi.s leaving106
    tst.w d4
    bpl.s add106
    bsr.w intersection
    bra.s add106
leaving106:
    tst.w d4
    ble.s advance106
    bsr.w intersection
    bra.s advance106
add106:
    cmpi.w #8,d2
    bhs.w polygon106
    move.l (a0),(a1)+
    move.w 4(a0),(a1)+
    addq.w #1,d2
advance106:
    movea.l a0,a2
    lea 6(a0),a0
    move.w d3,d4
    dbra d6,edge106
    move.w d2,d5
    beq.w nextface
    movea.l a3,a2
    lea 48(sp),a3
    cmpa.l a2,a3
    bne.s swapped
    movea.l sp,a3
swapped:
    addq.w #1,d7
    cmpi.w #5,d7
    blo.w plane106
    cmpi.w #3,d5
    blo.s nextface
    move.w d5,(a6)
    lea 2(a6),a1
    subq.w #1,d5
project106:
    move.w (a2)+,d0
    move.w (a2)+,d1
    move.w (a2)+,d3
    muls.w #160,d0
    muls.w #100,d1
    divs.w d3,d0
    divs.w d3,d1
    addi.w #160,d0
    addi.w #100,d1
    move.w d0,(a1)+
    move.w d1,(a1)+
    move.w d3,(a1)+
    dbra d5,project106
nextface:
    lea 50(a6),a6
    subq.w #1,98(sp)
    bpl.w triangle
    adda.w #104,sp
success106:
    moveq #0,d0
end106:
    movem.l (sp)+,d2-d7/a2-a6
    rts
domain106:
    moveq #3,d0
    bra.s end106
index106:
    moveq #2,d0
    bra.s unwind106
polygon106:
    moveq #4,d0
unwind106:
    adda.w #104,sp
    bra.s end106

dist106:
    move.w 4(a0),d3
    tst.w d7
    beq.s near106
    cmpi.w #2,d7
    bhi.s vertical106
    move.w (a0),d0
    bra.s sign106
vertical106:
    move.w 2(a0),d0
sign106:
    btst #0,d7
    beq.s negative106
    add.w d0,d3
    rts
negative106:
    sub.w d0,d3
    rts
near106:
    subi.w #64,d3
    rts

intersection:
    cmpi.w #8,d2
    blo.s room106
    addq.l #4,sp
    bra.w polygon106
room106:
    addq.w #1,d2
    movem.l d2-d6/a0/a2,-(sp)
    tst.w d3
    bpl.s orient106
    exg a0,a2
    exg d3,d4
orient106:
    move.w d3,d2
    sub.w d4,d3
@interpolate
    tst.w d7
    bne.s side106
    move.w #64,4(a1)
    bra.s leave106
side106:
    move.w 4(a1),d0
    move.w d0,d1
    neg.w d1
    cmpi.w #2,d7
    bhi.s vert106
    btst #0,d7
    beq.s xmax106
    move.w d1,(a1)
    bra.s leave106
xmax106:
    move.w d0,(a1)
    bra.s leave106
vert106:
    cmp.w (a1),d0
    bge.s lower106
    move.w d0,(a1)
lower106:
    cmp.w (a1),d1
    ble.s ordinate106
    move.w d1,(a1)
ordinate106:
    btst #0,d7
    beq.s ymax106
    move.w d1,2(a1)
    bra.s leave106
ymax106:
    move.w d0,2(a1)
leave106:
    lea 6(a1),a1
    movem.l (sp)+,d2-d6/a0/a2
    rts
