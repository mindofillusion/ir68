"""Émission SCB1 pour 68000, incrément VRAM déjà réglé à 1.

Les mots bas des tuiles peuvent venir d'une table ROM par colonne.
Le pilote sélectionne les bits hauts de page dans l'attribut commun.
Les écritures de données utilisent un déplacement 16 bits, même pour Dn.
"""
import re


def emit(rows, label, *, columns=None, attribute=None, pitch=None, palette_step=None, stack_pitch=False):
    """Table: A0 source, D1 adresse, D0 attribut. Si attribut constant: D0 adresse.
    Linéaire: D0 tuile, D1 attribut, A0 adresse, A1 largeur (mot bas).
    Avec stack_pitch, le pas source en tuiles est le mot à 6(SP) en entrée.
    Ce mode linéaire remplace le pas constant et utilise D4 en interne.
    Les registres D2-D7 et A2-A6 sont préservés. D0-D1, A0-A1 et CCR volatils.
    L'appelant garantit que les tuiles restent dans la même page.
    """
    if not re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*", label):
        raise ValueError("Étiquette invalide")
    if type(rows) is not int or not 1 <= rows <= 32:
        raise ValueError("Hauteur SCB1 invalide")
    loop = ".Lstream_" + label
    out = []
    port = "(2,%a1)"
    if type(stack_pitch) is not bool or (stack_pitch and
            any(x is not None for x in (pitch, columns, attribute, palette_step))):
        raise ValueError("Pas de colonne ambigu")
    if columns is not None:
        if type(columns) is not int or not 1 <= columns <= 381 or pitch is not None or palette_step is not None:
            raise ValueError("Dimensions de table invalides")
        if attribute is not None and (type(attribute) is not int or not 0 <= attribute <= 65535):
            raise ValueError("Attribut invalide")
        addr, ink = ("%d1", "%d0") if attribute is None else ("%d0", f"#{attribute}")
        out += ["move.l %d2,-(%sp)", f"move.w #{columns-1},%d2", "lea $3c0000,%a1",
                loop + ":", f"move.w {addr},(%a1)"]
        for _ in range(rows):
            out += [f"move.w (%a0)+,{port}", f"move.w {ink},{port}"]
        out += [f"add.w #64,{addr}", f"dbra %d2,{loop}", "move.l (%sp)+,%d2", "rts"]
    else:
        if not stack_pitch and (attribute is not None or type(pitch) is not int or not rows <= pitch <= 65535):
            raise ValueError("Pas de colonne invalide")
        out += ["movem.l %d2-%d4,-(%sp)", "move.l %a0,%d3", "move.l %a1,%d2",
                "tst.w %d2", f"beq {loop}_done", "subq.w #1,%d2", "lea $3c0000,%a1"]
        if stack_pitch:
            # Three long registers saved above the original pitch argument.
            out += ["move.w (18,%sp),%d4", f"sub.w #{rows-1},%d4"]
        if palette_step is not None:
            lo, hi, delta = palette_step
            if rows != 2 or not (0 <= lo < hi <= 255 and 0 <= delta <= 256-hi):
                raise ValueError("Plage de palettes invalide")
            out += ["move.w %d1,%d4", f"cmpi.w #{lo<<8},%d4", f"bcs {loop}",
                    f"cmpi.w #{hi<<8},%d4", f"bcc {loop}", f"add.w #{delta<<8},%d4"]
        out += [loop + ":", "move.w %d3,(%a1)"]
        for row in range(rows):
            ink = "%d4" if row and palette_step else "%d1"
            out += [f"move.w %d0,{port}", f"move.w {ink},{port}"]
            if not stack_pitch or row+1 < rows:
                out.append("addq.w #1,%d0")
        if stack_pitch:
            out.append("add.w %d4,%d0")
        elif pitch > rows:
            out += [f"add.w #{pitch-rows},%d0"]
        out += ["add.w #64,%d3", f"dbra %d2,{loop}", loop + "_done:",
                "movem.l (%sp)+,%d2-%d4", "rts"]
    return "\n".join(out) + "\n"


def emit_runs(base, runs):
    """Copie des plages de la liste Y. A0 table, D0 premier sprite.
    Les trous restent intacts. D0, A0, A1 et CCR volatils.
    """
    if type(base) is not int or not 0 <= base <= 65535 or not runs:
        raise ValueError("Adresse ou liste invalide")
    out = ["lea $3c0002,%a1", f"add.w #{base},%d0"]
    previous, cursor = 0, 0
    for start, count in runs:
        if (type(start) is not int or type(count) is not int or
                start < cursor or count < 1 or start + count > 381 or
                base + start + count > 65536):
            raise ValueError("Plage SCB invalide")
        if start > cursor:
            out.append(f"adda.w #{2*(start-cursor)},%a0")
        if start != previous:
            out.append(f"add.w #{start-previous},%d0")
        out.append("move.w %d0,(-2,%a1)")
        out.extend(["move.w (%a0)+,(%a1)"] * count)
        previous, cursor = start, start + count
    return "\n".join(out + ["rts", ""])
