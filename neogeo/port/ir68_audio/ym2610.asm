; audio68, Z80 IM1. Le NMI place un seul message. Le timer B pilote le mixage.
; Le NMI libère le registre de commande après lecture. Une file pleine
; rejette le nouvel effet. Les deux indices utilisent le même masque.
; FA00..FA1F, 32 cases dont une réservée pour distinguer plein et vide.
fx_mask equ 31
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
    cp 32
    jr nc,fx
    ld (pending),a
    jr clear_latch
fx:
    push hl
    push bc
    ld b,a
    ld a,(0f814h)
    ld l,a
    ld h,0fah
    inc a
    and fx_mask
    ld c,a
    ld a,(0f815h)
    cp c
    jr z,full
    ld (hl),b
    ld a,c
    ld (0f814h),a
full:
    pop bc
    pop hl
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
    ld a,2
    in a,(0bh)
    ld bc,0738h
    call ym
    ld bc,013fh
    call ymb
    ; 8 MHz / (144 * 16 * 29), environ 119,73 interruptions/s.
    ld bc,026e3h
    call ym
    ; Mode spécial CH3 actif, deux paires FM indépendantes.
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
; Commandes musicales 16..30, commandes d'échantillons 32..60
; Une file de 31 effets utiles sépare les NMI du timer B.
mute_all:
    ld bc,02730h
    call ym
mute_voices:
    ld bc,00bfh
    call ymb
cut_song:
    ld bc,01001h
    call ym
    ld bc,02801h
    call ym
    ld c,2
    call ym
    ld c,5
    call ym
    ld c,6
    call ym
    ld bc,0497fh
    call cut_pair
    ld b,04ah
    call cut_pair
    ld b,04dh
    call cut_pair
    ld b,04eh
    call cut_pair
    jr cut_ssg
cut_pair:
    call ym
    jp ymb
cut_ssg:
    ld bc,0800h
    call ym
    ld bc,0900h
    call ym
    ld bc,0a00h
    jp ym
audio_tick:
    push af
    push bc
    push de
    push hl
    ; Mode spécial CH3 actif, deux paires FM indépendantes.
    ld bc,0276ah
    call ym
    ld a,(pending)
    or a
    jr z,events
    ld b,a
    xor a
    ld (pending),a
    ld a,b
    cp 15
    jr nz,select_track
    ld hl,0
    ld (0f812h),hl
    ld a,(0f814h)
    ld (0f815h),a
    call mute_voices
    jp done
select_track:
    sub 16
    cp 15
    jr nc,events
    ld c,a
    add a,a
    add a,c
    ld l,a
    ld h,7
    call cut_song
    ld e,(hl)
    inc hl
    ld d,(hl)
    inc hl
    ld a,(hl)
    ld (0f818h),a
    in a,(0bh)
    ld (0f810h),de
    ld (0f812h),de
    ld a,1
    ld (remain),a
events:
    ld a,(0f814h)
    ld b,a
    ld a,(0f815h)
    cp b
    jr z,music
    ld l,a
    ld h,0fah
    inc a
    and fx_mask
    ld (0f815h),a
    ld a,(hl)
    sub 32
    cp 29
    call c,sample
    jr events
music:
    ld hl,(0f812h)
    ld a,h
    or l
    jr z,done
    ld a,(remain)
    dec a
    ld (remain),a
    jr nz,done
parse:
    ld a,(hl)
    inc hl
    or a
    jr z,repeat_song
    bit 7,a
    jr nz,delay
    cp 64
    jr z,switch_bank
    jr nc,second
    ld d,a
first_port:
    ld b,(hl)
    inc hl
    ld c,(hl)
    inc hl
    call ym
    dec d
    jr nz,first_port
    jr parse
second:
    and 63
    ld d,a
second_port:
    ld b,(hl)
    inc hl
    ld c,(hl)
    inc hl
    call ymb
    dec d
    jr nz,second_port
    jr parse
switch_bank:
    ld a,(hl)
    in a,(0bh)
    ld hl,08000h
    jr parse
repeat_song:
    call cut_song
    ld a,(0f818h)
    in a,(0bh)
    ld hl,(0f810h)
    ld a,1
delay:
    and 127
    ld (remain),a
    ld (0f812h),hl
done:
    pop hl
    pop de
    pop bc
    pop af
    ei
    reti
; Deux voix réservées aux effets prioritaires et quatre aux autres effets.
sample:
    ld d,a
    add a,a
    add a,a
    add a,40h
    ld l,a
    ld h,7
    ld a,d
    cp 16
    jr z,priority
    sub 4
    cp 3
    jr nc,ambient
priority:
    ld a,(0f817h)
    xor 1
    ld (0f817h),a
    add a,4
    ld e,a
    jr voice
ambient:
    ld a,(0f816h)
    ld e,a
    inc a
    cp 4
    jr c,noclear
    xor a
noclear:
    ld (0f816h),a
voice:
    ld b,e
    inc b
    ld a,1
    jr shift
rotate:
    rlca
shift:
    djnz rotate
    ld d,a
    or 80h
    ld b,0
    ld c,a
    call ymb
    ld a,e
    add a,8
    ld b,a
    ld c,0ddh
    call ymb
setting:
    ld a,b
    add a,8
    ld b,a
    ld c,(hl)
    inc hl
    call ymb
    ld a,b
    cp 028h
    jr c,setting
    ld b,0
    ld c,d
    jp ymb
