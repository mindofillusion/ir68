"""Réparer le choix d'une sentinelle -1 émis par LLVM 19 sur MC68000."""
import re

from bool68 import ENTRY, NAME, VERSION


# La valeur valide est calculée séparément. Le mot long invalide est formé
# par OU avec un masque plein. Le CMP de rustc ne transmet pas C vers X.
_TAIL = re.compile(
    r"(?m)^[ \t]*and\.l[ \t]+#(?P<mask>\d+),[ \t]*(?P<src>%d[0-7])\n"
    r"(?P<indent>[ \t]*)cmpi\.l[ \t]+#1,[ \t]*(?P=src)\n"
    r"[ \t]*subx\.l[ \t]+%d0,[ \t]*%d0\n"
    r"[ \t]*not\.l[ \t]+%d0\n"
    r"(?=[ \t]*or\.l[ \t]+%d[1-7],[ \t]*%d0\n"
    r"(?:[ \t]*movem\.l[ \t]+\(\d+,%sp\),[ \t]*%d[2-7](?:-%d[2-7])?\n)?"
    r"(?:[ \t]*adda\.l[ \t]+#\d+,[ \t]*%sp\n)?[ \t]*rts\n\Z)"
)


def proof(body):
    """Un bloc, une seule sélection, le test de zéro porte sur le masque."""
    if (" asm " in body or body.count(" = select ") != 1 or body.count(" = icmp ") != 1
            or re.search(r"(?m)^(?:\S.*:|  (?:br|switch|invoke|unreachable|indirectbr) )", body)):
        return None
    match = re.search(
        rf"(?m)^  (?P<bits>{NAME}) = and i32 {NAME}, (?P<mask>\d+)\n"
        rf"  (?P<ok>{NAME}) = icmp eq i32 (?P=bits), 0$", body)
    if not match:
        return None
    cond = re.escape(match["ok"])
    if not re.search(rf"(?m)^  (?P<result>{NAME}) = select i1 {cond}, i32 {NAME}, i32 -1\n"
                     r"  ret i32 (?P=result)\n\Z", body):
        return None
    mask = int(match["mask"])
    if 0 < mask <= 0x7fffffff:
        return mask
    return None


def mask_selects(asm, ir):
    """Conserver les autres CMP/SUBX pour le contrôle bloquant de ccr.py."""
    if VERSION not in asm or "subx.l" not in asm:
        return asm, []
    sites = []
    masks = {fn[1]: proof(fn[3]) for fn in ENTRY.finditer(ir) if "select i1 " in fn[3]}

    def fix(m):
        mask = masks.get(m[1])
        block = m[0]
        if mask is None or block.count("subx.l") != 1:
            return block
        tail = _TAIL.search(block)
        if not tail or int(tail["mask"]) != mask:
            return block
        sites.append(dict(function=m[1], mask=mask, register=tail["src"]))
        # SNE affecte un octet. Étendre son signe deux fois avant le OU.
        code = ("tst.l " + tail["src"], "sne %d0", "ext.w %d0", "ext.l %d0")
        return (block[:tail.start("indent")] +
                "".join(tail["indent"] + line + "\n" for line in code) + block[tail.end():])

    return re.sub(r"^([A-Za-z_][\w.$]*):\n.*?(?=^\.Lfunc_end)", fix, asm, flags=re.S | re.M), sites
