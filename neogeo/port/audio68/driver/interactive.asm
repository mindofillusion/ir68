; Point d'entrée Pasmo. Copier ce fichier avec audio68.asm et les banques.
INTERACTIVE equ 1
    include "audio68.asm"
    defs 06800h-$,0
marker_index:
    incbin "markers.bin"
    IF $ > 07c00h
    .ERROR Invalid marker table
    ENDIF

; Extension optionnelle du pilote à pages. Pas de balayage des commandes
; ni de calcul de tempo côté 68000. F812..F818 sont initialisés par init.
music_state equ 0f812h
music_event equ 0f813h
in_sequence equ 0f814h
saved_page equ 0f815h
; F816 contient le pas sauvegardé (mot contigu à saved_page).
saved_mask equ 0f817h
music_paused equ 0f818h
bridge_active equ 0f819h
bridge_end equ 0f81ah
bridge_dest equ 0f81ch
ties equ 0f81eh
cycle_pos equ 0f820h
rule_base equ marker_index+0400h

; 25..28 = états 0..3, 29..31 = événements 1..3. Garder directement
; le décalage dans la ligne de règles. L'état initial zéro utilise +4.
arm_music:
    sub 24
    add a,a
    add a,a
    cp 20
    jr nc,arm_event
    ld (music_state),a
    ret
disarm_event:
    xor a
arm_event:
    ld (music_event),a
    ret

unpause_music:
    ld a,(music_paused)
    or a
    ret z
    ld (playing),a
    xor a
    ld (music_paused),a
    ret

reset_music:
    ld a,(in_sequence)
    or a
    jr z,clear_music
    ld a,(saved_mask)
    ld (tracks),a
clear_music:
    ld a,4
    ld (music_state),a
    xor a
    ld (music_event),a
    ld (in_sequence),a
    ld (bridge_active),a
    ld (music_paused),a
    ld hl,cycle_pos
    ld (hl),a
    ld de,cycle_pos+1
    ld bc,7
    ldir
    ret

; Entrée juste avant les attaques. Chaque repère s'applique à la place du
; pas courant. La première note de destination est jouée sans autre saut.
dispatch_music:
    xor a
    ld (ties),a
    ld a,(bridge_active)
    or a
    jp nz,bridge_step
    call find_marker
    ret z
    ld a,(in_sequence)
    or a
    jr nz,sequence_marker
    ld a,(music_event)
    or a
    jr z,state_marker
    call find_rule
    jr z,state_marker
    xor a
    ld (music_event),a
    jr execute_rule
state_marker:
    ld a,(music_state)
    call find_rule
    jr nz,execute_rule
    ex de,hl
    jr execute_rule

; Seul Return interrompt un insert. Restaurer la position et réévaluer
; l'état du jeu, même s'il a changé pendant la séquence. Un autre événement
; attendra le prochain repère, sans récursion à cet endroit.
sequence_marker:
    ld a,(de)
    cp 4
    ret nz
    xor a
    ld (in_sequence),a
    ld hl,(saved_page)
    ld (songid),hl
    ld a,(saved_mask)
    call change_mask
    call find_marker
    ret z
    jr state_marker

; DE = ligne des huit règles. Z si le pas ne porte pas de repère.
find_marker:
    ld a,(songid)
    ld h,a
    ld a,(position)
    ld l,a
    srl h
    rr l
    srl h
    rr l
    srl h
    rr l
    ld de,marker_index
    add hl,de
    ld a,(hl)
    or a
    ret z
row_address:
    ld l,a
    ld h,0
    add hl,hl
    add hl,hl
    add hl,hl
    add hl,hl
    add hl,hl
    ld de,rule_base
    add hl,de
    ex de,hl
    or a
    ret
find_rule:
    ld h,0
    ld l,a
    add hl,de
    ld a,(hl)
    or a
    ret

execute_rule:
    ld a,(hl)
    or a
    ret z
    cp 8
    jp z,legato_exit
    cp 7
    jp z,start_bridge
    cp 6
    jp z,cycle_exit
    cp 4
    ret z
    jp nc,stop_track
    cp 1
    jr z,mask_only
    cp 3
    jr nz,set_target
    ld a,1
    ld (in_sequence),a
    ld de,(songid)
    ld (saved_page),de
    ld a,(tracks)
    ld (saved_mask),a
set_target:
    inc hl
    ld a,(hl)
    ld (songid),a
    inc hl
    ld a,(hl)
    ld (position),a
    jr read_mask
mask_only:
    inc hl
    inc hl
read_mask:
    inc hl
    ld a,(hl)
    cp 255
    ret z
; Les SSG et la première voix FM sont actualisés dans le pas lui-même.
; Relâcher seulement les voix qui resteraient actives après le changement.
change_mask:
    ld b,a
    ld a,(tracks)
    ld c,a
    ld a,b
    ld (tracks),a
    cpl
    and c
    bit 2,a
    jr z,check_drums
    push af
    call release_ext
    pop af
check_drums:
    bit 3,a
    ret z
    ld bc,00bfh
    jp ymb
; Un accès direct par liste, sans division. Le même curseur peut être
; partagé par des sorties différentes. Le borner avant chaque accès.
cycle_exit:
    inc hl
    ld a,(hl)
    add a,low cycle_pos
    ld c,a
    ld b,high cycle_pos
    inc hl
    ld a,(hl)
    call row_address
    ex de,hl
    ld a,(bc)
    cp (hl)
    jr c,cycle_index
    xor a
cycle_index:
    ld e,a
    inc a
    ld (bc),a
    ld d,0
    inc hl
    add hl,de
    add hl,de
    ld a,(hl)
    ld (songid),a
    inc hl
    ld a,(hl)
    ld (position),a
    ret

; Un pont ne traite aucun autre repère. Le Z80 conserve les demandes du
; jeu et compare la position exacte avant de jouer la première note cible.
start_bridge:
    inc hl
    ld a,(hl)
    call row_address
    ex de,hl
    ld de,songid
    ldi
    ldi
    ld de,bridge_end
    ld bc,4
    ldir
    ld a,1
    ld (bridge_active),a
    ret
bridge_step:
    ld hl,(songid)
    ld de,(bridge_end)
    or a
    sbc hl,de
    ret nz
    xor a
    ld (bridge_active),a
    ld hl,(bridge_dest)
    ld (songid),hl
    ret
legato_exit:
    inc hl
    ld de,songid
    ldi
    ldi
    ld a,(hl)
    ld (ties),a
    ret
    IF $ > 08000h
    .ERROR Interactive driver exceeds fixed M1
    ENDIF
