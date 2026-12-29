    even
; Projeter les 128 étoiles avec deux vitesses de profondeur.
; X et Y sont déjà multipliés par la focale dans le fichier d'entrée.
tunnel47:
    cmpi.w #2,$102060.l
    bne.s .end
    lea streak_table.l,a0
    lea $109200.l,a1
    move.w $102072.l,d6
    lsr.w #7,d6
    bsr.s .band
    lsr.w #1,d6
    addi.w #45,d6
.band:
    moveq #63,d7
.star:
    movem.w (a0)+,d0-d2
    sub.w d6,d2
    and.w #127,d2
    addi.w #17,d2
    divs.w d2,d0
    divs.w d2,d1
    addi.w #152,d0
    lsl.w #7,d0
    move.w d0,256(a1)
    addi.w #100,d1
    neg.w d1
    lsl.w #7,d1
    addq.w #1,d1
    move.w d1,(a1)+
    dbra d7,.star
.end:
    rts
