"""Ancrage vertical de colonnes opaques sur une seule ligne, pour MC68000.
La table de lignes reçoit dans les mots 0,1 le Y biaisé et le décalage d'index.
Les mots 2 à 18 contiennent les largeurs de couleur 1, le dernier le noir plein.
"""
import schedule61
PIVOT=83
LIMIT=76
SHIFT=226
def yword(y):return ((488-y)<<7)|1
def line(y,pivot=PIVOT):
    up=y<pivot
    return (yword(y-15*up),34*up,*(max(i,1)+SHIFT*up for i in range(17)),64+SHIFT*up)
def drawer(c):
    idx=c or 4
    widths=','.join(str((idx-1)*16+max(1,i)+offset) for offset in (0,SHIFT) for i in range(17))
    # Un accès indexé dans la ligne suffit pour la couleur la plus fréquente.
    fast=c==1
    adjust='' if fast else '    add.w 2(a3),d5\n'
    final='36(a3,d5.w)' if fast else 'sizes62+32(pc,d5.w)'
    if c in (0,1):full=f"    move.w {38 if not c else 36}(a3),(a2)+"
    else:
        full=f"""    tst.w 2(a3)
    beq.s normal62
    move.w #{16*idx+SHIFT},(a2)+
    bra.s next62
normal62:
    move.w #{16*idx},(a2)+
next62:"""
    # La dernière écriture avance le pointeur. Le chemin court tombe directement
    # sur le dernier fragment. L'appelant conserve D4 (abscisse).
    return f"""    movea.l $100000.l,a2
    move.w d4,d6
    lsl.w #7,d6
more62:
    subi.w #32,d5
    bhi.s wide62
{adjust}    move.w (a3),2048(a2)
    move.w d6,3072(a2)
    move.w {final},(a2)+
    move.l a2,$100000.l
    rts
wide62:
    move.w (a3),2048(a2)
    move.w d6,3072(a2)
{full}
    addi.w #2048,d6
    bra.s more62
"""+("" if fast else f"sizes62:\n    dc.w {widths}\n")
def writer():
    src=schedule61.writer().replace('#76,d4',f'#{2*LIMIT},d4')
    # Les deux tables de sauts ne sont jamais indexées au-delà de 152.
    for op in ('    move.w (a0)+,(a1)\n','    move.w d1,(a1)\n    nop\n'):
        assert src.count(op)>=381
        src=src.replace(op*381,op*(2*LIMIT))
    return src
def decide():
    # D0 = coupe retenue ou -1. D1 = nombre de colonnes. D2 = charge haute.
    # Les tuiles des deux côtés ont des intervalles de numéros disjoints.
    s=f"""    move.w $100002.l,d1
    subi.w #256,d1
    moveq #0,d0
    move.w $100014.l,d0
    cmpi.w #{LIMIT*2},d1
    bls.w good62
    cmpi.w #{LIMIT*4},d1
    bhi.w fail62
    lea $100100.l,a0
    moveq #64,d4
    moveq #0,d2
    lea countend62(pc),a1
    move.w d1,d5
    add.w d5,d5
    add.w d1,d5
    neg.w d5
    jmp (a1,d5.w)
"""
    for i in range(2*LIMIT):
        s+=f"""    cmp.w (a0)+,d4
    bcc.s next62_{i}
    addq.w #1,d2
next62_{i}:
"""
    s+=f"""countend62:
    lsr.w #1,d1
    cmpi.w #{LIMIT},d2
    bhi.s upper62
    sub.w d2,d1
    cmpi.w #{LIMIT},d1
    bls.w good62
    move.w d1,d2
    move.w #{yword(0)},d3
    move.w #1920,d4
    move.w #{SHIFT},d5
    move.w #-128,d6
    moveq #1,d7
    bra.s adjust62
upper62:
    move.w #{(yword(-16)&65535)},d3
    move.w #-1920,d4
    move.w #-{SHIFT},d5
    move.w #128,d6
    moveq #-1,d7
adjust62:
    move.w d0,d1
    lsl.w #7,d1
    sub.w d1,d3
    move.w $100002.l,d1
    subi.w #256,d1
    move.w d1,d7
    mulu.w #7,d7
    neg.w d7
    lea endscan62(pc),a1
    adda.w d7,a1
    moveq #1,d7
    tst.w d4
    bpl.s positive62
    moveq #-1,d7
positive62:
    lsr.w #1,d1
    subi.w #{LIMIT},d1
row62:
    add.w d7,d0
    cmpi.w #200,d0
    bhi.w fail62
    lea $100900.l,a0
    jmp (a1)
"""
    # Chaque entrée fait quatorze octets. On entre au premier test utile.
    for i in range(2*LIMIT):
        s+=f"""    cmp.w (a0)+,d3
    bne.s keep62_{i}
    add.w d4,-2(a0)
    add.w d5,-2050(a0)
    subq.w #1,d2
keep62_{i}:
"""
    return s+f"""endscan62:
    cmp.w d1,d2
    blo.w fail62
    add.w d6,d3
    cmpi.w #{LIMIT},d2
    bhi.w row62
    move.w $100014.l,d1
    move.w d0,$100014.l
    move.w d1,d2
    mulu.w #40,d2
    lea $102000.l,a0
    adda.w d2,a0
    tst.w d7
    bmi.s reduce62
expand62:
    add.w d4,(a0)
    move.w #34,2(a0)
    add.w d5,4(a0)
    add.w d5,6(a0)
    add.w d5,8(a0)
    add.w d5,10(a0)
    add.w d5,12(a0)
    add.w d5,14(a0)
    add.w d5,16(a0)
    add.w d5,18(a0)
    add.w d5,20(a0)
    add.w d5,22(a0)
    add.w d5,24(a0)
    add.w d5,26(a0)
    add.w d5,28(a0)
    add.w d5,30(a0)
    add.w d5,32(a0)
    add.w d5,34(a0)
    add.w d5,36(a0)
    add.w d5,38(a0)
    lea 40(a0),a0
    addq.w #1,d1
    cmp.w d0,d1
    bne.s expand62
    rts
reduce62:
    lea -40(a0),a0
    add.w d4,(a0)
    clr.w 2(a0)
    add.w d5,4(a0)
    add.w d5,6(a0)
    add.w d5,8(a0)
    add.w d5,10(a0)
    add.w d5,12(a0)
    add.w d5,14(a0)
    add.w d5,16(a0)
    add.w d5,18(a0)
    add.w d5,20(a0)
    add.w d5,22(a0)
    add.w d5,24(a0)
    add.w d5,26(a0)
    add.w d5,28(a0)
    add.w d5,30(a0)
    add.w d5,32(a0)
    add.w d5,34(a0)
    add.w d5,36(a0)
    add.w d5,38(a0)
    subq.w #1,d1
    cmp.w d0,d1
    bne.s reduce62
good62:
    rts
fail62:
    moveq #-1,d0
    rts
"""

def boot():
    """Construire une fois les enregistrements à pas de 40 en RAM de travail."""
    asm=f"""    lea $102028.l,a0
    clr.l $100010.l
    move.w #{PIVOT},$100014.l
"""
    for start,end in ((0,PIVOT),(PIVOT,200)):
        y,d,*tiles=line(start)
        for i,reg in enumerate(['d1','d2','d3','d4','d5','d6','a1','a2','a3']):
            asm+=f"    move.l #{(tiles[2*i]<<16)+tiles[2*i+1]},{reg}\n"
        asm+=f"""    move.w #{y},d0
    moveq #{end-start-1},d7
init62_{start}:
    movem.l d1-d6/a1-a3,-(a0)
    move.w #{d},-2(a0)
    move.w d0,-4(a0)
    lea 76(a0),a0
    subi.w #128,d0
    dbra d7,init62_{start}
"""
    return asm+'    rts\n'

