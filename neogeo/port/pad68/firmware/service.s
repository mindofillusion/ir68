    even
gate35:
    clr.b $380001.l
    clr.w $100240.l
    move.b d0,$300001.l
    jsr PANEL_RUST.l
    tst.b $8f2.l
    bne.w .normal
    btst #0,$380000.l
    bne.w .done
    moveq #0,d6
.wait:
    stop #$2000
    addq.w #1,d6
    btst #0,$380000.l
    bne.s .released
    cmp.w #120,d6
    blo.s .wait
    move.w #2,$100240.l
    bra.s .setup
.released:
    cmp.w #60,d6
    blo.w .done
.normal:
    move.w #1,$100240.l
.setup:
    lea menu35.l,a0
    lea $107000.l,a1
    move.w #639,d0
.copy:
    move.l (a0)+,(a1)+
    dbra d0,.copy
    moveq #0,d6
.loop:
    move.b d0,$300001.l
    jsr PANEL_RUST.l
    tst.l d0
    bne.w .quit
    stop #$2000
    lea $3c0000.l,a2
    lea 2(a2),a1
    lea $107000.l,a0
    move.w d6,d0
    mulu.w #640,d0
    adda.l d0,a0
    move.w d6,d1
    lsl.w #3,d1
    add.w #$7000,d1
    move.w #32,4(a2)
    rept 8
    move.w d1,(a2)
    rept 40
    move.w (a0)+,(a1)
    endr
    addq.w #1,d1
    endr
    move.w #1,4(a2)
    addq.w #1,d6
    and.w #3,d6
    bra.w .loop
.quit:
    lea fixmap.l,a0
    moveq #0,d6
.restore:
    stop #$2000
    move.w #1,$3c0004
    lea $3c0002.l,a1
    move.w d6,d0
    mulu.w #320,d0
    add.w #$7000,d0
    move.w d0,$3c0000
    rept 320
    move.w (a0)+,(a1)
    endr
    addq.w #1,d6
    cmp.w #4,d6
    blo.w .restore
    clr.w $100240.l
.done:
    move.w #$2700,sr
    rts
menu35:
    incbin "menu35.bin"

