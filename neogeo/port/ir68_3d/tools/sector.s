    dcb.b $900-*,0
; C ABI. Coordonnées X:Y, tampon de 62 fois 6 octets, index de nom.
; Contrat de galaxy::sector_fast. Tables immuables produites par fast.py.
sector32:
    move.l 4(sp),d0
    move.w 4(sp),d1
    lsl.w #6,d1
    add.w d0,d1
    and.w #1023,d1
    add.w d1,d1
    lea lookup32.l,a0
    move.w (a0,d1.w),d1
    beq.s .normal
    adda.w d1,a0
    cmp.l (a0)+,d0
    bne.s .normal
    movea.l 12(sp),a1
    move.w (a0)+,(a1)
    moveq #0,d0
    move.w (a0)+,d0
    beq.s .done
    movea.l 8(sp),a1
    move.w d0,d1
    subq.w #1,d1
.copy:
    move.l (a0)+,(a1)+
    move.w (a0)+,(a1)+
    dbra d1,.copy
.done:
    rts
.normal:
    movea.l 12(sp),a1
    move.w #$ffff,(a1)
    move.w 4(sp),d1
    or.w d0,d1
    cmp.w #8192,d1
    bhs.w .outside
    movem.l d2-d6,-(sp)
    move.w 24(sp),d1
    move.w d1,d2
    move.w d0,d3
    and.w #$1fc0,d0
    add.w d0,d0
    lsr.w #6,d1
    add.w d1,d0
    lea grid32.l,a0
    adda.w d0,a0
    ; Coordonnées locales Q15. Développer une interpolation bilinéaire.
    and.w #63,d2
    and.w #63,d3
    moveq #9,d4
    lsl.w d4,d2
    lsl.w d4,d3
    moveq #0,d0
    moveq #0,d1
    moveq #0,d5
    moveq #0,d6
    move.b (a0),d0
    move.b 1(a0),d1
    move.b 128(a0),d6
    move.b 129(a0),d5
    sub.w d0,d1
    sub.w d1,d5
    sub.w d6,d5
    sub.w d0,d6
    muls.w d2,d1
    muls.w d3,d6
    muls.w d2,d3
    add.l d3,d3
    swap d3
    muls.w d3,d5
    add.l d6,d1
    add.l d5,d1
    add.l d1,d1
    swap d0
    add.l d1,d0
    lsr.l #8,d0
    add.w d0,d2
    eor.w d3,d2
    lsr.w #4,d2
    and.w #254,d2
    lea perturb32.l,a0
    mulu.w (a0,d2.w),d0
    swap d0
    lsr.w #8,d0
    lsr.w #2,d0
    beq.s .empty
    cmp.w #62,d0
    bls.s .bounded
    moveq #62,d0
.bounded:
    move.w d0,d2
    move.w d0,d6
    subq.w #1,d2
    move.l 24(sp),d0
    move.l d0,d1
    swap d1
    rept 3
    add.l d0,d1
    rol.l #3,d0
    add.l d1,d0
    rol.l #5,d1
    endr
    movea.l 28(sp),a1
    lea traits32.l,a0
    move.l #$09000000,d5
.loop:
    add.l d0,d1
    rol.l #3,d0
    add.l d1,d0
    rol.l #5,d1
    move.l d0,d3
    and.l #$ffffff,d3
    asr.w #1,d3
    asr.b #1,d3
    or.l d5,d3
    move.l d3,(a1)+
    move.l d1,d4
    and.w #31,d4
    move.b (a0,d4.w),(a1)+
    swap d4
    and.w #31,d4
    move.b 32(a0,d4.w),(a1)+
    dbra d2,.loop
    move.w d6,d0
.empty:
    and.l #$ffff,d0
    movem.l (sp)+,d2-d6
    rts
.outside:
    moveq #0,d0
    rts
