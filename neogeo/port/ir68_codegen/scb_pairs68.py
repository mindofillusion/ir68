"""Émission SCB1 directe par paires de bandes sur Neo Geo, assembleur GNU."""
def emit_pairs(pairs=40, rows=14, stride=128, scratch=0x10b000):
    """a0 pointe sur les colonnes, a1 sur le port de données, d7 sur le premier SCB1.
    Une ligne consomme six échantillons par bande. Deux bits de luminance par octet,
    teinte dans le quartet haut. Chaque palette contient les groupes bas puis haut.
    Le pixel 1 ou 4 nul de la bande droite neutralise la teinte correspondante.
    L'appelant règle l'incrément VRAM à 1 et réserve 2*pairs sprites successifs.
    Registres d0..d7, a0..a6 et CCR modifiés. Une inclusion par unité d'assemblage.
    """
    if any(type(n) is not int for n in (pairs, rows, stride, scratch)):
        raise TypeError("paramètre entier attendu")
    if not (1 <= pairs <= 128 and 1 <= rows <= 32):
        raise ValueError("taille de bande invalide")
    if stride % 2 or not (6*rows <= stride <= 32768):
        raise ValueError("pas incompatible avec les lectures par mots")
    if scratch % 2 or not (0x100000 <= scratch < 0x110000 and scratch+2*max(0,rows-4) <= 0x110000):
        raise ValueError("tampon de palette hors RAM ou non aligné")
    return rf""" move.w #0x0303,%d4
 move.w #0x00f0,%d5
 moveq #{pairs-1},%d6
 .macro tile src
 move.w (\src)+,%d1
 and.w %d4,%d1
 add.w %d1,%d1
 add.w %d1,%d1
 move.w (\src)+,%d0
 and.w %d4,%d0
 or.w %d0,%d1
 add.w %d1,%d1
 add.w %d1,%d1
 move.w (\src)+,%d0
 and.w %d4,%d0
 or.w %d0,%d1
 move.w %d1,(%a1)
 .endm
.Lduo:
 move.w %d7,-2(%a1)
 lea 0x{scratch:x},%a3
 .set row9,0
 .rept {rows}
 | Composition simultanée du code et des attributs de la première bande.
 | La palette stocke les groupes dans l'ordre inverse pour éviter une rotation.
 move.w (%a0)+,%d1
 moveq #0,%d2
 tst.b {stride-1}(%a0)
 beq.s 1f
 move.w %d1,%d2
 and.w %d5,%d2
 lsl.w #4,%d2
1:
 and.w %d4,%d1
 add.w %d1,%d1
 add.w %d1,%d1
 move.w (%a0)+,%d0
 and.w %d4,%d0
 or.w %d0,%d1
 add.w %d1,%d1
 add.w %d1,%d1
 move.w (%a0)+,%d0
 tst.b {stride-2}(%a0)
 beq.s 2f
 move.w %d0,%d3
 and.w #0xf000,%d3
 or.w %d3,%d2
2:
 and.w %d4,%d0
 or.w %d0,%d1
 move.w %d1,(%a1)
 move.w %d2,(%a1)
 .if row9==0
 movea.w %d2,%a2
 .elseif row9==1
 movea.w %d2,%a4
 .elseif row9==2
 movea.w %d2,%a5
 .elseif row9==3
 movea.w %d2,%a6
 .else
 move.w %d2,(%a3)+
 .endif
 .set row9,row9+1
 .endr
 move.b %d0,0x300001
 add.w #64,%d7
 move.w %d7,-2(%a1)
 lea 0x{scratch:x},%a3
 lea {stride-6*rows}(%a0),%a0
 .set row9,0
 .rept {rows}
 tile %a0
 .if row9==0
 move.w %a2,(%a1)
 .elseif row9==1
 move.w %a4,(%a1)
 .elseif row9==2
 move.w %a5,(%a1)
 .elseif row9==3
 move.w %a6,(%a1)
 .else
 move.w (%a3)+,(%a1)
 .endif
 .set row9,row9+1
 .endr
 lea {stride-6*rows}(%a0),%a0
 add.w #64,%d7
 dbra %d6,.Lduo
"""


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pairs", type=int, default=40)
    parser.add_argument("--rows", type=int, default=14)
    parser.add_argument("--stride", type=int, default=128)
    parser.add_argument("--scratch", type=lambda n:int(n,0), default=0x10b000)
    print(emit_pairs(**vars(parser.parse_args())), end="")

