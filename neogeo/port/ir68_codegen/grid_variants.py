"""MC68000. Deux transformations indépendantes, comparées au noyau historique."""
def variant(original, grouped, mask):
    text=original
    if mask:
        for axis,reg in [('x','d3'),('y','d4')]:
            start=text.index('    move.w d6,d7',text.index('    beq.s '+axis+'open'))
            end=text.index(axis+'open:',start)
            # BTST sur registre utilise l'indice modulo 32. Récupérer la face entière
            # uniquement pour les collisions, sans perdre les indicateurs hauts.
            text=text[:start]+f"""    move.l #$08090001,d7
    lsr.w #1,d6
    btst d6,d7
    bne.s {axis}open
    move.b (a4,{reg}.w),d6
    bra hit{axis}
"""+text[end:]
    if grouped:
        first=text.index('ray:')
        last=text.index('readyy:',first)
        # d3/d4 et les deux distances au bord sont invariants dans un quadrant.
        # Les axes nuls empruntent la préparation positive, puis la sentinelle.
        text=text[:first]+"""    subq.l #4,sp
quadrant:
    move.l #$00080001,d3
    move.l #$02000000,d4
    moveq #0,d0
    move.b 71(sp),d0
    tst.w (a1)
    bpl.s plusx
    move.l #$fff80003,d3
    bra.s keepx
plusx:
    neg.w d0
    addi.w #256,d0
keepx:
    move.w d0,(sp)
    moveq #0,d1
    move.b 73(sp),d1
    tst.w 2(a1)
    bpl.s plusy
    move.l #$fe000002,d4
    bra.s keepy
plusy:
    neg.w d1
    addi.w #256,d1
keepy:
    move.w d1,2(sp)
ray:
    move.w 4(sp),d2
    move.w #32000,d0
    tst.w (a1)
    beq.s readyx
    move.w (sp),d0
    muls.w 4(a1),d0
    lsr.l #8,d0
readyx:
    move.w #32000,d1
    tst.w 2(a1)
    beq.s readyy
    move.w 2(sp),d1
    muls.w 6(a1),d1
    lsr.l #8,d1
"""+text[last:]
        text=text.replace('    add.w 68(sp),d0','    add.w 72(sp),d0').replace('    add.w 66(sp),d0','    add.w 70(sp),d0')
        # SWAP ne préserve pas N. Rétablir d4 AVANT de tester l'indice.
        text=text.replace('    bmi.s miss\n    swap d4','    swap d4\n    tst.w d2\n    bmi.s miss')
        text=text.replace('    bne ray\n    addq.l #2,sp','''    beq.s last_ray
    move.l -8(a1),d6
    move.l (a1),d7
    eor.l d7,d6
    andi.l #$80008000,d6
    beq ray
    bra quadrant
last_ray:
    addq.l #6,sp''')
    return text
