"""Émission SCB1 directe par paires de bandes sur Neo Geo, assembleur GNU."""
def emit_pairs(pairs=40, rows=14, stride=128, scratch=0x10b000, *, stream=False, sparse=False, packed=False):
    """a0 pointe sur les colonnes, a1 sur le port de données, d7 sur le premier SCB1.
    Une ligne consomme six échantillons par bande. Deux bits de luminance par octet,
    teinte dans le quartet haut. Chaque palette contient les groupes bas puis haut.
    Le pixel 1 ou 4 nul de la bande droite neutralise la teinte correspondante.
    L'appelant règle l'incrément VRAM à 1 et réserve 2*pairs sprites successifs.
    Registres d0..d7, a0..a6 et CCR modifiés. Une inclusion par unité d'assemblage.
    En mode stream, une seule paire est consommée. L’appelant gère le
    chien de garde et recharge les registres de départ à chaque émission.
    Si sparse est actif, une teinte nulle à gauche évite la lecture
    correspondante à droite. Les échantillons doivent venir de RAM stable.
    packed exige stream et des octets dont les bits 2 et 3 sont nuls.
    Le mot médian peut alors être combiné directement en mémoire.
    """
    if any(type(f) is not bool for f in (stream, sparse, packed)):
        raise TypeError("indicateur de flux booléen attendu")
    if packed and not stream:
        raise ValueError("packed exige le mode flux")
    if stream and pairs != 1:
        raise ValueError("une seule paire en mode flux")
    if any(type(n) is not int for n in (pairs, rows, stride, scratch)):
        raise TypeError("paramètre entier attendu")
    if not (1 <= pairs <= 128 and 1 <= rows <= 32):
        raise ValueError("taille de bande invalide")
    if stride % 2 or not (6*rows <= stride <= 32768):
        raise ValueError("pas incompatible avec les lectures par mots")
    if scratch % 2 or not (0x100000 <= scratch < 0x110000 and scratch+2*max(0,rows-(3 if packed else 4)) <= 0x110000):
        raise ValueError("tampon de palette hors RAM ou non aligné")
    init = "move.w #0xf000,%d6" if stream else f"moveq #{pairs-1},%d6"
    mask = "%d6" if stream else "#0xf000"
    watchdog = "" if stream else " move.b %d0,0x300001\n"
    if sparse:
        low = f""" move.w %d1,%d2
 and.w %d5,%d2
 beq.s 1f
 tst.b {stride-1}(%a0)
 bne.s 3f
 moveq #0,%d2
 bra.s 1f
3:"""
        high = f""" move.w %d0,%d3
 and.w {mask},%d3
 beq.s 2f
 tst.b {stride-2}(%a0)
 beq.s 2f"""
    else:
        low = f""" moveq #0,%d2
 tst.b {stride-1}(%a0)
 beq.s 1f
 move.w %d1,%d2
 and.w %d5,%d2"""
        high = f""" tst.b {stride-2}(%a0)
 beq.s 2f
 move.w %d0,%d3
 and.w {mask},%d3"""
    middle = r""" move.w (\src)+,%d0
 and.w %d4,%d0
 or.w %d0,%d1"""
    retain = ""
    advance = "add.w #64,%d7\n move.w %d7,-2(%a1)"
    if packed:
        middle = r""" or.w (\src)+,%d1
 and.w %d7,%d1"""
        retain = " add.w #64,%d7\n movea.w %d7,%a6\n move.w #0x0f0f,%d7\n"
        advance = "move.w %a6,-2(%a1)"
    slot_a6 = "" if packed else """ .elseif row9==3
 movea.w %d2,%a6
"""
    load_a6 = "" if packed else """ .elseif row9==3
 move.w %a6,(%a1)
"""
    first_middle = middle.replace(r"\src", "%a0")
    body = rf""" move.w #0x0303,%d4
 move.w #0x00f0,%d5
 {init}
 .macro tile src
 move.w (\src)+,%d1
 and.w %d4,%d1
 add.w %d1,%d1
 add.w %d1,%d1
{middle}
 add.w %d1,%d1
 add.w %d1,%d1
 move.w (\src)+,%d0
 and.w %d4,%d0
 or.w %d0,%d1
 move.w %d1,(%a1)
 .endm
.Lduo:
 move.w %d7,-2(%a1)
{retain} lea 0x{scratch:x},%a3
 .set row9,0
 .rept {rows}
 | Composition simultanée du code et des attributs de la première bande.
 | La palette stocke les groupes dans l'ordre inverse pour éviter une rotation.
 move.w (%a0)+,%d1
{low}
 lsl.w #4,%d2
1:
 and.w %d4,%d1
 add.w %d1,%d1
 add.w %d1,%d1
{first_middle}
 add.w %d1,%d1
 add.w %d1,%d1
 move.w (%a0)+,%d0
{high}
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
{slot_a6} .else
 move.w %d2,(%a3)+
 .endif
 .set row9,row9+1
 .endr
{watchdog} {advance}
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
{load_a6} .else
 move.w (%a3)+,(%a1)
 .endif
 .set row9,row9+1
 .endr
"""
    if stream:
        return body
    return body + rf""" lea {stride-6*rows}(%a0),%a0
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
    parser.add_argument("--stream", action="store_true", help="une seule paire, chien de garde géré par l’appelant")
    parser.add_argument("--sparse", action="store_true", help="tester la teinte avant la bande droite")
    parser.add_argument("--packed", action="store_true", help="bits 2 et 3 garantis nuls, en flux")
    print(emit_pairs(**vars(parser.parse_args())), end="")

