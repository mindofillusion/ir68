"""Copie expérimentale des deux rlib de rendu du kit MC68000, après rustc."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile

from audit68 import audit, functions, findings, BRANCH
from object51 import Object


def require(ok, message):
    if not ok:
        raise ValueError(message)


def word(x):
    return struct.pack(">H", x)


def frame(code, parts, slots):
    """Réserver quatre octets privés par sauvegarde étroite de LLVM."""
    if not slots:
        return 0
    size = int(code[0][2].split(",")[0][1:])
    require(code[0] == (0, "subal", f"#{size},%sp"), "Prologue")
    delta = 4*len(slots)
    require(max(slots) < size-2 and size+delta < 32768, "Taille du cadre")
    moved = {k: size+i*4 for i, k in enumerate(sorted(slots))}
    exits = 0
    for pc, op, args in code:
        raw = parts[pc]
        if args.endswith(",%sp"):
            if op == "addal" and args == "#4,%sp" and exits:
                continue  # dépilage du résultat indirect après l'épilogue
            require(op in ("subal", "addal") and args == f"#{size},%sp"
                    and raw[2:] == struct.pack(">I", size), "Pile dynamique")
            exits += op == "addal"
            parts[pc] = raw[:2] + struct.pack(">I", size+delta)
            continue
        require("%sp@+" not in args and "%sp@-" not in args, "Pile variable")
        if op == "moveml" and "%sp@(" in args:
            require(len(raw) == 6 and raw[:2] in (b"\x48\xef", b"\x4c\xef"), "MOVEM")
            mask, start = struct.unpack(">HH", raw[2:])
            regs = [1 << i for i in range(16) if mask >> i & 1]
            offsets = [start+4*i for i in range(len(regs))]
            require(offsets[-1] < size, "MOVEM hors cadre")
            if any(k in moved for k in offsets):
                parts[pc] = b"".join(raw[:2]+word(reg)+word(moved.get(k, k))
                                     for reg, k in zip(regs, offsets))
            continue
        # Les accès locaux gardent leur position, y compris les octets
        # réutilisés après la dernière lecture MOVEM. Décaler les arguments.
        for off in re.findall(r"%sp@\((\d+)\)", args):
            k = int(off)
            if k >= size:
                hits = [j for j in range(2, len(raw), 2) if raw[j:j+2] == word(k)]
                require(len(hits) == 1 and k+delta < 32768, "Déplacement ambigu")
                j, = hits
                raw = raw[:j]+word(k+delta)+raw[j+2:]
        parts[pc] = raw
    require(exits, "Épilogue")
    return delta


def rewrite(code, data, sites):
    """Élargir les sauts locaux et dupliquer les copies après la décision."""
    pcs = [pc for pc, _, _ in code]
    require(pcs[0] == 0 and pcs == sorted(set(pcs)), "Désassemblage incomplet")
    parts = {pc: data[pc:end] for pc, end in zip(pcs, pcs[1:]+[len(data)])}
    slots = {min(s["offsets"]) for s in sites if "offsets" in s}
    # Un local emprunté (LEA) ou écrit par MOVE peut aussi commencer
    # au milieu d'une sauvegarde. Étendre l'analyse au cadre entier.
    locals_at = {int(k) for _, op, args in code if op != "moveml"
                 for k in re.findall(r"%sp@\((\d+)\)", args)}
    for _, op, args in code:
        save = re.fullmatch(r"%[ad]\d,%sp@\((\d+)\)", args)
        if op == "moveml" and save and int(save[1])+2 in locals_at:
            slots.add(int(save[1]))
    delta = frame(code, parts, slots)
    first = {s["pc"]: pcs[pcs.index(s["producer"])+1] for s in sites if "producer" in s}
    jumps, offsets, copied = [], {}, set()
    out = bytearray()
    for pc, op, args in code:
        offsets[pc] = len(out)
        raw = parts[pc]
        if BRANCH.fullmatch(op) or op in ("bras", "braw"):
            dst = int(args.split()[0], 16)
            require(len(raw) in (2, 4) and raw[0] >> 4 == 6 and dst in parts, "Saut local")
            if pc in first:
                start = offsets[first[pc]]
                copies = out[start:]
                require(0 < len(copies) <= 120, "Taille des copies")
                copied.update(k for k in pcs if first[pc] <= k <= pc)
                # Bcc.s vers la deuxième copie. Sur le premier chemin,
                # BRA.s passe la deuxième copie et son BRA.w de destination.
                out[start:] = bytes([raw[0], len(copies)+2])+copies
                out.extend(bytes([0x60, len(copies)+4])+copies)
                raw = b"\x60"
            jumps.append((len(out), dst))
            out.extend(bytes([raw[0], 0, 0, 0]))
        else:
            require(not op.startswith(("db", "bsr")) and "%pc@" not in args, "PC relatif")
            out.extend(raw)
    for pos, dst in jumps:
        require(dst not in copied, "Saut dans une copie")
        struct.pack_into(">h", out, pos+2, offsets[dst]-pos-2)
    return bytes(out), offsets, copied, delta


def install(obj, symbol, code, sites):
    """Ajouter le corps en fin d'ELF, conserver les indices et les symboles."""
    ix = obj.names.index(".text."+symbol)
    header = obj.sh[ix]
    require(header[1:3] == (1, 6) and header[8] in (1, 2, 4), "Section")
    (table, symbols), = obj.syms.items()
    defined, = [e for e in symbols if e[1] == ix and e[4] != 3]
    require(defined[:5] == (symbol, ix, 0, header[5], 2), "Symbole intérieur")
    block, offsets, copied, delta = rewrite(code, bytes(obj.contents(ix)), sites)
    pcs = sorted(offsets)
    ends = dict(zip(pcs, pcs[1:]+[header[5]]))
    for j, section in enumerate(obj.sh):
        require(section[1] != 9, "Relocation REL")
        if section[1] != 4:
            continue
        require(section[6] == table, "Table de symboles")
        for i, (pos, info, add) in enumerate(struct.iter_unpack(">IIi", obj.contents(j))):
            if symbols[info >> 8][1] == ix and add:
                require(info & 255 == 1 and obj.names[section[7]] == ".rodata."+symbol
                        and add in offsets and add not in copied, "Adresse intérieure")
                struct.pack_into(">i", obj.raw, section[4]+12*i+8, offsets[add])
            if section[7] == ix:
                pc = max(k for k in pcs if k <= pos)
                require(pc not in copied and info & 255 == 1 and pos+4 <= ends[pc], "Relocation")
                new = offsets[pc]+pos-pc
                require(block[new:new+4] == obj.contents(ix)[pos:pos+4], "Champ déplacé")
                struct.pack_into(">I", obj.raw, section[4]+12*i, new)
    obj.raw.extend(bytes(-len(obj.raw) % 4))
    struct.pack_into(">II", obj.raw, obj.base+40*ix+16, len(obj.raw), len(block))
    struct.pack_into(">I", obj.raw, defined[-1]+8, len(block))
    obj.raw.extend(block)
    return len(block)-header[5], delta


KNOWN = {
    "libir68_2d.rlib": {
        "d125d1d7f7ac658be7aa7e02367224280e72106821048c2f56b68343b038df14",
        # Même code avec les chemins de core normalisés par metadata.sh (R31).
        "6b1f035099dcf089900dd8936598e6b984cd588759e26e0604a24412fca27c71",
    },
    "libir68_3d.rlib": {
        "8ee4f45b1576d893bcc6abfc3799215f7fe1c297c35a0ba44e460e10f4047a94",
    },
}


def guard(lib, dest):
    """N'accepter que les deux objets exacts validés sur le kit de référence."""
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    dump = os.environ.get("IR68_OBJDUMP", "m68k-linux-gnu-objdump")
    require(lib.name in KNOWN and not dest.exists(), "Source ou destination")
    names = subprocess.check_output([ar, "t", lib], text=True).splitlines()
    name, = [n for n in names if n.endswith(".o")]
    require(re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_.-]*", name), "Nom du membre")
    data = subprocess.check_output([ar, "p", lib, name])
    digest = hashlib.sha256(data).hexdigest()
    require(digest in KNOWN[lib.name], f"Objet hors profil {digest}")
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        path = Path(tmp)/name
        path.write_bytes(data)
        obj = Object(data)
        dis = subprocess.check_output([dump, "-d", "-z", "--no-show-raw-insn",
                                       "-m", "m68k:68000", path], text=True,
                                      env=dict(os.environ, LC_ALL="C"))
        growth = stack = count = 0
        for symbol, code in functions(dis):
            sites = list(findings(code))
            if sites:
                try:
                    extra, frame_delta = install(obj, symbol, code, sites)
                except ValueError as exc:
                    raise ValueError(f"{symbol} — {exc}") from exc
                growth += extra
                stack = max(stack, frame_delta)
                count += len(sites)
        path.write_bytes(obj.raw)
        out = Path(tmp)/lib.name
        shutil.copyfile(lib, out)
        subprocess.run([ar, "rsD", out, path], check=True)
        after = audit(out, tmp)
        require(not after["findings"], f"Résidus {after['findings'][:2]}")
        os.link(out, dest)
        print(lib.name, count, "signaux traités,", growth, "octets de code en plus,",
              stack, "octets supplémentaires au plus par cadre")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True, help="Nouveau dossier")
    parser.add_argument("libs", nargs="+", type=Path)
    args = parser.parse_args()
    require(not args.out.exists(), "Le dossier de sortie doit être nouveau")
    with tempfile.TemporaryDirectory(dir=args.out.parent) as tmp:
        staged = Path(tmp)/"rlib"
        staged.mkdir()
        for lib in args.libs:
            guard(lib, staged/lib.name)
        staged.rename(args.out)
