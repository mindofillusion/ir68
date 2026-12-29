    include "symbols.inc"
    include "header.inc"
softdip:
    dc.b 'IR68 AUDIO LAB  '
    dcb.b 48,0
player_start:
    move.b #1,$10fdb6.l
simple_return:
    rts
sys_return:
    jmp $c00444.l
vblank:
    btst #7,$10fd80.l
    bne.s .ours
    jmp $c00438.l
.ours:
    move.w #4,$3c000c
    move.b d0,$300001
    addq.w #1,$100200
    rte
irq2:
    move.w #2,$3c000c
    rte
irq3:
    move.w #1,$3c000c
    rte
    dcb.b $400-*,0
program_entry:
    move.b d0,$300001
    cmpi.b #2,$10fdae
    blo.w sys_return
    move.w #$2700,sr
    lea $10f300,sp
    move.b d0,$3a0013
    move.b d0,$3a001b
    move.b d0,$3a001f
    move.b d0,$3a0001
    move.w #7,$3c000c
    move.b #3,$320000
    move.w #0,$3c0006
    lea $100200,a0
    move.w #895,d0
.zero:
    clr.l (a0)+
    dbra d0,.zero
    ifne RAM_BYTES
    lea DATA_ROM.l,a0
    lea $101000,a1
    move.w #(RAM_BYTES/2)-1,d0
.data:
    move.w (a0)+,(a1)+
    dbra d0,.data
    endc
    move.w #1,$3c0004
    move.w #$8200,$3c0000
    move.w #511,d0
.hide:
    move.w #0,$3c0002
    dbra d0,.hide
    move.w #$7000,$3c0000
    move.w #1279,d0
.fix:
    move.w #0,$3c0002
    dbra d0,.fix
    move.b d0,$300001
    jsr INIT_RUST.l
    move.w #7,$3c000c
    move.w #$2000,sr
.loop:
    stop #$2000
    jsr FRAME_RUST.l
    bra.s .loop
    ifd IR68_ARITH
    dcb.b $780-*,0
rt_set:
    movea.l 4(sp),a0
    move.l 8(sp),d0
    move.l 12(sp),d1
    beq.s .end
.loop:
    move.b d0,(a0)+
    subq.l #1,d1
    bne.s .loop
.end:
    move.l 4(sp),d0
    movea.l d0,a0
    rts
    dcb.b $7c0-*,0
rt_copy:
    movea.l 4(sp),a0
    movea.l 8(sp),a1
    move.l 12(sp),d1
    beq.s .end
.loop:
    move.b (a1)+,(a0)+
    subq.l #1,d1
    bne.s .loop
.end:
    move.l 4(sp),d0
    movea.l d0,a0
    rts
    dcb.b $800-*,0
; Produit signé 16 x 16 -> 32. Paramètres C étendus sur la pile.
    move.w 6(sp),d0
    muls.w 10(sp),d0
    rts
    dcb.b $810-*,0
; __mulsi3 général. Les termes au-delà du bit 31 sont éliminés.
    move.w 4(sp),d1
    mulu.w 10(sp),d1
    move.w 6(sp),d0
    mulu.w 8(sp),d0
    add.w d0,d1
    swap d1
    clr.w d1
    move.w 6(sp),d0
    mulu.w 10(sp),d0
    add.l d1,d0
    rts
    endc
    dcb.b $1000-*,0
    incbin "rust.bin"

