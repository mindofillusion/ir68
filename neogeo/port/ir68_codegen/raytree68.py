"""Génération d'une dichotomie exacte en assembleur GNU pour le MC68000."""

def emit_tree(columns, stride=8, *, profile=None, counters=None, window=None):
    """Calculer la première colonne au seuil pour un intervalle encadré.

    a1 désigne les vecteurs Q12 big-endian (dx, dy) séparés de stride octets.
    d0.w et d1.w contiennent le point relatif, d6.l le seuil (0 ou 1).
    Le prédicat dx*y - dy*x >= seuil doit être faux à gauche et vrai à droite
    avec une seule transition. Résultat dans d2.l. Registre d3 détruit.
    """
    if not 2 <= columns <= 128 or stride < 4 or stride % 2 or (columns-2)*stride+2 > 32767:
        raise ValueError("Nombre de colonnes ou pas incompatible avec le 68000")

    first, last = window if window is not None else (1, columns-1)
    if not 1 <= first <= last < columns:
        raise ValueError("Fenêtre de résultats invalide")
    if counters is not None and (profile is not None or counters % 2 or
                                 counters < 0x100000 or counters+4*(columns-1) > 0x110000):
        raise ValueError("Compteurs non alignés, hors RAM ou profil déjà fourni")
    cuts = {}
    if profile is not None:
        from lekktor68 import counts, splits
        cuts = splits(counts(profile, columns-1), first, last)

    def generate(lo, hi):
        if lo == hi:
            if counters is not None:
                yield f" addq.l #1,0x{counters+4*(lo-1):x}"
            yield f" moveq #{lo},%d2"
            yield " rts"
            return
        mid = cuts.get((lo, hi), (lo + hi) // 2)
        yield " move.w %d1,%d2"
        yield f" muls.w {mid*stride}(%a1),%d2"
        yield " move.w %d0,%d3"
        yield f" muls.w {mid*stride+2}(%a1),%d3"
        yield " sub.l %d3,%d2"
        yield " cmp.l %d6,%d2"
        # Le compteur ajoute 6 octets par feuille. Un nœud occupe au plus 20 octets.
        size = mid-lo+1
        suffix = ".s" if size*(10 if counters is not None else 4)+(size-1)*20 <= 126 else ".w"
        yield f" blt{suffix} .Lsplit{mid}"
        yield from generate(lo, mid)
        yield f".Lsplit{mid}:"
        yield from generate(mid+1, hi)

    return "\n".join(generate(first, last))+"\n"


if __name__ == "__main__":
    import argparse
    from pathlib import Path
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("columns", type=int)
    parser.add_argument("--stride", type=int, default=8)
    parser.add_argument("--profile", type=Path)
    parser.add_argument("--counters", type=lambda x: int(x, 0))
    parser.add_argument("--window", nargs=2, type=int, metavar=("MIN", "MAX"))
    args = parser.parse_args()
    print(emit_tree(**vars(args)), end="")

