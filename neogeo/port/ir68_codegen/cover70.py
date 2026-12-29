"""Profil 0x7001. Validation de C1 et sélection des segments antérieurs."""

def partial(obj):
    if '.ir68.cover' not in obj.names:return False
    return obj.contents(obj.names.index('.ir68.cover'))[:2] in (b'\x70\x01',b'\x71\x01',b'\x72\x01',b'\x72\x02',b'\x73\x01')


def check_strips(raw):
    """Les bandes ordinaires sont aussi utilisées en cas de repli."""
    if len(raw)!=1048576:raise ValueError('Dimensions C1')
    for start,y in [(1,0),(227,15)]:
        for color in range(1,5):
            for width in range(1,17):
                expected=bytearray(128)
                for x in range(width):
                    for plane,offset in enumerate((0,2,1,3)):
                        if color & (1<<plane):
                            expected[64*(x<8)+4*y+offset]|=1<<(x%8)
                tile=start+16*(color-1)+width-1
                if raw[128*tile:128*(tile+1)]!=expected:
                    raise ValueError(f'Bande C1 incompatible, tuile {tile}')


def prefix(cap,stacked=False):
    # Le suffixe a déjà été vérifié. Réserver un ou onze sprites et conserver
    # les débordements dans leur ordre d'origine. Une erreur reprend
    # la liste entière via le chemin ordinaire dans la banque privée.
    return f"""    cmpi.l #-3,d0
    bne.w prefix
short72:
    cmpi.w #16,d4
    bhi.w prefix
    movem.l d2-d5/a3-a5,-(sp)
    movea.l a0,a3
    lea $109800.l,a0
    movea.w d2,a4
    movea.w d5,a5
    movea.l $108000.l,a2
    lea 256(a2),a1
    moveq #{min(76,cap)-(1 if stacked else 11)},d7
row70:
    cmpa.l a3,a0
    beq.w accept70
    move.w (a0)+,d2
    cmpi.w #3,d2
    bhi.w stop70
    move.w (a0)+,d3
    cmpi.w #319,d3
    bhi.w stop70
    move.w (a0)+,d4
    lsr.w #1,d4
    bcs.w stop70
    bne.s size70
    moveq #1,d4
size70:
    cmpi.w #16,d4
    bhi.w stop70
    move.w d3,d6
    add.w d4,d6
    cmpi.w #320,d6
    bhi.w stop70
    moveq #0,d5
    move.w (a0)+,d5
    subi.w #$2000,d5
    cmpi.w #6680,d5
    bhi.w stop70
    move.w d5,d1
    andi.w #7,d1
    bne.w stop70
    lsr.w #3,d5
    mulu.w #205,d5
    andi.w #1023,d5
    cmpi.w #167,d5
    bhi.w stop70
    cmpa.w d3,a4
    bhi.s keep70
    cmpa.w d6,a5
    bhs.w row70
keep70:
    subq.w #1,d7
    bcs.s stop70
    lsl.w #7,d3
    subq.w #1,d2
    andi.w #3,d2
    lsl.w #4,d2
    add.w d4,d2
    cmp.w $100014.l,d5
    bhs.s below70
    subi.w #15,d5
    addi.w #226,d2
below70:
    neg.w d5
    addi.w #488,d5
    lsl.w #7,d5
    addq.w #1,d5
    move.w d5,2048(a1)
    move.w d3,3072(a1)
    move.w d2,(a1)+
    bra.w row70
stop70:
    movem.l (sp)+,d2-d5/a3-a5
    bra.w done
accept70:
    movem.l (sp)+,d2-d5/a3-a5
    bra.w panel70
"""

def scan():
    # 167 lignes après la ligne initiale, par blocs de quatre.
    step="""    add.l d7,d3
    cmp.l -(a0),d3
    bne.s miss70
    cmp.l -(a0),d2
    bne.s miss70
"""
    return """    subq.l #8,a0
    moveq #40,d7
    moveq #40,d6
scan70:
"""+step*4+"""    dbra d6,scan70
"""+step*3+"""    bra.s valid70
miss70:
    bra.w done
valid70:
"""


def decode_line():
    # 40 y = 8 * 5 y. Le produit 5 * 205 vaut 1 modulo 1024.
    # Dans [0,835] le multiple de 5 correspondant à y <= 167 est unique.
    return """    move.w d1,d6
    andi.w #7,d6
    bne.w done
    lsr.w #3,d1
    mulu.w #205,d1
    andi.w #1023,d1
    cmpi.w #167,d1
    bhi.w done
"""
