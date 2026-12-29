"""Émission GNU as des lectures de plans UV64, sans adresse imposée."""


def sample(reflected: bool, depth: bool) -> str:
    """D3=0x3f3f, D4=origine, A3=UV, A4=indices, A1=texture, A0=sortie.

    A5 et A2 avancent uniquement en présence de profondeur. D0 sert de
    temporaire pour le reflet, D1 et les codes de condition sont écrasés.
    """
    lines = ["move.w (%a3)+,%d1"]
    if reflected:
        lines.extend(["move.w %d1,%d0", "lsr.w #6,%d0", "and.w #0x0303,%d0"])
    lines.append("and.w %d3,%d1")
    if reflected:
        lines.append("add.w %d0,%d1")
    lines.extend(["add.w %d4,%d1", "and.w %d3,%d1", "add.w %d1,%d1",
                  "move.w (%a4,%d1.w),%d1", "move.b (%a1,%d1.w),(%a0)+"])
    if depth:
        lines.append("move.b (%a5)+,(%a2)+")
    return "".join(" " + line + "\n" for line in lines)


def macros() -> str:
    origin = """ .macro ir68_uv64_origin
 neg.w %d0
 and.w #63,%d0
 lsl.w #8,%d0
 and.w #63,%d1
 or.w %d1,%d0
 .endm
"""
    return origin + "".join(
        f" .macro ir68_uv64_{int(mirror)}{int(depth)}\n"
        + sample(mirror, depth) + " .endm\n"
        for mirror in (False, True) for depth in (False, True)
    )
