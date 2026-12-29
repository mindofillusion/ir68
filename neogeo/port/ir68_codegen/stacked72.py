"""Panneaux en colonnes de onze tuiles. Sortie SCB1 complétée dans l'IRQ."""

def stacked(obj):
    if '.ir68.cover' not in obj.names:return False
    return obj.contents(obj.names.index('.ir68.cover'))[:2] in (b'\x72\x01',b'\x72\x02',b'\x73\x01')


def header():
    return """    cmpi.w #$7201,d1
    bne.s notpanel72
    moveq #-4,d0
    bra.s strict69
notpanel72:
"""


def bounds():
    return """    cmpi.l #-4,d0
    bne.s bounds69
    cmpa.l #$109808,a0
    blo.w done
    cmpa.l #$109ac8,a0
    bhi.w done
    bra.s alignment72
bounds69:
"""


def scan():
    from driver71 import scan as full
    return """    cmpi.l #-4,d0
    bne.s full72
    subq.l #8,a0
    bra.w short72
full72:
"""+full()


def count():
    return """    move.w d4,d1
    addi.w #15,d1
    lsr.w #4,d1
    move.w d1,56(a2)
"""


def reset():
    return """    movea.l $108000.l,a0
    clr.w 56(a0)
"""


def writer():
    # Le writer ordinaire a traité la première tuile et rétabli le pas de 1.
    # Les colonnes du panneau sont à la fin de la liste de la banque A6.
    # Ne jamais supposer que les attributs des tuiles suivantes sont nuls.
    stores='    move.w d0,(a1)\n    nop\n    move.w d3,(a1)\n    nop\n'
    return """    move.w 56(a6),d4
    beq.w end72
    subq.w #1,d4
    lea $3c0000.l,a2
    lea 2(a2),a1
    move.w 48(a6),d2
    lea 256(a6),a0
    adda.w d2,a0
    lsl.w #5,d2
    addi.w #1282,d2
    moveq #0,d3
stack72:
    move.w d2,(a2)
    move.w -(a0),d0
"""+stores*9+'    addq.w #1,d0\n'+stores+"""    subi.w #64,d2
    dbra d4,stack72
end72:
"""

