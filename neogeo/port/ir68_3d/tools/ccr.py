"""Régression LLVM m68k. Rejet de la séquence erronée vue au contact du sol."""
import re
from pathlib import Path
bad=re.compile(r"^\s*or\.l\s+%d\d,\s*%d\d\s*\n\s*move\.b\s+\(\d+,%sp\),\s*%d\d\s*\n\s*beq\s+[^\n]+\n\s*movem\.l\s+%d\d,\s*\(\d+,%sp\)",re.M)
def check(code):
    if bad.search(code):raise ValueError("Vérifier le flag Z de la branche après le rechargement de pile")
def check_assembly(s):
    assert bad.search(" or.l %d1, %d5\n move.b (2,%sp), %d6\n beq .LBB22_5\n movem.l %d0, (10,%sp)")
    check(s)
    # Sur MC68000 MOVE vers Dn redéfinit NZ et efface VC.
    # Un BLT après avoir chargé le mot de rejet examine alors ce mot.
    # Un BHI suivant un décalage copié dans Dn perd la retenue du SUB.
    clobber=re.compile(r"sub\.l\s+#(?:64|65535),\s*(%d[0-7])\s+move\.l\s+%[ad][0-7],\s*\1\s+(?:blt|bhi)\s")
    if clobber.search(s):
        raise ValueError("IR68 3D, indicateurs de comparaison écrasés par MOVE avant BLT ou BHI")
    # CMP ne met pas à jour X. Scc produit 255 et non 1.

    if re.search(r'cmpi?\.\w[^\n]*\n\s*subx\.',s):
        raise ValueError("LLVM 68000, CMP suivi de SUBX sans mise à jour de X")
    if re.search(r'move\.[wl]\s+\$(300000|340000|380000),',s):
        raise ValueError("Lecture de port élargie par LLVM")

    # Dans le choix du profil de piste, MOVE change Z et efface C avant BHI.
    risk=re.compile(r"sub\.l\s+#(?:63|127),\s*%d[0-7]\s+move\.l\s+%d[0-7],\s*%d[0-7]\s+bhi\s")
    assert risk.search('sub.l #63, %d4\n move.l %d6, %d4\n bhi .skip')
    for section in s.split('.section'):
        if 'pilot5field' in section and risk.search(section):
            raise ValueError('Comparaison de pente écrasée par un MOVE avant BHI')
    # Un MOVE vers Dn détruit Z avant BNE, contrairement à MOVEA.
    # Régressions observées sur la boucle des 21 hauteurs et celle du globe.
    loop48=re.compile(r"sub\.l\s+#(?:1086824|1086826|48),\s*%d[0-7]\s+(?:move\.l\s+%[da]\d,\s*%a\d\s+){0,3}move\.l\s+%d\d,\s*%d\d\s+(?:move\.l\s+%[da]\d,\s*%a\d\s+){0,3}bne\s+\.LBB")
    assert loop48.search("sub.l #1086824, %d3\nmove.l %d0, %d3\nmove.l %d1, %a4\nbne .LBB75_9")
    assert loop48.search("sub.l #48, %d2\nmove.l %d0, %a4\nmove.l %d1, %a3\nmove.l %d5, %d7\nbne .LBB35_7")
    if loop48.search(s):
        raise ValueError("MOVE vers Dn avant le branchement de fin de boucle 68000")


if __name__=="__main__":
    check_assembly(Path("ir68demo.s").read_text())
