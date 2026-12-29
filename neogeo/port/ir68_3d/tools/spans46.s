    even
mesh46:
    incbin "mesh46.bin"
; Entrée en fin de trame logique. La VRAM reste intacte jusqu'à la prochaine interruption.
render46:
    lea $108300.l,a6
    move.w $10209c.l,d0
    beq.s .single
    ; Effacer les lignes de l'escorte précédente avant de translater la coque principale.
    lea $108200.l,a0
    move.w 38(a6),d1
    add.w d1,d1
    suba.w d1,a0
    moveq #0,d1
    subq.w #1,d0
.clean:
    move.w d1,-(a0)
    dbra d0,.clean
    clr.w $10209c.l
.single:
    tst.w $102096.l
    beq.s .return
    bsr.w .object
    move.w $102096.l,$10209e.l
    tst.w $10209a.l
    beq.s .return
    lea $108f00.l,a6
    bsr.w .object
    move.w 38(a6),d0
    beq.s .return
    move.w $108326.l,d1
    move.w d1,d2
    add.w d0,d2
    cmp.w #128,d2
    bhi.s .over
    move.w d0,$10209c.l
    lea $108100.l,a0
    add.w d1,d1
    suba.w d1,a0
    lea $108d00.l,a1
    subq.w #1,d0
.join:
    move.w -(a1),-(a0)
    move.w 256(a1),256(a0)
    move.w 512(a1),512(a0)
    dbra d0,.join
.return:
    rts
.over:
    move.w #2,$108322.l
    rts
.object:
    tst.w $102098.l
    beq.w .rebuild
    move.w (a6),d0
    cmp.w 192(a6),d0
    bne.w .rebuild
    lea 6(a6),a0
    lea 198(a6),a1
    rept 6
    cmpm.l (a0)+,(a1)+
    bne.w .rebuild
    endr
    cmpm.w (a0)+,(a1)+
    bne.w .rebuild
; Même matrice, même focale, même matériau. Translation des seuls segments vivants.
    move.w 2(a6),d0
    sub.w 194(a6),d0
    move.w 4(a6),d1
    sub.w 196(a6),d1
    move.l 2(a6),194(a6)
    cmpa.l #$108300,a6
    bne.s .translate
    move.w #2,$102096.l
.translate:
    move.w d0,d2
    or.w d1,d2
    beq.w .done
    move.w 38(a6),d2
    subq.w #1,d2
    bmi.w .done
    lea -256(a6),a0
    lea (a6),a1
.shift:
    add.w d1,-(a0)
    add.w d0,-(a1)
    dbra d2,.shift
    rts
.rebuild:
    lea (a6),a0
    lea 192(a6),a1
    rept 8
    move.l (a0)+,(a1)+
    endr
    lea mesh46.l,a0
    move.w (a6),d0
    adda.w (a0,d0.w),a0
    move.w (a0)+,d7
    move.w (a0)+,32(a6)
    clr.w 34(a6)
    lea 64(a6),a4
    movea.l a4,a1
.project:
    movem.w (a0)+,d0-d2
    move.w d0,d3
    muls.w 20(a6),d3
    move.w d1,d4
    muls.w 22(a6),d4
    add.l d4,d3
    move.w d2,d4
    muls.w 24(a6),d4
    add.l d4,d3
    asr.l #8,d3
    move.w #256,d5
    sub.w d3,d5
    move.w d0,d3
    muls.w 8(a6),d3
    move.w d1,d4
    muls.w 10(a6),d4
    add.l d4,d3
    move.w d2,d4
    muls.w 12(a6),d4
    add.l d4,d3
    asr.l #8,d3
    muls.w 6(a6),d3
    divs.w d5,d3

    move.w d3,(a1)+
    move.w d0,d3
    muls.w 14(a6),d3
    move.w d1,d4
    muls.w 16(a6),d4
    add.l d4,d3
    move.w d2,d4
    muls.w 18(a6),d4
    add.l d4,d3
    asr.l #8,d3
    muls.w 6(a6),d3
    divs.w d5,d3
    asr.w #1,d3
    addi.w #24,d3
    lsl.w #2,d3
    move.w d3,(a1)+
    dbra d7,.project
    lea $108600.l,a2
    lea $108500.l,a1
    moveq #0,d0
    rept 48
    move.l d0,(a1)+
    endr
    lea $108400.l,a5
.face:
    movem.w (a0)+,d0-d2
    move.w (a0)+,d3
    move.w (a0)+,38(a6)
    move.w (a0)+,d7
    move.w d0,d4
    muls.w 20(a6),d4
    move.w d1,d5
    muls.w 22(a6),d5
    add.l d5,d4
    move.w d2,d5
    muls.w 24(a6),d5
    add.l d5,d4
    cmp.w d3,d4
    bgt.s .front
    add.w d7,d7
    lea 4(a0,d7.w),a0
    bra.w .next
.front:
    muls.w 26(a6),d0
    muls.w 28(a6),d1
    muls.w 30(a6),d2
    add.l d1,d0
    add.l d2,d0
    asr.l #8,d0
    asr.w #4,d0
    addq.w #1,d0
    bpl.s .min
    moveq #0,d0
.min:
    cmpi.w #4,d0
    ble.s .shade
    moveq #4,d0
.shade:
    tst.w 38(a6)
    beq.s .plain
    move.w 38(a6),d0
    subq.w #1,d0
.plain:
    lsl.w #4,d0
    addi.w #RUN46-1,d0
    move.w d0,36(a6)
    move.w #192,d5
    moveq #0,d6
; Contour cyclique, une intersection par sens de parcours. Intervalles [haut,bas[.
.edge:
    move.w (a0)+,d0
    move.w (a0),d1
    move.w 2(a4,d0.w),d2
    move.w 2(a4,d1.w),d3
    cmp.w d2,d3
    beq.s .skip
    move.w (a4,d0.w),d0
    move.w (a4,d1.w),d1
    movea.l a5,a1
    cmp.w d2,d3
    bgt.s .down
    exg d2,d3
    exg d0,d1
    addq.l #2,a1
.down:
    cmp.w d5,d2
    bge.s .low
    move.w d2,d5
.low:
    cmp.w d6,d3
    ble.s .high
    move.w d3,d6
.high:
    adda.w d2,a1
    sub.w d2,d3
    lsr.w #2,d3
    sub.w d0,d1
    ext.l d1
    asl.l #8,d1
    divs.w d3,d1
    lsl.w #8,d0
    move.w d1,d2
    asr.w #1,d2
    add.w d2,d0
    addi.w #128,d0
    subq.w #1,d3
.dda:
    move.w d0,(a1)
    addq.l #4,a1
    add.w d1,d0
    dbra d3,.dda
.skip:
    dbra d7,.edge
    addq.l #2,a0
    sub.w d5,d6
    ble.w .next
    lea (a5,d5.w),a1
    lea 256(a1),a3
    lsr.w #2,d6
    subq.w #1,d6

    move.w 36(a6),d7
    move.w 2(a6),d3
.line:
    move.w (a1)+,d0
    move.w (a1)+,d1
    asr.w #8,d0
    asr.w #8,d1
    cmp.w d0,d1
    beq.s .advance
    bgt.s .ordered
    exg d0,d1
.ordered:
    sub.w d0,d1
    lsl.w #7,d0
    add.w d3,d0
.span:
    cmpa.l #$108a00,a2
    bhs.s .full
    move.l (a3),(a2)
    move.l a2,(a3)
    addq.l #4,a2
    move.w d0,(a2)+
    move.w d7,d2
    cmpi.w #16,d1
    ble.s .last
    addi.w #16,d2
    move.w d2,(a2)+
    addi.w #2048,d0
    subi.w #16,d1
    bra.s .span
.last:
    add.w d1,d2
    move.w d2,(a2)+
.advance:
    addq.l #4,a3
    dbra d6,.line
.next:
    subq.w #1,32(a6)
    bpl.w .face
    bra.s .count
.full:
    move.w #1,34(a6)
.count:
; Parcours inverse des lignes. Les rangées transparentes des sprites de 16
; pixels restent derrière les deux rangées visibles des nouveaux segments.
    lea $108500.l,a3
    lea -512(a6),a2
    move.w 4(a6),d4
    moveq #47,d7
.row:
    move.l (a3)+,d1
    beq.s .empty
.copy:
    movea.l d1,a0
    move.l (a0)+,d1
    subq.l #2,a2
    move.w (a0)+,512(a2)
    move.w (a0)+,(a2)
    move.w d4,256(a2)
    tst.l d1
    bne.s .copy
.empty:
    subi.w #256,d4
    dbra d7,.row
    move.w a2,d0
    and.w #$1ff,d0
    lsr.w #1,d0
    move.w #128,d2
    sub.w d0,d2
    move.w d2,38(a6)
    moveq #0,d1
    subq.w #1,d0
    bmi.s .done
    lea 256(a2),a1
.clear:
    move.w d1,-(a1)
    dbra d0,.clear
.done:
    rts
; L'index de tuile porte à la fois la longueur et la nuance. Palette 7.
flush46:
    ; La restauration du ciel transfère déjà une carte entière.
    cmpi.w #4,$102062.l
    bne.s .begin
    rts
.begin:
    lea $3c0000.l,a2
    lea 2(a2),a1
    tst.w $102096.l
    beq.w .off
    move.w #64,4(a2)
    tst.w $102098.l
    bne.w .live
    move.w #1,$102098.l
    move.w #15425,(a2)
    move.w #$700,d0
    rept 128
    move.w d0,(a1)
    endr
.live:
    lea $108000.l,a0
    move.w #15424,(a2)
    rept 128
    move.w (a0)+,(a1)
    endr
    move.w #1,4(a2)
    move.w #$82f1,(a2)
    rept 128
    move.w (a0)+,(a1)
    endr
    move.w #$84f1,(a2)
    rept 128
    move.w (a0)+,(a1)
    endr
    rts
.off:
    tst.w $102098.l
    beq.w .end
    clr.w $102098.l
    move.w #64,4(a2)
    lea cartes+30848.l,a0
    move.w #15424,(a2)
    rept 128
    move.w (a0),(a1)
    lea 128(a0),a0
    endr
    lea cartes+30850.l,a0
    move.w #15425,(a2)
    rept 128
    move.w (a0),(a1)
    lea 128(a0),a0
    endr
    move.w #1,4(a2)
    move.w #$82f1,(a2)
    moveq #0,d0
    rept 104
    move.w d0,(a1)
    endr
    moveq #64,d1
    rept 19
    move.w d1,(a1)
    endr
    rept 5
    move.w d0,(a1)
    endr
.end:
    rts


