; Profil séquencé. Réserver les octets F80D à F811 en plus du profil historique.
clock_phase equ 0f80dh
once equ 0f80eh
delay_left equ 0f80fh
paused equ 0f811h
; À l'entrée de l'IRQ, la période suivante est déjà chargée par le YM.
schedule:
    ld a,(clock_phase)
    ld l,a
    ld h,0
    inc a
    cp 9
    jr c,keep_phase
    xor a
keep_phase:
    ld (clock_phase),a
    ld de,reloads
    add hl,de
    ld c,(hl)
    ld b,026h
    jp ym
cue:
    sub 23
    ld e,a
    ld hl,delay_a
    or a
    jr z,delay_set
    ld hl,delay_b
delay_set:
    ld c,(hl)
    inc hl
    ld b,(hl)
    ld (delay_left),bc
    ld a,1
    ld (once),a
    ld a,e
    jp choose
; La commande de pause conserve le pointeur et son compte à rebours.
check_pause:
    ld a,(playing)
    or a
    ret z
    ld (paused),a
    jp pause_track
check_resume:
    ld a,(paused)
    or a
    ret z
    xor a
    ld (paused),a
    jp resume_track
; Ne jamais acquitter un changement de slot depuis la ROM à remplacer.
park:
    xor a
    out (0),a
    ld a,1
    out (0ch),a
park_wait:
    jr park_wait
park_end:
; Même commande de tir et même enveloppe que le pilote audio68, sur SSG A.
; SSG C reste disponible pendant les neuf pas du tir.
fire_a:
    ld a,9
    ld (fxlen),a
    ld bc,000eeh
    call ym
    ld bc,00100h
    jp ym
noise:
    ld a,12
    ld (fxprio),a
    ld hl,hiss
    jp load_a
effect_env:
    ld a,(fxprio)
    or a
    jr z,check_fire
    dec a
    ld (fxprio),a
    jr nz,check_fire
    ld bc,00a00h
    call ym
    ld bc,00738h
    call ym
check_fire:
    ld a,(fxlen)
    or a
    ret z
    dec a
    ld (fxlen),a
    jr z,write_fire
    add a,5
write_fire:
    ld b,8
    ld c,a
    jp ym
