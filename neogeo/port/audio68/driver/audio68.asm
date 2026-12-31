; audio68, Z80 IM1. Le NMI place un seul message. Le timer B pilote le mixage.
; Les commandes du jeu sont acquittées après prise en charge.
org 0
    di
    jp init
    defs 038h-$,0
    jp audio_tick
    defs 066h-$,0
    push af
    in a,(0)
    cp 1
    jp z,slot
    cp 3
    jp z,reboot
    cp 2
    jr z,clear_latch
    ld (pending),a
clear_latch:
    xor a
    out (0),a
    pop af
    retn
pending equ 0f800h
playing equ 0f801h
songid equ 0f802h
position equ 0f803h
remain equ 0f804h
speed equ 0f805h
volume equ 0f806h
tracks equ 0f807h
fxlen equ 0f808h
fxprio equ 0f809h
ack equ 0f80ah
shadow equ 0f900h
; La bascule de slot doit quitter la ROM avant l'acquittement.
slot:
    di
    ld sp,0ffffh
    call mute_all
    ld hl,0fe18h
    ld (0fff0h),hl
    ld hl,0fff0h
    push hl
    ld a,1
    out (0ch),a
    retn
reboot:
    di
    ld sp,0ffffh
    ld hl,init
    push hl
    retn
init:
    di
    ld sp,0ffffh
    im 1
    xor a
    out (0),a
    out (0ch),a
    ld hl,pending
    ld (hl),a
    ld de,pending+1
    ld bc,31
    ldir
    ld a,8
    ld (speed),a
    ld a,11
    ld (volume),a
    ld a,15
    ld (tracks),a
    ld hl,shadow
    ld (hl),0ffh
    ld de,shadow+1
    ld bc,19
    ldir
    call mute_all
    ld hl,settings
    call load_a
    ld hl,drum
    call load_b
    ld bc,026c6h
    call ym
    ld bc,0276ah
    call ym
    xor a
    out (8),a
    ei
idle:
    halt
    jr idle
; B = registre, C = valeur. Ne pas écraser BC, DE ou HL.
ym:
    in a,(4)
    rlca
    jr c,ym
    ld a,b
    out (4),a
    nop
    nop
    nop
    nop
    nop
    nop
    ld a,c
    out (5),a
    ret
ymb:
    in a,(4)
    rlca
    jr c,ymb
    ld a,b
    out (6),a
    nop
    nop
    nop
    nop
    nop
    nop
    ld a,c
    out (7),a
    ret
load_a:
    ld a,(hl)
    cp 0ffh
    ret z
    ld b,a
    inc hl
    ld c,(hl)
    inc hl
    call ym
    jr load_a
load_b:
    ld a,(hl)
    cp 0ffh
    ret z
    ld b,a
    inc hl
    ld c,(hl)
    inc hl
    call ymb
    jr load_b
mute_all:
    ld bc,02730h
    call ym
    call mute_fx
mute_song:
    ld bc,0800h
    call cached
    ld bc,0900h
    call cached
    ld bc,02801h
    call key_fm
    call release_ext
    ld bc,00bfh
    jp ymb
mute_fx:
    xor a
    ld (fxlen),a
    ld (fxprio),a
    ld bc,0a00h
    call ym
    ld bc,0738h
    call ym
    ld bc,01001h
    jp ym
audio_tick:
    push af
    push bc
    push de
    push hl
    ld bc,0276ah
    call ym
    ld a,(pending)
    or a
    jr z,no_msg
    ld (ack),a
    xor a
    ld (pending),a
    ld a,(ack)
    and 07fh
    call apply
    ld a,(ack)
    out (0ch),a
no_msg:
    call effect_env
    call seq
    pop hl
    pop de
    pop bc
    pop af
    ei
    reti
apply:
    IF DEFINED INTERACTIVE
    cp 64
    jp z,disarm_event
    cp 25
    jr c,standard_cmd
    cp 32
    jp c,arm_music
standard_cmd:
    ENDIF
    cp 16
    ret c
    cp 18
    jr c,start_track
    cp 18
    jr z,pause_track
    cp 19
    IF DEFINED INTERACTIVE
    jp z,unpause_music
    ELSE
    jr z,resume_track
    ENDIF
    cp 20
    jr z,stop_track
    cp 21
    jp z,mute_fx
    cp 22
    jp z,noise
    cp 32
    ret c
    cp 35
    jp c,effect
    jp z,repeat_b
    cp 48
    jp c,rate_b
    cp 64
    jr c,level
    cp 66
    ret c
    cp 80
    jr c,tempo
    cp 96
    jr c,mask_set
    and 31
    jr select_song
mask_set:
    and 15
    ld (tracks),a
    jp mute_song
level:
    and 15
    ld (volume),a
    ret
tempo:
    and 15
    ld (speed),a
    ret
start_track:
    and 1
select_song:
    cp (music_end-music)/256
    ret nc
    IF DEFINED INTERACTIVE
    push af
    call reset_music
    pop af
    ENDIF
    ld (songid),a
    xor a
    ld (position),a
    call mute_song
resume_track:
    xor a
    ld (remain),a
    inc a
    ld (playing),a
    ret
stop_track:
    IF DEFINED INTERACTIVE
    call reset_music
    ENDIF
    xor a
    ld (position),a
    IF DEFINED INTERACTIVE
    ld (playing),a
    jp mute_song
    ENDIF
pause_track:
    IF DEFINED INTERACTIVE
    ld a,(playing)
    or a
    ret z
    ld (music_paused),a
    ENDIF
    xor a
    ld (playing),a
    jp mute_song
effect:
    cp 34
    jr z,burst
    ld e,a
    ld a,(fxprio)
    cp e
    ret nc
    ld a,e
    ld (fxprio),a
    ld a,9
    ld (fxlen),a
    ld bc,0049fh
    bit 0,e
    jr z,fxpitch
    ld c,238
fxpitch:
    call ym
    ld bc,00500h
    jp ym
burst:
    ld bc,01001h
    call ym
    ld bc,01080h
    jp ym
repeat_b:
    ld bc,01001h
    call ym
    ld bc,01090h
    jp ym
rate_b:
    sub 36
    add a,a
    ld l,a
    ld h,0
    ld de,rates
    add hl,de
    ld b,25
    ld c,(hl)
    call ym
    inc hl
    inc b
    ld c,(hl)
    jp ym
noise:
    ld a,(fxprio)
    or a
    ret nz
    ld a,36
    ld (fxprio),a
    ld a,12
    ld (fxlen),a
    ld hl,hiss
    jp load_a
effect_env:
    ld a,(fxlen)
    or a
    ret z
    dec a
    ld (fxlen),a
    jr nz,env_step
    ld (fxprio),a
    ld bc,0738h
    call ym
    xor a
    jr env_write
env_step:
    ld a,(fxprio)
    cp 36
    ret z
    ld a,(fxlen)
    add a,5
env_write:
    ld b,10
    ld c,a
    jp ym
seq:
    ld a,(playing)
    or a
    ret z
    ld a,(remain)
    or a
    jr z,next_step
    dec a
    ld (remain),a
    ret
next_step:
    IF DEFINED INTERACTIVE
    call dispatch_music
    ld a,(playing)
    or a
    ret z
    ENDIF
    ld a,(position)
    ld l,a
    add a,8
    ld (position),a
    ld a,(songid)
    add a,high music
    ld h,a
    call layers
    ld a,(tracks)
    ld d,a
    ld b,0
    ld e,8
    call tone
    ld b,2
    ld e,9
    call tone
    IF DEFINED INTERACTIVE
    ld a,(ties)
    bit 2,a
    jr z,normal_fm
    srl d
    jr no_fm
normal_fm:
    ENDIF
    ld bc,02801h
    call key_fm
    srl d
    jr nc,no_fm
    ld e,(hl)
    inc hl
    ld c,(hl)
    inc hl
    ld a,c
    or e
    jr z,beat
    ld b,0a5h
    call ym
    ld b,0a1h
    ld c,e
    call ym
    ld bc,028f1h
    call key_fm
    jr beat
no_fm:
    inc hl
    inc hl
beat:
    ld a,(position)
    or a
    jr nz,percussion
    inc hl
    ld a,(hl)
    ld (songid),a
    dec hl
percussion:
    bit 0,d
    ret z
    ld a,(hl)
    and 03fh
    ret z
    ld b,0
    ld c,a
    jp ymb
tone:
    srl d
    jr nc,silent
    IF DEFINED INTERACTIVE
    ld a,(ties)
    bit 0,e
    jr z,lead_tie
    rrca
lead_tie:
    bit 0,a
    jr z,new_tone
    inc hl
    inc hl
    ret
new_tone:
    ENDIF
    ld a,(hl)
    inc hl
    or (hl)
    dec hl
    jr z,silent
    ld c,(hl)
    inc hl
    call cached
    inc b
    ld c,(hl)
    inc hl
    call cached
    ld a,(volume)
    ld b,e
    ld c,a
    jp cached
silent:
    inc hl
    inc hl
    ld b,e
    ld c,0
    jp cached
; Ombre uniquement pour les registres de période et volume SSG A/B.
; Ne pas filtrer les impulsions FM, déclenchements ou réarmements.
cached:
    IF NOT DEFINED NOCACHE
    push hl
    ld h,high shadow
    ld l,b
    ld a,(hl)
    cp c
    ld (hl),c
    pop hl
    ret z
    ENDIF
    jp ym
; Une attaque est toujours émise. Supprimer uniquement les coupures déjà faites.
key_fm:
    IF NOT DEFINED NOCACHE
    push hl
    ld h,high shadow
    ld a,c
    and 7
    add a,10
    ld l,a
    ld a,c
    and 0f0h
    jr nz,attack
    ld a,(hl)
    cp c
    ld (hl),c
    pop hl
    ret z
    jp ym
attack:
    ld (hl),c
    pop hl
    ENDIF
    jp ym
; Même décalage sur trois pages. Le Z80 ne multiplie pas et ne divise pas.
release_ext:
    ld bc,02802h
    call key_fm
    ld bc,02805h
    call key_fm
    ld bc,02806h
    jp key_fm
layers:
    push hl
    ld a,h
    add a,040h
    ld h,a
    ld a,l
    add a,5
    ld l,a
    ld a,(speed)
    add a,(hl)
    jp m,min_len
    cp 2
    jr nc,clamp_len
min_len:
    ld a,2
clamp_len:
    cp 16
    jr c,set_len
    ld a,15
set_len:
    dec a
    ld (remain),a
    ld a,(tracks)
    bit 2,a
    jp z,layer_end
    IF DEFINED INTERACTIVE
    ld a,(ties)
    bit 2,a
    jp nz,layer_end
    ENDIF
    call release_ext
    inc l
    ld a,(hl)
    and 7
    ld c,a
    ld a,(shadow+18)
    cp c
    jr z,shape
    ld a,c
    ld (shadow+18),a
    or 0c0h
    ld c,a
    ld b,0b5h
    call ym
shape:
    inc l
    ld a,(hl)
    and 15
    ld c,a
    ld a,(shadow+19)
    cp c
    jr z,keys
    ld a,c
    ld (shadow+19),a
    ld b,09dh
    call ym
keys:
    dec l
    dec l
    dec l
    ld a,(hl)
    and 0f0h
    jr z,sides
    push hl
    or 2
    ld d,a
    ld a,l
    and 0f8h
    ld l,a
    ld a,h
    sub 020h
    ld h,a
    ld b,0adh
    call op_note
    ld b,0aeh
    call op_note
    ld b,0ach
    call op_note
    ld b,0a6h
    call op_note
    ld b,028h
    ld c,d
    call key_fm
    pop hl
sides:
    ld a,l
    and 0f8h
    ld l,a
    ld d,0f5h
    ld b,0a5h
    call side_note
    ld d,0f6h
    ld b,0a6h
    call side_note
layer_end:
    pop hl
    ret
op_note:
    ld e,(hl)
    inc hl
    ld c,(hl)
    inc hl
    ld a,c
    or e
    ret z
    call ym
    res 2,b
    ld c,e
    jp ym
side_note:
    ld e,(hl)
    inc hl
    ld c,(hl)
    inc hl
    ld a,c
    or e
    ret z
    call ymb
    res 2,b
    ld c,e
    call ymb
    ld b,028h
    ld c,d
    jp key_fm
; Bruit C et enveloppe matérielle à descente unique.
hiss:
    db 6,5,7,28,11,220,12,8,13,0,10,16,255
rates:
    incbin "rates.bin"
; FM 1, vibrato et enveloppe optionnels. FM 2 en mode étendu.
settings:
    db 7,038h,022h,00ch,091h,0,095h,0,099h,0,09dh,0
    db 031h,1,035h,2,039h,3,03dh,1
    db 041h,26,045h,36,049h,42,04dh,32
    db 051h,31,055h,31,059h,31,05dh,31
    db 061h,14,065h,16,069h,18,06dh,12
    db 071h,8,075h,8,079h,9,07dh,8
    db 081h,04bh,085h,05bh,089h,06bh,08dh,04bh
    db 0b1h,007h,0b5h,0c0h
    db 50,1, 54,1, 58,1, 62,1
    db 66,34, 70,34, 74,34, 78,34
    db 82,31, 86,31, 90,31, 94,31
    db 98,9, 102,9, 106,9, 110,9
    db 114,7, 118,7, 122,7, 126,7
    db 130,79, 134,79, 138,79, 142,79
    db 146,0, 150,0, 154,0, 158,0
    db 178,7,182,192
    incbin "burst.bin"
drum:
    db 49,1, 53,1, 57,1, 61,1
    db 65,40, 69,40, 73,40, 77,40
    db 81,31, 85,31, 89,31, 93,31
    db 97,9, 101,9, 105,9, 109,9
    db 113,7, 117,7, 121,7, 125,7
    db 129,79, 133,79, 137,79, 141,79
    db 145,0, 149,0, 153,0, 157,0
    db 177,7,181,128
    db 50,1, 54,1, 58,1, 62,1
    db 66,45, 70,45, 74,45, 78,45
    db 82,31, 86,31, 90,31, 94,31
    db 98,9, 102,9, 106,9, 110,9
    db 114,7, 118,7, 122,7, 126,7
    db 130,79, 134,79, 138,79, 142,79
    db 146,0, 150,0, 154,0, 158,0
    db 178,7,182,64
    incbin "drums.bin"
    defs 0800h-$,0
music:
    incbin "music.bin"

music_end:
    defs 02800h-$,0
    incbin "layers.bin"
