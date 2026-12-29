; Transformation d'une paire type 1 à exposant nul. Bloc en ligne 68000.
; D1,D2,D3 = x,y,z signés décalés de huit bits. Matrice Q15 à -36(A6).
; Sortie de six longs en 20(A0) et 52(A0). Modifie D0,D4,D5,CCR.
; Le décalage initial de 16 est réalisé par SWAP. Arrondir X avant
; la soustraction du double pour conserver l'arithmétique du modèle.
    move.w -24(a6),d4
    muls.w d3,d4
    move.w -30(a6),d5
    muls.w d2,d5
    add.l d5,d4
    move.w -36(a6),d0
    muls.w d1,d0
    add.l d0,d4
    swap d4
    asr.w #7,d4
    ext.l d4
    move.l d4,20(a0)
    swap d0
    asr.w #7,d0
    add.w d0,d0
    sub.w d0,d4
    ext.l d4
    move.l d4,52(a0)
    move.w -22(a6),d4
    muls.w d3,d4
    move.w -28(a6),d5
    muls.w d2,d5
    add.l d5,d4
    move.w -34(a6),d0
    muls.w d1,d0
    add.l d0,d4
    swap d4
    asr.w #7,d4
    ext.l d4
    move.l d4,24(a0)
    swap d0
    asr.w #7,d0
    add.w d0,d0
    sub.w d0,d4
    ext.l d4
    move.l d4,56(a0)
    move.w -20(a6),d4
    muls.w d3,d4
    move.w -26(a6),d5
    muls.w d2,d5
    add.l d5,d4
    move.w -32(a6),d0
    muls.w d1,d0
    add.l d0,d4
    swap d4
    asr.w #7,d4
    ext.l d4
    move.l d4,28(a0)
    swap d0
    asr.w #7,d0
    add.w d0,d0
    sub.w d0,d4
    ext.l d4
    move.l d4,60(a0)

