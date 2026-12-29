; A0 = huit XYZ.l caméra. A1 = six encres.w. D0.w = encre de coupe.
; A2 = 4000 encres.w. A3 = 3360 profondeurs.w. D0.l = 0 ou -1.
; Préserve A5 et A6. Validation des six polygones avant toute écriture.
    link a6,#-1120
    move.l a5,-(sp)
    move.l a0,-4(a6)
    move.l a1,-8(a6)
    move.l a2,-12(a6)
    move.l a3,-16(a6)
    move.w d0,-18(a6)
    cmpi.w #14,d0
    bhi.w reject
    moveq #5,d7
inks:
    cmpi.w #14,(a1)+
    bhi.w reject
    dbra d7,inks
    clr.w -20(a6)
    lea -1120(a6),a3
    moveq #7,d7
vertex:
    move.l (a0)+,d0
    move.l (a0)+,d1
    move.l (a0)+,d2
    move.l d0,d3
    addi.l #1024,d3
    cmpi.l #2047,d3
    bhi.w reject
    move.l d1,d3
    addi.l #1024,d3
    cmpi.l #2047,d3
    bhi.w reject
    move.l d2,d3
    addi.l #4096,d3
    cmpi.l #12287,d3
    bhi.w reject
    cmpi.w #64,d2
    bge.s project
    st -20(a6)
    clr.w 4(a3)
    addq.l #6,a3
    bra.w nextvertex
project:
    asl.l #8,d0
    asl.l #3,d0
    divs.w d2,d0
    bvs.w reject
    bmi.s negative0
    addq.w #1,d0
negative0:
    asr.w #1,d0
    asl.l #8,d1
    asl.l #3,d1
    divs.w d2,d1
    bvs.w reject
    bmi.s negative1
    addq.w #1,d1
negative1:
    asr.w #1,d1
    move.l #1048576,d3
    divu.w d2,d3
    bsr.w emit
nextvertex:
    dbra d7,vertex

; Descripteurs de 56 octets, au plus 8 points et la répétition du premier.
    lea table(pc),a4
    lea -1072(a6),a5
    moveq #5,d7
face:
    clr.w (a5)
    lea 2(a5),a3
    moveq #3,d6
segment:
    move.w (a4)+,d4
    move.w (a4),d5
    lea -1120(a6),a0
    tst.w 4(a0,d4.w)
    beq.s outside
    move.l 0(a0,d4.w),(a3)+
    move.w 4(a0,d4.w),(a3)+
    addq.w #1,(a5)
    tst.w 4(a0,d5.w)
    bne.w nextsegment
    exg d4,d5
    bra.s cut
outside:
    tst.w 4(a0,d5.w)
    beq.w nextsegment
cut:
; A4 désigne le second indice. 60 octets de table moins un mot.
; Le tampon des lignes est libre jusqu'à la fin des six découpages.
    move.w 58(a4),d0
    bmi.s firstcut
    neg.w d0
    movea.l 0(a6,d0.w),a0
    move.l (a0)+,(a3)+
    move.w (a0),(a3)+
    addq.w #1,(a5)
    bra.w nextsegment
firstcut:
    move.l a3,0(a6,d0.w)
    add.w d4,d4
    add.w d5,d5
    movea.l -4(a6),a0
    lea (a0,d5.w),a1
    adda.w d4,a0
    moveq #64,d4
    sub.w 10(a0),d4
    move.w 10(a1),d5
    sub.w 10(a0),d5
    move.w 2(a1),d0
    sub.w 2(a0),d0
    asl.w #4,d0
    muls.w d4,d0
    divs.w d5,d0
    move.w 2(a0),d3
    asl.w #4,d3
    add.w d3,d0
    move.w 6(a1),d1
    sub.w 6(a0),d1
    asl.w #4,d1
    muls.w d4,d1
    divs.w d5,d1
    move.w 6(a0),d3
    asl.w #4,d3
    add.w d3,d1
    move.w #16384,d3
    bsr.w emit
    addq.w #1,(a5)
nextsegment:
    dbra d6,segment
    move.l 2(a5),(a3)+
    move.w 6(a5),(a3)+
    lea 56(a5),a5
    addq.l #2,a4
    dbra d7,face
    tst.w -20(a6)
    beq.s nocap
    lea -400(a6),a0
    bsr.w clear
nocap:
    lea -1072(a6),a5
    moveq #5,d7
polygon:
    movea.l -8(a6),a1
    move.w (a1)+,-22(a6)
    move.l a1,-8(a6)
    move.w (a5),d6
    cmpi.w #3,d6
    blt.w advance
    subq.w #1,d6
    lea 2(a5),a3
; Sans coupe, les quatre sommets sont présents. Deux produits suffisent.
    tst.w -20(a6)
    bne.s clippedface
    move.w (a3),d5
    sub.w 12(a3),d5
    move.w 8(a3),d0
    sub.w 20(a3),d0
    muls.w d0,d5
    move.w 2(a3),d0
    sub.w 14(a3),d0
    move.w 6(a3),d1
    sub.w 18(a3),d1
    muls.w d1,d0
    sub.l d0,d5
    bra.s oriented
clippedface:
    moveq #0,d5
area:
    move.w (a3),d0
    muls.w 8(a3),d0
    add.l d0,d5
    move.w 2(a3),d0
    muls.w 6(a3),d0
    sub.l d0,d5
    cmpi.w #16384,4(a3)
    bne.s notcut
    cmpi.w #16384,10(a3)
    bne.s notcut
    movem.l d5-d6,-(sp)
    lea -400(a6),a0
    bsr.w edge
    movem.l (sp)+,d5-d6
notcut:
    addq.l #6,a3
    dbra d6,area
oriented:
    tst.l d5
    ble.w advance
    lea -736(a6),a0
    bsr.w clear
    move.w (a5),d6
    subq.w #1,d6
    lea 2(a5),a3
outline:
    move.w d6,-(sp)
    lea -736(a6),a0
    bsr.w edge
    move.w (sp)+,d6
    addq.l #6,a3
    dbra d6,outline
    lea -736(a6),a0
    bsr.w paint
advance:
    lea 56(a5),a5
    dbra d7,polygon
    tst.w -20(a6)
    beq.s done
    move.w -18(a6),-22(a6)
    lea -400(a6),a0
    bsr.w paint
done:
    moveq #0,d0
    bra.s leave
badpoint:
    addq.l #4,sp
reject:
    moveq #-1,d0
leave:
    movea.l (sp)+,a5
    unlk a6
    rts
emit:
    addi.w #640,d0
    neg.w d1
    addi.w #352,d1
    move.w d0,(a3)+
    move.w d1,(a3)+
    move.w d3,(a3)+
    addi.w #4096,d0
    cmpi.w #8191,d0
    bhi.s badpoint
    addi.w #4096,d1
    cmpi.w #8191,d1
    bhi.s badpoint
    rts
clear:
    move.l #$10000000,d0
    move.l #$efff0000,d1
    moveq #41,d2
wipe:
    move.l d0,(a0)+
    move.l d1,(a0)+
    dbra d2,wipe
    rts
; Deux intersections par ligne. On conserve les extrêmes d’une section.
edge:
    movea.l a3,a1
    lea 6(a3),a2
    move.w 2(a1),d0
    move.w 2(a2),d1
    cmp.w d0,d1
    beq.w ended
    bgt.s sorted
    exg d0,d1
    exg a1,a2
sorted:
    move.w d1,d5
    sub.w d0,d5
    addq.w #7,d0
    asr.w #4,d0
    bpl.s rowok
    moveq #0,d0
rowok:
    addq.w #7,d1
    asr.w #4,d1
    cmpi.w #42,d1
    ble.s endok
    moveq #42,d1
endok:
    sub.w d0,d1
    ble.w ended
    subq.w #1,d1
    move.w d1,d6
    lsl.w #3,d0
    adda.w d0,a0
    add.w d0,d0
    addq.w #8,d0
    sub.w 2(a1),d0
    move.w (a2),d3
    sub.w (a1),d3
    move.w 4(a2),d4
    sub.w 4(a1),d4
    move.w d0,d2
    muls.w d3,d2
    muls.w d4,d0
    ext.l d3
    asl.l #4,d3
    ext.l d4
    asl.l #4,d4
step:
    move.l d2,d1
    divs.w d5,d1
    swap d1
    tst.w d1
    ble.s rounded
    swap d1
    addq.w #1,d1
    bra.s ready
rounded:
    swap d1
ready:
    add.w (a1),d1
    move.w d1,-24(a6)
    move.l d0,d1
    divs.w d5,d1
    add.w 4(a1),d1
    move.w d1,-26(a6)
    move.l -26(a6),d1
    cmp.w (a0),d1
    bge.s low
    swap d1
    move.l d1,(a0)
    swap d1
low:
    cmp.w 4(a0),d1
    ble.s high
    swap d1
    move.l d1,4(a0)
high:
    addq.l #8,a0
    add.l d3,d2
    add.l d4,d0
    dbra d6,step
ended:
    rts
paint:
    move.l a5,-(sp)
    move.l d7,-(sp)
    movea.l -12(a6),a1
    movea.l -16(a6),a2
    move.w #41,-28(a6)
row:
    cmpi.w #4096,(a0)
    beq.w skip
    move.w (a0),d0
    move.w 4(a0),d1
    addq.w #7,d0
    asr.w #4,d0
    bpl.s validx
    moveq #0,d0
validx:
    addq.w #7,d1
    asr.w #4,d1
    cmpi.w #80,d1
    ble.s rightok
    moveq #80,d1
rightok:
    sub.w d0,d1
    ble.w skip
    subq.w #1,d1
    move.w d1,d7
    add.w d0,d0
    lea 0(a1,d0.w),a4
    lea 0(a2,d0.w),a5
    move.w 2(a0),d5
    move.w -22(a6),d6
    move.w 6(a0),d3
    sub.w d5,d3
    beq.w flat
    move.w 4(a0),d4
    sub.w (a0),d4
    lsl.w #3,d0
    addq.w #8,d0
    sub.w (a0),d0
    muls.w d3,d0
    ext.l d3
    asl.l #4,d3
    cmpi.w #4,d7
    blt.w pixel
; Quotient signé et reste positif. La largeur dépasse 64 quarts,
; les divisions initiales tiennent donc dans les mots du 68000.
    divs.w d4,d0
    add.w d0,d5
    swap d0
    divs.w d4,d3
    move.w d3,d1
    swap d3
    moveq #1,d2
    tst.w d3
    bmi.s negative
    tst.w d0
    bpl.s dda
negative:
    neg.w d3
    neg.w d0
    moveq #-1,d2
dda:
    cmp.w (a5),d5
    blo.s march
    bhi.s hit
    cmp.w (a4),d6
    bls.s march
hit:
    move.w d5,(a5)
    move.w d6,(a4)
march:
    add.w d1,d5
    add.w d3,d0
    cmp.w d4,d0
    blo.s carry
    sub.w d4,d0
    add.w d2,d5
carry:
    addq.l #2,a4
    addq.l #2,a5
    dbra d7,dda
    bra.s skip
pixel:
    move.l d0,d1
    divs.w d4,d1
    add.w d5,d1
    cmp.w (a5),d1
    blo.s next
    bhi.s write
    cmp.w (a4),d6
    bls.s next
write:
    move.w d1,(a5)
    move.w d6,(a4)
next:
    add.l d3,d0
    addq.l #2,a4
    addq.l #2,a5
    dbra d7,pixel
    bra.s skip
flat:
    cmp.w (a5),d5
    blo.s beyond
    bhi.s update
    cmp.w (a4),d6
    bls.s beyond
update:
    move.w d5,(a5)
    move.w d6,(a4)
beyond:
    addq.l #2,a4
    addq.l #2,a5
    dbra d7,flat
skip:
    lea 160(a1),a1
    lea 160(a2),a2
    addq.l #8,a0
    subq.w #1,-28(a6)
    bpl.w row
    move.l (sp)+,d7
    movea.l (sp)+,a5
    rts
table:
@FACES@
