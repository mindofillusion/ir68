"""Réductions locales après les protections CCR et pile du profil IR68."""
from collections import Counter
import re
import struct
import subprocess

from lower import Keep, check
from object51 import Object


_SECTION = re.compile(r'\s*\.section\s+"?(\.text\.[\w.$]+)"?,"ax",@progbits')
_STACK = re.compile(r'(adda|suba)\.l\s+#(-?\d+),\s*%sp')
_TEST = re.compile(r'cmpi\.([bwl])\s+#0,\s*(%d[0-7])')
_LOGIC = re.compile(r'(?:move|and|or|eor|andi|ori|eori)\.([bwl])\s+[^;|:\n]+,\s*(%d[0-7])')
_COPY = re.compile(r'move\.([bwl])\s+(%[ad][0-7]|\(-?\d+,%sp\)|\(%sp\)),\s*(%d[0-7])')
_MASK = re.compile(r'and\.l\s+#(255|65535),\s*(%d[0-7])')


def stack(op, value):
    """ADDA.L et SUBA.L sur SP ne modifient aucun indicateur."""
    delta = value if op == "adda" else -value
    if 1 <= abs(delta) <= 8:
        mnemonic = "addq" if delta > 0 else "subq"
        return f"{mnemonic}.l #{abs(delta)},%sp"
    if -32768 <= delta <= 32767 and delta:
        return f"lea ({delta},%sp),%sp"
    return None


def zero_extend(copy, mask):
    """Conserver la largeur de tous les accès mémoire et les cinq bits du CCR."""
    width, source, reg = copy.groups()
    required = "w" if mask[1] == "65535" else "b"
    if reg != mask[2] or source == reg:
        return None
    if width != required:
        # Seule une copie de registre peut être rétrécie.
        if width != "l" or not source.startswith("%"):
            return None
    if required == "b" and source.startswith("%a"):
        return None
    # MOVE.W/B ne donne pas le N du résultat long étendu par zéro.
    return ["moveq #0," + reg, f"move.{required} {source},{reg}", "tst.l " + reg]


def rewrite(source, excluded=()):
    """Ne pas franchir d'étiquette, directive ou commentaire pour une paire."""
    lines = source.splitlines(keepends=True)
    stats = Counter()
    active = False
    for i, raw in enumerate(lines):
        line = raw.strip()
        if line.startswith(".section"):
            section = _SECTION.fullmatch(line)
            active = bool(section and section[1] not in excluded)
            continue
        if not active:
            continue
        if line.startswith((".Lfunc_end", ".size", ".data", ".text", ".pushsection",
                            ".popsection", ".previous", ".subsection")):
            active = False
            continue
        pad = raw[:len(raw)-len(raw.lstrip())]
        adjust = _STACK.fullmatch(line)
        test = _TEST.fullmatch(line)
        mask = _MASK.fullmatch(line)
        if adjust:
            op = stack(adjust[1], int(adjust[2]))
            if op:
                lines[i] = pad + op + "\n"
                stats["stack"] += 1
        elif test:
            # CMP Dn - 0 et TST ont les mêmes N, Z, V, C et laissent X intact.
            # Un MOVE ou une opération logique de même largeur vient parfois
            # de produire exactement ces indicateurs pour ce registre.
            previous = _LOGIC.fullmatch(lines[i-1].strip())
            if (previous and previous.groups() == test.groups()
                    and not re.search(r"%(?:sr|ccr)\b", previous[0], re.I)):
                lines[i] = "\n"
                stats["reuse_flags"] += 1
            else:
                lines[i] = pad + f"tst.{test[1]} {test[2]}\n"
                stats["test_zero"] += 1
        elif mask:
            copy = _COPY.fullmatch(lines[i-1].strip())
            ops = zero_extend(copy, mask) if copy else None
            if ops:
                lines[i-1] = "".join(pad + op + "\n" for op in ops[:2])
                lines[i] = pad + ops[2] + "\n"
                stats["zero_extend"] += 1
    return "".join(lines), dict(stats)


def relocations(obj, index, changed):
    s = obj.sh[index]
    for offset, info, add in struct.iter_unpack(">IIi", obj.contents(index)):
        sym = obj.syms[s[6]][info >> 8]
        if sym[1] in changed:
            # Une adresse intérieure ne peut pas suivre une réduction du code.
            check(sym[2] == 0 and add == 0 and info & 255 in (1, 5))
        check(offset < obj.sh[s[7]][5])
        yield (None if s[7] in changed else offset, info, add)


def audit(old, new):
    """Refuser toute croissance, modification de données ou de cible ELF."""
    check(old.names == new.names)
    changed = set()
    before = after = 0
    for i, (a, b) in enumerate(zip(old.sh, new.sh)):
        check(a[1:4] == b[1:4] and a[6:] == b[6:])
        if a[1:3] == (1, 6):
            before += a[5]
            after += b[5]
            if old.contents(i) != new.contents(i):
                check(old.names[i].startswith(".text.") and 0 < b[5] < a[5])
                changed.add(i)
        elif a[1] not in (2, 4, 8):
            check(old.contents(i) == new.contents(i))
        else:
            check(a[5] == b[5])
    check(after < before and old.syms.keys() == new.syms.keys())
    for i in old.syms:
        for a, b in zip(old.syms[i], new.syms[i]):
            check(a[:3] == b[:3] and a[4] == b[4])
            ix = a[1]
            if ix in changed and a[4] == 2:
                check(a[2] == 0 and a[3] == old.sh[ix][5] and b[3] == new.sh[ix][5])
            else:
                check(a[3] == b[3] and (ix not in changed or a[2] == 0))
    for i, section in enumerate(old.sh):
        if section[1] == 4:
            check(list(relocations(old, i, changed)) == list(relocations(new, i, changed)))
        check(section[1] != 9)
    return dict(before=before, after=after, sections=len(changed))


def compact(asm, original, baseline, directory, guard, ir):
    """Essayer le second assemblage, conserver la sortie protégée en cas d'écart."""
    from batch114t import PRE, END
    from flags68 import assemble_prepared
    if re.search(r'\b(?:module|call|invoke|callbr)\b[^\n]*\basm\b', ir):
        return asm, baseline, dict(status="inline-asm")
    if re.search(r'(?m)^\s*[#;|]+\s*(?:NO_?)?APP\b|%pc\b|\.LJTI', asm):
        return asm, baseline, dict(status="unsupported")
    # Le noyau vérifié de batch114t est réinjecté par assemble_prepared.
    obj = Object(original)
    excluded = {obj.names[i] for i, s in enumerate(obj.sh)
                if s[1:3] == (1, 6) and s[5] == 230 and obj.contents(i).startswith(PRE)
                and obj.contents(i).endswith(END)}
    candidate, counts = rewrite(asm, excluded)
    if not counts:
        return asm, baseline, dict(status="unchanged")
    try:
        guard(candidate)
        binary = assemble_prepared(candidate, original, directory)
        sizes = audit(Object(baseline), Object(binary))
    except (Keep, ValueError, subprocess.CalledProcessError) as error:
        return asm, baseline, dict(status="retained", reason=type(error).__name__)
    return candidate, binary, dict(status="applied", rules=counts, **sizes)
