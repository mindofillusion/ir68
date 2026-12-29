    org 0
    movem.l d2-d7/a2-a6,-(sp)
    movea.l 48(sp),a0
    movea.l 52(sp),a1
    movea.l 56(sp),a2
    move.w 60(sp),d4
    movea.l 68(sp),a5
    move.w 62(sp),d5
    move.w d5,d6
    ori.w #$8000,d5
    lsl.w #6,d6
    movea.w 64(sp),a3
    movea.w 66(sp),a4
    moveq #63,d7
column:
    move.w (a0),d0
    moveq #0,d1
    move.b (a2,d0.w),d1
    bne.s visible
    clr.w (a1)+
    bra next
visible:
    move.w d5,$3c0000
    move.w d1,d2
    addi.w #$03ff,d2
    move.w d2,$3c0002
    lsl.w #6,d1
    andi.w #$3f80,d1
    ori.w #$c010,d1
    move.w d1,(a1)+
    move.w d6,$3c0000
    move.w 6(a0),d2
    move.w d2,d1
    lsr.w #1,d1
    andi.w #31,d1
    subq.w #1,d1
    andi.w #1,d2
    cmp.w a3,d0
    bhs.s normal
    moveq #1,d2
normal:
    cmpi.w #29,d1
    blo.s localbank
    ori.w #32,d2
    bra.s shaded
localbank:
    or.w d4,d2
shaded:
    cmp.w a4,d0
    bhs.s dark
    btst #0,5(a0)
    bne.s dark
    ori.w #$1000,d2
    bra.s palette
dark:
    ori.w #$3000,d2
palette:
    lsl.w #8,d1
    add.w d1,d2
    lsl.w #2,d1
    moveq #0,d0
    move.w 2(a0),d0
    lsl.w #4,d0
    or.w d1,d0
    add.w d0,d0
    movea.l a5,a6
    adda.l d0,a6
    rept 16
    move.w (a6)+,$3c0002
    move.w d2,$3c0002
    endr
next:
    addq.l #8,a0
    addq.w #1,d5
    addi.w #64,d6
    dbra d7,column
    movem.l (sp)+,d2-d7/a2-a6
    rts
