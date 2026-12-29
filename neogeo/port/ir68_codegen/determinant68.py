"""Déterminants à premier vecteur constant, pour GNU as et MC68000."""

from math import gcd


def determinant68(dx: int, dy: int, *, x_offset: int, y_offset: int,
                  ray_limit: int) -> str:
    """Émettre D1.L = dx * ry - dy * rx. D0 et les indicateurs sont volatils.

    Les composantes du rayon sont des mots signés à des déplacements pairs
    de A6. L'appelant garantit rx² + ry² <= ray_limit². Le vecteur constant
    et son opposé doivent être représentables sur des mots signés.
    Le résultat fixe N et Z. Le code appelant ne doit pas interpréter V
    comme une preuve de débordement (un décalage peut terminer la séquence).
    """
    if any(type(n) is not int for n in (dx, dy, x_offset, y_offset, ray_limit)):
        raise TypeError("Paramètres entiers attendus")
    if not 0 < max(abs(dx), abs(dy)) <= 32767:
        raise ValueError("Vecteur nul ou composante hors plage")
    if any(d % 2 or not -32768 <= d <= 32766 for d in (x_offset, y_offset)):
        raise ValueError("Déplacement impair ou hors plage")
    if not 1 <= ray_limit <= 32767:
        raise ValueError("Norme maximale du rayon hors plage")

    # Retirer un facteur binaire commun seulement si le déterminant
    # réduit tient en mot signé pour tous les rayons (Cauchy-Schwarz).
    common = gcd(abs(dx), abs(dy))
    shift = min(8, (common & -common).bit_length() - 1)
    a, b = dx >> shift, -dy >> shift
    narrow = (max(abs(a), abs(b)) <= 4
              and (a * a + b * b) * ray_limit ** 2 < 32768 ** 2)
    if not narrow:
        a, b, shift = dx, -dy, 0
    size = "w" if narrow else "l"
    code = []
    emit = code.append

    def product(coefficient, offset, reg):
        factor = abs(coefficient)
        if not narrow and factor not in (1, 2, 4):
            emit(f" move.w #{factor},{reg}")
            emit(f" muls.w {offset}(%a6),{reg}")
            return
        emit(f" move.w {offset}(%a6),{reg}")
        if not narrow:
            emit(f" ext.l {reg}")
        if factor == 3:
            emit(f" add.w {reg},{reg}")
            emit(f" add.w {offset}(%a6),{reg}")
        else:
            for _ in range(factor.bit_length() - 1):
                emit(f" add.{size} {reg},{reg}")

    # Si les signes diffèrent, commencer par le produit positif.
    terms = [(a, y_offset), (b, x_offset)]
    terms = sorted(((v, d) for v, d in terms if v), reverse=True)
    first, offset = terms[0]
    product(first, offset, "%d1")
    if len(terms) == 2:
        second, offset = terms[1]
        op = "add" if (first < 0) == (second < 0) else "sub"
        if narrow and abs(second) == 1:
            emit(f" {op}.w {offset}(%a6),%d1")
        else:
            product(second, offset, "%d0")
            emit(f" {op}.{size} %d0,%d1")
    if first < 0:
        emit(f" neg.{size} %d1")
    if narrow:
        emit(" ext.l %d1")
    if shift:
        emit(f" lsl.l #{shift},%d1")
    return "\n".join(code)
