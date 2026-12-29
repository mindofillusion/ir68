; Extension d'audio68. Quatre pistes indépendantes ADPCM-A synchronisées par le timer B.
pointer equ 0f80bh
seq:
    ld a,(playing)
    or a
    ret z
    ld a,(remain)
    or a
    jr z,next_event
    dec a
    ld (remain),a
    ret nz
next_event:
    ld hl,(pointer)
    ld a,(hl)
    cp 255
    jr nz,valid
    ld hl,events
    ld a,(songid)
    or a
    jr z,restart33
    ld hl,danube
restart33:
    ld a,(hl)
valid:
    ld (remain),a
    inc hl
    ld a,(hl)
    inc hl
    ld e,a
    and 3
    ld d,a
    push hl
    ld hl,masks
    ld c,a
    ld b,0
    add hl,bc
    ld a,(hl)
    pop hl
    ld c,a
    or 080h
    push bc
    ld c,a
    call ymb
    pop bc
    bit 7,e
    jr z,play_voice
    inc hl
    inc hl
    inc hl
    inc hl
    jr finish_event
play_voice:
    push bc
    ld a,d
    add a,16
    ld b,a
    rept 4
    ld c,(hl)
    inc hl
    call ymb
    ld a,b
    add a,8
    ld b,a
    endm
    pop bc
    call ymb
finish_event:
    ld (pointer),hl
    ld a,(remain)
    or a
    jp z,next_event
    ret
masks:
    db 1,2,4,8
    defs 0800h-$,0
events:
    incbin "notes.bin"


danube:
    incbin "danube.bin"
