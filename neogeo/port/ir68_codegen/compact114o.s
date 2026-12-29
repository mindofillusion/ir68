; Encres 0..14 dans des mots sans indicateur. 21 lignes de tuiles.
; Les quatre lignes du bas sont réservées et effacées dans ce profil.
encode111:
    lea $100000.l,a0
    lea $102000.l,a1
    lea solidcolors(pc),a3
    moveq #39,d6
column:
    movea.l a0,a2
@ROWS@
    clr.l (a1)+
    clr.l (a1)+
    addq.l #4,a0
    dbra d6,column
    rts
solidcolors:
    dc.w $0000,$1111,$2222,$3333,$4444,$5555,$6666,$7777
    dc.w $8888,$9999,$aaaa,$bbbb,$cccc,$dddd,$eeee,$ffff
mixed:
    move.w d0,d1
    swap d0
    move.w 160(a2),d2
    move.w 162(a2),d3
    move.w d0,d4
    lsl.w #4,d4
    or.w d1,d4
    lsl.w #4,d4
    or.w d2,d4
    lsl.w #4,d4
    or.w d3,d4
@FILTER@
plain:
    move.w d4,d0
    rts
