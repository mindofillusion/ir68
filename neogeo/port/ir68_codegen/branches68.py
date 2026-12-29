"""Vérification et relaxation des noyaux locaux IR68, syntaxe Motorola."""
import os
import re
import subprocess
from pathlib import Path

CC = "ra sr hi ls cc cs ne eq vc vs pl mi ge lt gt le".split()
LABEL = r"[A-Za-z_]\w*"
BR = re.compile(rf"b({'|'.join(CC)}|hs|lo)(?:\.([bsw]))?\s+({LABEL})")
DB = re.compile(rf"db(?:ra|f)(?:\.w)?\s+d([0-7]),\s*({LABEL})")


def literal_value(token):
    token = token.lower().replace("$", "0x")
    return int(token, 16 if "x" in token else 10)


def operands(line):
    op, _, args = line.partition(" ")
    name, _, size = op.partition(".")
    first = args.split(",")[0].strip()
    if name == "moveq" and op not in ("moveq", "moveq.l"):
        raise ValueError("MOVEQ écrit les 32 bits de Dn, suffixe .l ou aucun attendu")
    if size == "b" and (name in ("movea", "adda", "suba", "cmpa", "movem")
                        or re.search(r"(?:^|,)\s*(a[0-7]|sp)(?:,|$)", args)):
        raise ValueError("registre d'adresse sur octet")
    if name in ("mulu", "muls", "divu", "divs") and size not in ("", "w"):
        raise ValueError("source multiplicative ou diviseur hors mot")
    for match in re.finditer(r"(?:^|,)\s*([+-]?(?:\$[\da-fA-F]+|\d+))\((a[0-7]|sp|pc)([,)]|$)", args):
        value = literal_value(match[1])
        limit = 128 if match[3] == "," else 32768
        if not -limit <= value < limit:
            raise ValueError(f"déplacement {value} hors de [{-limit}, {limit-1}]")
    if not first.startswith("#"):
        return
    value = literal_value(first[1:])
    if name == "moveq":
        lo, hi = -128, 127
    elif name in ("addq", "subq", "lsl", "lsr", "asl", "asr", "rol", "ror", "roxl", "roxr"):
        lo, hi = 1, 8
    elif name in ("btst", "bchg", "bset", "bclr"):
        lo, hi = 0, 31 if re.fullmatch(r"d[0-7]", args.split(",")[-1].strip()) else 7
    else:
        bits = {"b": 8, "w": 16, "l": 32}.get(size)
        if not bits:
            raise ValueError("taille immédiate absente")
        lo, hi = -(1 << (bits - 1)), (1 << bits) - 1
    if not lo <= value <= hi:
        raise ValueError(f"{value} hors de [{lo}, {hi}]")


def emit(lines, folder):
    asm = "".join(("" if s.endswith(":") else "    ") + s + "\n" for s in lines)
    src = Path(folder) / "kernel.s"
    out = src.with_suffix(".bin")
    src.write_text(asm)
    subprocess.run([os.environ.get("IR68_VASM", "./vasmm68k_mot"), "-quiet",
                    "-m68000", "-no-opt", "-Fbin", "-o", out, src], check=True)
    return out.read_bytes(), asm


def probe(lines, sites, folder):
    # Mesurer les modes d'adressage sans assembler les sauts encore hors portée.
    body, table = [], []
    for i, line in enumerate(lines):
        if i in sites:
            _, target, size = sites[i]
            body.extend([f"ir68site{i}:", f"dcb.b {size},0"])
            table.extend([f"dc.l ir68site{i}", f"dc.l {target}"])
        else:
            body.append(line)
    data, _ = emit(body + table, folder)
    tail = len(data) - 4 * len(table)
    addresses = [int.from_bytes(data[k:k+4], "big") for k in range(tail, len(data), 4)]
    return dict(zip(sites, zip(addresses[::2], addresses[1::2]))), tail


def widen(line):
    # Même largeur logique et mêmes drapeaux uniquement sur registre de données.
    match = re.fullmatch(r"(moveq(?:\.l)?|addq\.[bwl]|subq\.[bwl]) #([^,]+),\s*(d[0-7])", line)
    if not match:
        return line
    op, literal, reg = match.groups()
    value = literal_value(literal)
    if op in ("moveq", "moveq.l"):
        return line if -128 <= value <= 127 else f"move.l #{literal},{reg}"
    if not 1 <= value <= 8:
        return f"{op[:3]}i{op[4:]} #{literal},{reg}"
    return line


def parse(lines, mode):
    labels, sites = set(), {}
    for i, line in enumerate(lines):
        try:
            if not line.endswith(":") and line.split(" ")[0] != line.split(" ")[0].lower():
                raise ValueError("mnémonique IR68 attendu en minuscules")
            if line.endswith(":"):
                label = line[:-1]
                if not re.fullmatch(LABEL, label) or label in labels or label.startswith("ir68site"):
                    raise ValueError("étiquette invalide ou dupliquée")
                labels.add(label)
            elif m := BR.fullmatch(line):
                cond, size, target = m.groups()
                cc = CC.index({"hs": "cc", "lo": "cs"}.get(cond, cond))
                sites[i] = (cc, target, 4 if mode == "strict" and size not in ("b", "s") else 2)
            elif m := DB.fullmatch(line):
                sites[i] = (16 + int(m[1]), m[2], 4)
            else:
                if re.match(r"^(?:db\w+|b(?:" + "|".join(CC + ["hs", "lo"]) + r"))\b", line):
                    raise ValueError("branchement local attendu")
                operands(line)
        except ValueError as exc:
            raise ValueError(f"ligne {i+1}, {line} — {exc}") from exc
    for i, (_, target, _) in sites.items():
        if target not in labels:
            raise ValueError(f"ligne {i+1}, symbole inconnu {target}")
    return sites


def encode(cc, target, size, disp, address):
    if size <= 4:
        if cc >= 16:
            op = f"dbra d{cc-16},{target}"
            opcode = 0x51c8 + cc - 16
        else:
            op = f"b{CC[cc]}.{'s' if size == 2 else 'w'} {target}"
            opcode = 0x6000 + (cc << 8)
        if size == 2:
            return [op], bytes([opcode >> 8, disp & 255])
        return [op], opcode.to_bytes(2, "big") + disp.to_bytes(2, "big", signed=True)
    if address > 0xffffff:
        raise ValueError("destination hors espace 24 bits")
    ops, data = [], b""
    if cc >= 2:
        ops.append(f"b{CC[cc ^ 1]}.s *+8")
        data = bytes([0x60 + (cc ^ 1), 6])
    ops.append(("jsr" if cc == 1 else "jmp") + " $" + format(address, "08x") + ".l")
    data += bytes.fromhex("4eb9" if cc == 1 else "4ef9")
    return ops, data + address.to_bytes(4, "big")


def assemble(code, folder, mode="strict", origin=None):
    """origin=None pour un bloc déplacé après assemblage dans un objet ELF."""
    if mode not in ("strict", "relax"):
        raise ValueError(mode)
    if origin is not None and (origin & 1 or not 0 <= origin <= 0xffffff):
        raise ValueError("origine 68000")
    lines = [" ".join(line.split()) for line in code]
    repairs = []
    if mode == "relax":
        for i, line in enumerate(lines):
            lines[i] = widen(line)
            if lines[i] != line:
                repairs.append(dict(line=i+1, source=line, replacement=lines[i]))
    sites = parse(lines, mode)
    passes = 0
    # Sans alignement ni org, chaque site grandit au plus deux fois.
    while sites:
        passes += 1
        offsets, length = probe(lines, sites, folder)
        changed = False
        for i, (pc, dest) in offsets.items():
            cc, target, size = sites[i]
            disp = dest - pc - 2
            if (pc | dest) & 1:
                raise ValueError("adresse impaire")
            if size == 2 and (disp == 0 or not -128 <= disp <= 127):
                new = 4
            elif size == 4 and not -32768 <= disp <= 32767:
                if origin is None or cc >= 16:
                    raise ValueError(f"ligne {i+1}, {lines[i]} hors portée relative ({disp})")
                new = 6 if cc < 2 else 8
            else:
                continue
            if mode == "strict":
                raise ValueError(f"ligne {i+1}, {lines[i]} déplacement {disp}")
            sites[i] = cc, target, new
            changed = True
        if not changed:
            break

    body, report, checks = [], [], []
    for i, line in enumerate(lines):
        if i not in sites:
            body.append(line)
            continue
        cc, target, size = sites[i]
        pc, dest = offsets[i]
        ops, expected = encode(cc, target, size, dest-pc-2, (origin or 0)+dest)
        body.extend(ops)
        checks.append((pc, expected, i))
        report.append(dict(line=i+1, source=line, offset=pc, target=dest, bytes=size))
    block, asm = emit(body, folder)
    if sites and len(block) != length:
        raise ValueError("implantation instable")
    if origin is not None and origin + len(block) > 0x1000000:
        raise ValueError("bloc hors espace 24 bits")
    for pc, expected, i in checks:
        if block[pc:pc+len(expected)] != expected:
            raise ValueError(f"encodage inattendu ligne {i+1}")
    return block, asm, dict(mode=mode, passes=passes, sites=report, operands=repairs)
