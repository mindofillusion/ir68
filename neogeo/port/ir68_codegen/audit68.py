"""Repérer les indicateurs écrasés et les sauvegardes superposées dans les rlib."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


LABEL = re.compile(r"^[0-9a-f]+ <(.+)>:$")
LINE = re.compile(r"^\s*([0-9a-f]+):\s+(\S+)(?:\s+(.*))?$")
BRANCH = re.compile(r"b(hi|ls|cc|cs|ne|eq|vc|vs|pl|mi|ge|lt|gt|le|hs|lo)[sw]?")
PRODUCER = re.compile(r"(?:cmpi?|subi?)[bwl]|btst")
COPY = re.compile(r"move[bwlq]")
NEUTRAL = re.compile(r"movea[wl]|movem[wl]|lea")
SAVE = re.compile(r"%[ad][0-7](?:[-/]%(?:[ad][0-7]|fp))*,%sp@\((\d+)\)")


def functions(text):
    """Lire le désassemblage GNU sans octets. Ne pas franchir un symbole."""
    symbol, code = None, []
    for line in text.splitlines():
        label = LABEL.fullmatch(line)
        if label or line.startswith("Disassembly of section"):
            if symbol and code:
                yield symbol, code
            symbol, code = (label[1] if label else None), []
        elif symbol:
            row = LINE.fullmatch(line)
            if row:
                code.append((int(row[1], 16), row[2], row[3] or ""))
            elif line.strip():
                # Un trou dans le désassemblage coupe les chaînes d'instructions.
                if code:
                    yield symbol, code
                code = []
    if symbol and code:
        yield symbol, code


def findings(code):
    """Signaux de revue, sans supposer la vivacité d'un registre de pile."""
    targets = set()
    for _, op, args in code:
        if BRANCH.fullmatch(op) or re.fullmatch(r"bra[sw]?|db\w+", op):
            addr = args.rsplit(",", 1)[-1].split()
            if addr and re.fullmatch("[0-9a-f]+", addr[0]):
                targets.add(int(addr[0], 16))
    source = None
    move = None
    saved = {}
    for pc, op, args in code:
        if pc in targets:
            source = move = None
        if op == "moveml":
            slot = SAVE.fullmatch(args)
            if slot:
                offset = int(slot[1])
                for other in (offset-2, offset+2):
                    if other in saved:
                        yield dict(kind="movem_overlap", pc=pc, prior=saved[other],
                                   offsets=[other, offset])
                saved[offset] = pc
        if op in ("addal", "subal", "addql", "subql", "lea", "moveal") and args.endswith(",%sp"):
            saved.clear()
        if PRODUCER.fullmatch(op):
            source, move = (pc, op), None
        elif COPY.fullmatch(op):
            move = pc
        elif not NEUTRAL.fullmatch(op):
            branch = BRANCH.fullmatch(op)
            if source and move is not None and branch:
                cc = branch[1]
                # MOVE réécrit N et Z et efface C et V. MOVEA et MOVEM
                # préservent ces indicateurs, y compris sur une copie de pile.
                kind = "flags_replaced"
                if cc in ("cs", "cc", "lo", "hs", "vs", "vc"):
                    kind = "constant_branch"
                yield dict(kind=kind, pc=pc, producer=source[0], op=source[1],
                           move=move, condition=cc)
            source = move = None


def audit(lib, directory):
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    dump = os.environ.get("IR68_OBJDUMP", "m68k-linux-gnu-objdump")
    path = lib.resolve(strict=True)
    env = dict(os.environ, LC_ALL="C")
    members = subprocess.check_output([ar, "t", path], env=env, text=True).splitlines()
    names = [name for name in members if name.endswith(".o")]
    if not names or len(set(names)) != len(names):
        raise ValueError(f"{lib.name} sans objet ou avec des membres homonymes")
    result = dict(library=lib.name, members=len(names), symbols=0, findings=[])
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        obj = Path(tmp) / "unit.o"
        for name in names:
            if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9._-]*\.o", name):
                raise ValueError(f"Membre non pris en charge dans {lib.name}")
            data = subprocess.check_output([ar, "p", path, name], env=env)
            if data[:6] != b"\x7fELF\x01\x02" or data[16:20] != b"\x00\x01\x00\x04":
                raise ValueError(f"{name} doit être un objet ELF32 MC68000 gros-boutiste")
            obj.write_bytes(data)
            text = subprocess.check_output(
                [dump, "-d", "-z", "--no-show-raw-insn", "-m", "m68k:68000", obj],
                env=env, text=True)
            for symbol, code in functions(text):
                result["symbols"] += 1
                for item in findings(code):
                    result["findings"].append(dict(member=name, symbol=symbol, **item))
    if not result["symbols"]:
        raise ValueError(f"Aucun symbole désassemblé dans {lib.name}")
    return result


def report(libs, target):
    results = [audit(lib, target.parent) for lib in libs]
    target.write_text(json.dumps(results, indent=2) + "\n")
    for item in results:
        print(item["library"], item["symbols"], "symboles,", len(item["findings"]), "points à examiner")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("libs", nargs="+", type=Path)
    args = parser.parse_args()
    if args.out.suffix != ".json":
        parser.error("Le rapport doit avoir l'extension .json")
    report(args.libs, args.out)
