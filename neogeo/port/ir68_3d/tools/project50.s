; Perspective MC68000 en coordonnées centrées. Utilisable sans OS.
; D0.L=X, D1.L=Y (entre -7935 et 7935), D2.L=Z (64 à 16383).
; D0.W, D1.W en sortie. D2, CCR et les moitiés hautes sont volatils.
; Ajouter la table inverse de projection.rs juste après "inv".
; Ce chemin borné ne traite ni le plan proche ni les valeurs extrêmes.
    cmpi.w #1024,d2
    bhs.s medium
    add.w d2,d2
    move.w inv(pc,d2.w),d2
    muls.w d2,d0
    muls.w d2,d1
    add.l d0,d0
    swap d0
    add.l d1,d1
    swap d1
    rts
medium:
    lsr.w #2,d2
    cmpi.w #1024,d2
    bhs.s far
    add.w d2,d2
    move.w inv(pc,d2.w),d2
    muls.w d2,d0
    muls.w d2,d1
    swap d0
    asr.w #1,d0
    swap d1
    asr.w #1,d1
    rts
far:
    lsr.w #2,d2
    add.w d2,d2
    move.w inv(pc,d2.w),d2
    muls.w d2,d0
    muls.w d2,d1
    swap d0
    asr.w #3,d0
    swap d1
    asr.w #3,d1
    rts
inv:

