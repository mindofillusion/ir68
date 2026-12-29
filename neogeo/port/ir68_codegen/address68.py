"""Normalisation des extensions d'entiers sur registres d'adresse du MC68000."""
import re

_MASK = re.compile(r'^([ \t]*)and\.l[ \t]+#(?:65535|0x[fF]{4}|\$[fF]{4}),[ \t]*(%a[0-6])[ \t]*$', re.M)
_EXT = re.compile(r'^([ \t]*)ext\.l[ \t]+(%a[0-6])[ \t]*(?=\n[ \t]*cmpi?\.[bwl][ \t])', re.M)


def address_words(source):
    """Travailler sur les instructions LLVM seules, après l'analyse des spills.

    AND.L immédiat n'a pas de forme An. La pile big-endian conserve le
    mot bas sans emprunter de registre vivant. TST.L rétablit N/Z/V/C
    sans toucher X. MOVEA.L dépile sans toucher les indicateurs.
    EXT.L sur An n'est remplacé que si CMP réécrit les indicateurs.
    """
    sites = []

    def zero(m):
        pad, reg = m.groups()
        sites.append(("zext16", reg))
        return "\n".join(pad + line for line in (
            f"move.l {reg},-(%sp)", "clr.w (%sp)",
            "tst.l (%sp)", f"movea.l (%sp)+,{reg}"))

    def signed(m):
        pad, reg = m.groups()
        sites.append(("sext16", reg))
        return f"{pad}movea.w {reg},{reg}"

    return _EXT.sub(signed, _MASK.sub(zero, source)), sites

