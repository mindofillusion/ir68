    org $8000
    tst.w $102808.l
    bne.s input112
    lea $102900.l,a0
    moveq #20,d0
reset112:
    clr.l (a0)+
    dbra d0,reset112
    move.l #48,$102908.l
    move.l #-53,$102914.l
    move.l #4096,$10292c.l
input112:
    moveq #0,d0
    move.b $300000.l,d0
    not.b d0
    move.w d0,$102960.l
    move.l d0,-(sp)
    moveq #0,d0
    move.w $14210.l,d0
    move.l d0,-(sp)
    pea $102940.l
    pea $102900.l
    jsr $7000.l
    lea 16(sp),sp
    lea $102900.l,a0
    lea $102840.l,a6
    move.w 66(a0),(a6)
    move.w 70(a0),2(a6)
    move.w 74(a0),4(a6)
    lea $10000.l,a3
    lea $103000.l,a5
    move.w #7,(a5)
    move.w #1,2(a5)
    clr.w 4(a5)
    lea 6(a5),a4
    move.w (a3)+,d7
    subq.w #1,d7
loop112:
    moveq #0,d0
    moveq #0,d1
    moveq #0,d2
    move.w 12(a3),d3
    beq.w emit112
    cmpi.w #2,d3
    beq.w target112
    cmpi.w #7,d3
    beq.w compact112
    cmpi.w #3,d3
    beq.w shot112
    cmpi.w #5,d3
    beq.w burst112
    cmpi.w #4,d3
    beq.s gear112
    cmpi.w #6,d3
    beq.s basic112
    tst.w $14212.l
    bne.w skip112
    bra.s ship112
basic112:
    tst.w $14212.l
    beq.w skip112
    bra.s ship112
gear112:
    move.w 34(a0),d1
    beq.w skip112
    lsr.w #4,d1
ship112:
    move.w 6(a0),d0
    addi.w #34,d1
    sub.w 10(a0),d1
    move.w 14(a0),d2
    bra.w emit112
compact112:
    tst.w $14212.l
    beq.w skip112
    bra.s alive112
target112:
    tst.w $14212.l
    bne.w skip112
alive112:
    tst.w 30(a0)
    bne.w skip112
    bra.s enemy112
burst112:
    tst.w 42(a0)
    beq.w skip112
enemy112:
    move.w 22(a0),d0
    moveq #10,d1
    move.w #228,d2
    bra.w emit112
shot112:
    move.w 26(a0),d2
    beq.w skip112
    add.w 54(a0),d2
    move.w 58(a0),d0
    moveq #10,d1
emit112:
    add.w 8(a3),d2
    move.w d2,d4
    sub.w 4(a6),d4
    cmpi.w #32,d4
    blt.s skip112
    move.w d0,d4
    add.w (a3),d4
    move.w d4,(a4)+
    add.w 2(a3),d0
    move.w d0,(a4)+
    move.w d1,d4
    add.w 4(a3),d4
    move.w d4,(a4)+
    add.w 6(a3),d1
    move.w d1,(a4)+
    move.w d2,(a4)+
    clr.w (a4)+
    move.w 10(a3),(a4)+
    clr.l (a4)+
    clr.w (a4)+
    addq.w #1,4(a5)
skip112:
    lea 14(a3),a3
    dbra d7,loop112
    moveq #0,d7
    rts
