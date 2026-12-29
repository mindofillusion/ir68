    even
grid47:
    incbin "grid47.bin"
; Entrée 0x109000 : biome + 1, X, Z, altitude, roulis.
; Trois lignes de fuite placées à 256, 128 et 64 unités.
ridge47:
    lea $109000.l,a6
    move.w (a6),d0
    beq.w .done
    subq.w #1,d0
    mulu.w #16384,d0
    lea grid47.l,a0
    adda.l d0,a0
    lea $109020.l,a1
    lea $1090a0.l,a2
    moveq #4,d6
    moveq #0,d7
.layer:
    move.w 4(a6),d0
    lsr.w #3,d0
    move.w d6,d1
    lsl.w #3,d1
    add.w d1,d0
    andi.w #127,d0
    lsl.w #7,d0
    movea.l a0,a3
    adda.w d0,a3
    move.w 2(a6),d1
    lsr.w #3,d1
    move.w d6,d2
    mulu.w #10,d2
    sub.w d2,d1
    move.w 8(a6),d4
    muls.w #-10,d4
    moveq #20,d5
.sample:
    andi.w #127,d1
    moveq #0,d2
    move.b (a3,d1.w),d2
    add.w d6,d1
    move.w 6(a6),d0
    sub.w d2,d0
    cmp.w #4,d6
    bne.s .near
    asr.w #1,d0
    bra.s .level
.near:
    cmp.w #1,d6
    bne.s .level
    add.w d0,d0
.level:
    move.w d4,d2
    asr.w #4,d2
    add.w d2,d0
    add.w 8(a6),d4
    addi.w #67,d0
    cmpi.w #48,d0
    bge.s .sky
    moveq #48,d0
.sky:
    cmpi.w #198,d0
    ble.s .ground
    move.w #198,d0
.ground:
    cmpi.w #20,d5
    beq.s .initial
    sub.w d3,d0
    cmpi.w #15,d0
    ble.s .min
    moveq #15,d0
.min:
    cmpi.w #-15,d0
    bge.s .draw
    moveq #-15,d0
.draw:
    move.w d3,d2
    add.w d0,d3
    tst.w d0
    bpl.s .left
    move.w d3,d2
.left:
    neg.w d2
    lsl.w #7,d2
    cmpi.w #124,d7
    beq.s .foreground
    ori.w #8,d2
    bra.s .encoded
.foreground:
    ori.w #10,d2
.encoded:
    move.w d2,(a2)+
    add.w d0,d0
    add.w d7,d0
    addi.w #ROCK47+30,d0
    move.w d0,(a1)+
    bra.s .next
.initial:
    move.w d0,d3
.next:
    dbra d5,.sample
    addi.w #62,d7
    lsr.w #1,d6
    cmpi.w #1,d6
    bge.w .layer
.done:
    rts
; Les rangs 2 à 9 sont installés avec la carte initiale.
terrain47:
    lea $3c0000.l,a2
    lea 2(a2),a1
    move.w $109000.l,d0
    beq.w .off
    move.w $102068.l,d1
    cmp.w $10206a.l,d1
    bne.w .done
    move.w $10900c.l,d1
    beq.s .installed
    subq.w #1,d1
    move.w d1,$10900c.l
    mulu.w #1280,d1
    lea cartes+19586.l,a0
    add.w d1,d1
    adda.w d1,a0
    lsr.w #1,d1
    addi.w #9794,d1
    moveq #19,d0
.refill:
    move.w d1,(a2)
    rept 18
    move.w (a0)+,(a1)
    endr
    lea 92(a0),a0
    addi.w #64,d1
    dbra d0,.refill
    rts
.installed:
    cmp.w $10900a.l,d0
    beq.w .draw
    move.w d0,$10900a.l
    subq.w #1,d0
    lsl.w #5,d0
    lea mount47.l,a0
    adda.w d0,a0
    lea $400420.l,a3
    rept 16
    move.w (a0)+,(a3)+
    endr
    move.w #64,4(a2)
    move.w #9793,(a2)
    move.w #$2100,d0
    rept 60
    move.w d0,(a1)
    endr
    move.w #1,4(a2)
    move.w #$8499,(a2)
    rept 3
    moveq #0,d0
    rept 20
    move.w d0,(a1)
    addi.w #2048,d0
    endr
    endr
.draw:
    move.w #64,4(a2)
    lea $109020.l,a0
    move.w #9792,(a2)
    rept 60
    move.w (a0)+,(a1)
    endr
    lea $109020.l,a0
    move.w #9794,(a2)
    rept 60
    move.w (a0)+,d0
    addq.w #1,d0
    move.w d0,(a1)
    endr
    move.w #1,4(a2)
    move.w #$8299,(a2)
    lea $1090a0.l,a0
    rept 60
    move.w (a0)+,(a1)
    endr
    rts
.off:
    tst.w $10900a.l
    beq.w .done
    clr.w $10900a.l
    move.w #64,4(a2)
    move.w #9792,(a2)
    lea cartes+19584.l,a0
    rept 60
    move.w (a0),(a1)
    lea 128(a0),a0
    endr
    move.w #9793,(a2)
    move.w #$f00,d0
    rept 60
    move.w d0,(a1)
    endr
    move.w #1,4(a2)
    move.w #$8299,(a2)
    moveq #0,d0
    rept 60
    move.w d0,(a1)
    endr
.done:
    rts
