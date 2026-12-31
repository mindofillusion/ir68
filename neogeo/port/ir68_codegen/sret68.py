"""Appels Rust interbibliothèques avec résultat indirect sur le MC68000."""
from collections import Counter, defaultdict
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile

from bool68 import VERSION
from object51 import Object


NAME = r"[\w.$]+"
RUST = r"_ZN[\w.$]+17h[0-9a-f]{16}E"
SRET = r"\(ptr [^,\n]*?\bsret\(\[(\d+) x i8\]\)"
LOCAL = re.compile(r"^define dso_local void @(" + RUST + ")" + SRET, re.M)
EXTERNAL = re.compile(r"^declare dso_local void @(" + RUST + ")" + SRET, re.M)
FUNCTION = re.compile(r"^define [^\n@]*@(" + NAME + r")\([^\n]*\n(.*?)^}", re.M | re.S)
CALL = re.compile(r"^  (?:tail )?call void @(" + RUST + ")" + SRET, re.M)
JSR = re.compile(r"^[ \t]*jsr[ \t]+(" + RUST + r")[ \t]*$", re.M)
BODY = re.compile(r"^(" + NAME + r"):\n(.*?)^\.Lfunc_end\d+:", re.M | re.S)
POP = re.compile(r"moveal %sp@,(%a[01])\naddal #4,%sp\nmovel \1,%sp@\nrts")
END = re.compile(r"move\.l \(%sp\), (%a[01])\nadda\.l #4, %sp\nmove\.l \1, \(%sp\)\nrts")


def pops_hidden(code):
    """Chaque RTS déplace l'adresse de retour d'un long. Exclure les sorties indirectes."""
    if not code or code[0][0] != 0 or len({pc for pc, _ in code}) != len(code):
        return False
    targets = set()
    for pc, op in code:
        if re.match(r"(?:jmp|rtd|rtr|rte|bra\w* .*@|\.|.*\(bad\))", op):
            return False
        jump = re.fullmatch(r"(?:b\w+ |db\w+ %d\d,)([0-9a-f]+)(?: <.*>)?", op)
        if jump:
            targets.add(int(jump[1], 16))
    if not targets.issubset({pc for pc, op in code}):
        return False
    found = False
    for i, (pc, op) in enumerate(code):
        if op == "rts":
            if i < 3 or not POP.fullmatch("\n".join(ins for _, ins in code[i-3:i+1])):
                return False
            if [pc-at for at, _ in code[i-3:i]] != [10, 8, 2]:
                return False
            if targets.intersection(at for at, _ in code[i-2:i+1]):
                return False
            found = True
    return found


def evidence(libraries, wanted, folder, local=None):
    """Lire les définitions de l'édition de liens, y compris les alias à l'offset zéro."""
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    dump = os.environ.get("IR68_OBJDUMP", "m68k-linux-gnu-objdump")
    env = dict(os.environ, LC_ALL="C")
    answers = defaultdict(list)
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        path = Path(temp) / "unit.o"
        # L'objet local provient de la même invocation de rustc que l'IR.
        # Les preuves sur ses symboles sont identiques à celles d'une rlib.
        for lib in [*libraries, *([local] if local is not None else [])]:
            archive = lib.resolve(strict=True)
            if lib is local:
                members = (archive.read_bytes(),)
            else:
                entries = subprocess.check_output([ar, "t", archive], env=env, text=True).splitlines()
                names = [name for name in entries if name.endswith(".o")]
                if not names or len(set(names)) != len(names):
                    raise ValueError(f"{lib.name} sans objet ou avec des membres homonymes")
                if not all(re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9._-]*\.o", name) for name in names):
                    raise ValueError(f"Membre non pris en charge dans {lib.name}")
                members = (subprocess.check_output([ar, "p", archive, name], env=env) for name in names)
            for data in members:
                obj = Object(data)
                matches = [sym for table in obj.syms.values() for sym in table
                           if sym[0] in wanted and sym[1]]
                if not matches:
                    continue
                kit = any(VERSION.encode() in obj.contents(i) for i, n in enumerate(obj.names)
                          if n == ".comment")
                path.write_bytes(data)
                lines = subprocess.check_output(
                    [dump, "-d", "-z", "--no-show-raw-insn", "-m", "m68k:68000", path],
                    text=True, env=env).splitlines()
                sections = defaultdict(list)
                current = None
                for line in lines:
                    title = re.fullmatch(r"Disassembly of section (.+):", line)
                    if title:
                        current = title[1]
                    row = re.fullmatch(r"\s*([0-9a-f]+):\s+(.+)", line)
                    if current and row:
                        sections[current].append((int(row[1], 16), row[2].strip()))
                for symbol, ix, start, length, kind, _ in matches:
                    valid = (kit and start == 0 and kind == 2 and ix < len(obj.sh)
                             and obj.sh[ix][1:3] == (1, 6) and length == obj.sh[ix][5]
                             and obj.names.count(obj.names[ix]) == 1
                             and pops_hidden(sections[obj.names[ix]]))
                    answers[symbol].append(lib.name if valid else None)
    return {name: refs[0] for name, refs in answers.items() if len(refs) == 1 and refs[0]}


def fixed_frame(body):
    """Le bloc d'arguments sortants fait partie du cadre fixe de l'appelant."""
    lines = [" ".join(line.split()) for line in body.splitlines() if line.strip()]
    if not lines:
        return False
    frame = re.fullmatch(r"suba\.l #(\d+), %sp", lines[0])
    if not frame or int(frame[1]) < 4 or int(frame[1]) % 2:
        return False
    # Le résultat de l'appelant peut lui-même être indirect.
    exits = [i for i, op in enumerate(lines) if op == "rts"]
    if len(exits) != 1:
        return False
    i = exits[0]
    pop = i >= 3 and END.fullmatch("\n".join(lines[i-3:i+1]))
    end = i - (4 if pop else 1)
    if end <= 0 or lines[end] != f"adda.l #{frame[1]}, %sp":
        return False
    for j, op in enumerate(lines):
        if j == 0 or end <= j <= i:
            continue
        if (re.search(r"(?:,\s*|[-/])%sp$", op) or "%a7" in op or "-(%sp)" in op or "(%sp)+" in op
                or re.match(r"link|unlk|pea|rte|rtd|rtr|jmp|\.cfi|#APP", op)):
            return False
    return True


def argument(prefix):
    """Le dernier bloc doit écrire le pointeur à la base de la pile sortante."""
    for line in reversed(prefix.splitlines()):
        line = line.strip()
        if line.endswith(":") or re.match(r"(?:j|b|db|rts)", line):
            break
        if re.search(r",\s*\(%sp\)$", line):
            return bool(re.fullmatch(r"move\.l\s+%[ad][0-6],\s*\(%sp\)", line))
    return False


def restore(asm, ir, libraries, folder, local=None):
    """Insérer SUBQ.L #4,SP avant la première instruction suivant chaque JSR attesté."""
    if VERSION not in asm or 'target triple = "m68k-unknown-linux-gnu"' not in ir:
        raise ValueError("Le contrôle des retours exige rustc 1.85.1 pour m68k")
    ir = re.sub(r'@"(' + NAME + r')"\(', r'@\1(', ir)
    declared = dict(EXTERNAL.findall(ir))
    if local is not None:
        declared.update(LOCAL.findall(ir))
    expected = {}
    for caller, body in FUNCTION.findall(ir):
        if " asm " not in body:
            expected[caller] = Counter(name for name, size in CALL.findall(body)
                                       if size == declared.get(name))
    proof = evidence(libraries, declared, folder, local)
    actions, skipped, edits = [], [], []
    for fn in BODY.finditer(asm):
        caller, body = fn.groups()
        counts = Counter(JSR.findall(body))
        for site in JSR.finditer(body):
            symbol = site[1]
            if symbol not in declared:
                continue
            at = fn.start(2) + site.end()
            item = dict(function=caller, callee=symbol, bytes=int(declared[symbol]),
                        line=asm.count("\n", 0, at)+1)
            if symbol not in proof:
                skipped.append(dict(**item, reason="callee"))
            elif counts[symbol] != expected.get(caller, {}).get(symbol, 0):
                skipped.append(dict(**item, reason="calls"))
            elif not fixed_frame(body) or not argument(body[:site.start()]):
                skipped.append(dict(**item, reason="frame"))
            else:
                actions.append(dict(**item, library=proof[symbol], stack_bytes=4))
                edits.append(at)
    for at in reversed(edits):
        asm = asm[:at] + "\n\tsubq.l\t#4, %sp" + asm[at:]
    return asm, dict(restored=actions, skipped=skipped)


def verify_object(obj, actions):
    """Retrouver chaque JSR absolu relogé et son SUBQ dans l'objet après toutes les passes."""
    expected = Counter((item["function"], item["callee"]) for item in actions)
    seen = Counter()
    for i, section in enumerate(obj.sh):
        if section[1] != 4:
            continue
        ix = section[7]
        label = obj.names[ix]
        if not label.startswith(".text.") or not (obj.sh[ix][2] & 4):
            continue
        code = obj.contents(ix)
        symbols = obj.syms[section[6]]
        for at, info, add in struct.iter_unpack(">IIi", obj.contents(i)):
            pair = (label[6:], symbols[info >> 8][0])
            if pair not in expected or info & 255 != 1 or add or at < 2:
                continue
            if at % 2 or code[at-2:at] != b"\x4e\xb9":
                continue
            if code[at+4:at+6] != b"\x59\x8f":
                raise ValueError(f"Restauration de pile absente après {pair} à {at-2:#x}")
            seen[pair] += 1
    if seen != expected:
        raise ValueError(f"Écart entre les retours annoncés et l'objet MC68000, attendu {expected}, obtenu {seen}")
