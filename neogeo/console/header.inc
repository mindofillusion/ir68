    org 0
    dc.l $10f300,$c00402
    rept 22
    dc.l $c00408
    endr
    dc.l $c00432,vblank,irq2,irq3
    rept 36
    dc.l $c00408
    endr
    dc.b 'NEO-GEO',0
    dc.w $0729
    dc.l $100000,$100100
    dc.w 2
    dc.b 2,0
    dc.l softdip,softdip,softdip
    jmp program_entry.l
    jmp player_start.l
    jmp sys_return.l
    jmp simple_return.l
    dcb.b $182-*,0
    dc.l recognition
recognition:
    dc.w $7600,$4a6d,$0a14,$6600,$003c,$206d,$0a04,$3e2d,$0a08,$13c0,$0030,$0001
    dc.w $3210,$0c01,$00ff,$671a,$3028,$0002,$b02d,$0ace,$6610,$3028,$0004,$b02d
    dc.w $0acf,$6606,$b22d,$0ad0,$6708,$5088,$51cf,$ffd4,$3607,$4e75,$206d,$0a04
    dc.w $3e2d,$0a08,$3210,$e049,$0c01,$00ff,$671a,$3010,$b02d,$0ace,$6612,$3028
    dc.w $0002,$e048,$b02d,$0acf,$6606,$b22d,$0ad0,$6708,$5888,$51cf,$ffd8,$3607,$4e75
