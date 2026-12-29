"""Génération d'une dichotomie exacte en assembleur GNU pour le MC68000."""

def emit_tree(columns, stride=8):
    """Calculer la première colonne au seuil pour un intervalle encadré.

    a1 désigne les vecteurs Q12 big-endian (dx, dy) séparés de stride octets.
    d0.w et d1.w contiennent le point relatif, d6.l le seuil (0 ou 1).
    Le prédicat dx*y - dy*x >= seuil doit être faux à gauche et vrai à droite
    avec une seule transition. Résultat dans d2.l. Registre d3 détruit.
    """
    if not 2 <= columns <= 128 or stride < 4 or stride % 2 or (columns-2)*stride+2 > 32767:
        raise ValueError("Nombre de colonnes ou pas incompatible avec le 68000")

    def generate(lo, hi):
        if lo == hi:
            yield f" moveq #{lo},%d2"
            yield " rts"
            return
        mid = (lo + hi) // 2
        yield " move.w %d1,%d2"
        yield f" muls.w {mid*stride}(%a1),%d2"
        yield " move.w %d0,%d3"
        yield f" muls.w {mid*stride+2}(%a1),%d3"
        yield " sub.l %d3,%d2"
        yield " cmp.l %d6,%d2"
        # Une feuille occupe 4 octets, un nœud interne au plus 20.
        size = mid-lo+1
        suffix = ".s" if size*4+(size-1)*20 <= 126 else ".w"
        yield f" blt{suffix} .Lsplit{mid}"
        yield from generate(lo, mid)
        yield f".Lsplit{mid}:"
        yield from generate(mid+1, hi)

    return "\n".join(generate(1, columns-1))+"\n"


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("columns", type=int)
    parser.add_argument("--stride", type=int, default=8)
    args = parser.parse_args()
    print(emit_tree(args.columns, args.stride), end="")

