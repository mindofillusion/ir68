; A0 = &mut Vibrato (repr C), D2.w = période, A2 = miroir de la période.
; D0 et les indicateurs sont modifiés. Le pas est nul ou compris entre 1 et 4.
ir68_vibrato:
    move.w 10(a0),d0
    beq.s .done
    tst.w 8(a0)
    bne.s .delay
    tst.w (a0)
    bne.s .wait
    move.w 2(a0),(a0)
    cmpi.w #3,d0
    bhs.s .up
    sub.w 6(a0),d2
.next:
    addq.w #1,d0
    move.w d0,10(a0)
    move.w d2,(a2)
.done:
    rts
.delay:
    subq.w #1,8(a0)
    rts
.wait:
    subq.w #1,(a0)
    rts
.up:
    add.w 4(a0),d2
    andi.w #3,d0
    bra.s .next
