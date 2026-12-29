"""Adaptateur de publication MC68000 pour les colonnes hautes du profil empilé."""
from stacked72 import writer
def build(src,mode):
    if mode=='all':return src
    if mode not in ('tiles','keep'):raise ValueError(mode)
    if src.count(writer())!=1:raise ValueError('Profil empilé attendu')
    if src.count('    clr.l $100004.l\n')!=1:raise ValueError('Initialisation')
    if '#64,d4' not in src or '$108100' in src:raise ValueError('Réservation de colonnes')
    src=src.replace('    clr.l $100004.l\n','''    clr.l $100004.l
    lea $108100.l,a0
    moveq #63,d0
reset92:
    clr.l (a0)+
    dbra d0,reset92
''')
    old=writer()
    begin,loop=old.split('stack72:\n')
    begin=begin.replace('    adda.w d2,a0\n','''    adda.w d2,a0
    lea $108100.l,a4
    adda.w d2,a4
    adda.w d2,a4
''')
    stores=loop[loop.index('    move.w d0,(a1)'):loop.index('    subi.w #64,d2')]
    # D0 contient une marque de validité dans le mot fort. L'incrément
    # de la dernière tuile est limité au mot faible.
    compare='    cmp.l d1,d0\n    beq.w next92\n' if mode=='keep' else ''
    quick='    move.w d0,(a1)\n    nop\n'
    replacement=begin+'''stack72:
    move.l -(a4),d1
    moveq #1,d0
    swap d0
    move.w -(a0),d0
'''+compare+'''    move.l d0,(a4)
    tst.l d1
    bne.w hot92
    move.w d2,(a2)
'''+stores+'''    bra.w next92
hot92:
    move.w #2,4(a2)
    move.w d2,(a2)
'''+quick*9+'    addq.w #1,d0\n'+quick+'''    move.w #1,4(a2)
next92:
    subi.w #64,d2
    dbra d4,stack72
end72:
'''
    return src.replace(old,replacement)
