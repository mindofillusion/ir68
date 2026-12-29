"""Petits noyaux MC68000 en syntaxe GNU as, sans données de scène.

Les branches indexées du 68000 utilisent des extensions brèves. Les distances
sont comptées depuis le mot d'extension de chaque instruction. Une entrée
traite de 1 à count éléments, toujours sur les derniers blocs du noyau.
"""


def _offsets(count: int, stride: int, unit: int) -> str:
    if type(count) is not int or type(stride) is not int:
        raise TypeError("Nombre de blocs et taille entière en octets attendus")
    if not 1 <= count <= 16384 or stride <= 0 or stride % 2:
        raise ValueError("Nombre de blocs ou taille de bloc invalide")
    if stride * (count - 1) > (255 if unit == 1 else 32767):
        raise ValueError("Déplacement non représentable")
    directive = " .byte " if unit == 1 else " .word "
    return directive + ",".join(str(i * stride) for i in range(count))


def inline_tail(count: int, stride: int) -> str:
    """Table inline. D2.W = -longueur, bits 8..15 de D0 nuls à l'entrée.

    D0.B et CCR modifiés. Le corps déroulé commence juste après la table.
    Le déplacement jusqu'à sa fin tient sur huit bits signés.
    """
    table = _offsets(count, stride, 1)
    if count % 2 or count + 6 > 127:
        raise ValueError("Table impaire ou hors de portée du PC")
    return (f" move.b {count + 6}(%pc,%d2.w),%d0\n"
            f" jmp {count + 2}(%pc,%d0.w)\n" + table)


def word_tail(count: int, stride: int, label: str) -> tuple[str, str]:
    """Renvoie la table et le saut à placer séparément dans la même section.

    Le label de fin de table doit se trouver à -128..127 octets du mot
    d'extension du MOVE.W. Ne pas exécuter la table. Le corps suit le saut.
    D2.W = -longueur. D0 est remis à zéro, D2.W et CCR sont modifiés.
    """
    if not isinstance(label, str) or not label.isascii() or not label.isidentifier():
        raise ValueError("Identifiant local invalide")
    name = ".L" + label
    return (_offsets(count, stride, 2) + "\n" + name + ":",
            " add.w %d2,%d2\n"
            f" move.w {name}(%pc,%d2.w),%d2\n"
            " moveq #0,%d0\n"
            " jmp 2(%pc,%d2.w)")


def paired_rows(count: int) -> str:
    """Deux flux indépendants d'indices signés et un matériau partagé.

    Chaque ligne occupe 12 octets. A3 et A2 avancent de deux octets par
    ligne. A0 et A4 avancent d'un octet. A1 reste fixe. D1.W et CCR changent.
    """
    if type(count) is not int or not 1 <= count <= 32767 // 12:
        raise ValueError("Hauteur incompatible avec un saut indexé par mot")
    return (" move.w (%a3)+,%d1\n"
            " move.b (%a1,%d1.w),(%a0)+\n"
            " move.w (%a2)+,%d1\n"
            " move.b (%a1,%d1.w),(%a4)+\n") * count
