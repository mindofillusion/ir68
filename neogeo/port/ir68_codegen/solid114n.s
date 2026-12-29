    org $7800
; a0 = 8 sommets XYZ, a1 = 6 matériaux, a2 = grille, a3 = projection
; d4,d5,d6 = position caméra. Préserve a5,a6. d0 = 0 ou -1.
    link a6,#-196
    move.l a5,-(sp)
    move.l a1,-4(a6)
    move.l a2,-8(a6)
    move.l a3,-12(a6)
    moveq #7,d7
vertex:
    move.l (a0)+,d0
    sub.l d4,d0
    bvs.w reject
    move.l (a0)+,d1
    sub.l d5,d1
    bvs.w reject
    move.l (a0)+,d2
    sub.l d6,d2
    bvs.w reject
    cmpi.l #64,d2
    blt.w reject
    cmpi.l #32767,d2
    bgt.w reject
    move.w d0,d3
    ext.l d3
    cmp.l d3,d0
    bne.w reject
    asl.l #8,d0
    asl.l #3,d0
    divs.w d2,d0
    bvs.w reject
    bmi.s negative0
    addq.w #1,d0
negative0:
    asr.w #1,d0
    move.w d1,d3
    ext.l d3
    cmp.l d3,d1
    bne.w reject
    asl.l #8,d1
    asl.l #3,d1
    divs.w d2,d1
    bvs.w reject
    bmi.s negative1
    addq.w #1,d1
negative1:
    asr.w #1,d1
    addi.w #640,d0
    neg.w d1
    addi.w #352,d1
    move.w d0,(a3)+
    move.w d1,(a3)+
    addi.w #4096,d0
    cmpi.w #8191,d0
    bhi.w reject
    addi.w #4096,d1
    cmpi.w #8191,d1
    bhi.w reject
    dbra d7,vertex
    moveq #5,d7
inks:
    cmpi.b #14,1(a1)
    bhi.w reject
    addq.l #2,a1
    dbra d7,inks
    lea faces(pc),a4
    move.w #5,-14(a6)
face:
    movea.l -4(a6),a1
    move.w (a1)+,-16(a6)
    move.l a1,-4(a6)
    movea.l -12(a6),a3
@INIT@
    moveq #0,d6
    moveq #3,d7
area:
    move.w (a4)+,d0
    move.w (a4),d1
    move.w 0(a3,d0.w),d2
    muls.w 2(a3,d1.w),d2
    add.l d2,d6
    move.w 2(a3,d0.w),d2
@LIMIT@
    muls.w 0(a3,d1.w),d2
    sub.l d2,d6
    dbra d7,area
    tst.l d6
    ble.w advance
@CLEAR@
clear:
    move.l d0,(a0)+
    dbra d7,clear
    moveq #3,d7
edge:
    move.w (a4)+,d0
    move.w (a4),d1
    move.w 0(a3,d0.w),d2
    move.w 2(a3,d0.w),d3
    move.w 0(a3,d1.w),d4
    move.w 2(a3,d1.w),d5
    cmp.w d3,d5
    beq.w nextedge
    bgt.s sorted
    exg d2,d4
    exg d3,d5
sorted:
    move.w d3,d0
    addq.w #7,d0
    asr.w #4,d0
    bpl.s inside
    moveq #0,d0
inside:
    move.w d5,d6
    addq.w #7,d6
    asr.w #4,d6
    cmpi.w #42,d6
    ble.s clipped
    moveq #42,d6
clipped:
    sub.w d0,d6
    ble.w nextedge
    subq.w #1,d6
    lsl.w #2,d0
    lea -196(a6),a0
    adda.w d0,a0
    sub.w d3,d5
    sub.w d2,d4
@VERTICAL@
    lsl.w #2,d0
    addq.w #8,d0
    sub.w d3,d0
    muls.w d4,d0
    addq.w #8,d2
    muls.w d5,d2
    add.l d0,d2
    subq.l #1,d2
    ext.l d4
    asl.l #4,d4
    asl.w #4,d5
walk:
    move.l d2,d0
    divs.w d5,d0
    bsr.s bound
    add.l d4,d2
    dbra d6,walk
nextedge:
    dbra d7,edge
    bra.s spans
bound:
    tst.w d0
    bpl.s positive
    moveq #0,d0
positive:
    cmpi.w #80,d0
    ble.s cap
    moveq #80,d0
cap:
    cmp.w (a0),d0
    bge.s low
    move.w d0,(a0)
low:
    cmp.w 2(a0),d0
    ble.s high
    move.w d0,2(a0)
high:
    addq.l #4,a0
    rts
spans:
@START@
row:
    move.w (a0)+,d0
    move.w (a0)+,d1
    sub.w d0,d1
    ble.s nofill
    subq.w #1,d1
    add.w d0,d0
    lea (a1,d0.w),a2
fill:
    move.w d5,(a2)+
    dbra d1,fill
nofill:
    lea 160(a1),a1
    dbra d7,row
advance:
    addq.l #2,a4
    subq.w #1,-14(a6)
    bpl.w face
    moveq #0,d0
    bra.s done
reject:
    moveq #-1,d0
done:
    movea.l (sp)+,a5
    unlk a6
    rts
faces:
@FACES@
