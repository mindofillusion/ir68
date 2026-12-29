"""Boucles comptées sur mots, reconnues dans l'IR LLVM vérifié de rustc."""
import os
import re
import subprocess
import tempfile
from pathlib import Path

from lower import Keep, check, operands


def constant(value, ty):
    check(str(value.type) == ty and value.is_constant)
    number = value.get_constant_value()
    check(isinstance(number, int))
    return number


def recurrence(phi, entry, loop, update, ty):
    check(phi.opcode == "phi" and str(phi.type) == ty)
    incoming = dict(zip(phi.incoming_blocks, operands(phi)))
    check(len(operands(phi)) == 2 and incoming.get(loop) == update and entry in incoming)
    check(constant(incoming[entry], ty) == 0)


def buffer(arg, width, count, access=None):
    attrs = set(arg.attributes)
    required = {b"noalias", b"nocapture", b"noundef",
                f"align {width}".encode(), f"dereferenceable({width * count})".encode()}
    if access:
        required.add(access)
    check(attrs == required)


def address(inst, ty, base, index):
    # Le type pointé ne figure plus dans le type LLVM « ptr ».
    check(inst.opcode == "getelementptr" and operands(inst) == [base, index])
    check(f" = getelementptr inbounds {ty}, ptr " in str(inst))


def memory(inst, opcode, args, ty):
    check(inst.opcode == opcode and operands(inst) == args)
    # Les formes atomic et volatile ont un qualificatif avant le type.
    prefix = f"load {ty}, ptr " if opcode == "load" else f"store {ty} "
    check(str(inst).strip().split(" = ", 1)[-1].startswith(prefix))


def recognize(f):
    """Exiger la boucle entière, y compris les deux arêtes et la valeur de retour."""
    kinds = {"void (ptr, i16)": "offset", "i16 (ptr)": "sum",
             "void (ptr, ptr, ptr)": "expand"}
    kind = kinds.get(str(f.global_value_type))
    check(kind is not None)
    blocks = list(f.blocks)
    check(len(blocks) == 3)
    # Convention C ordinaire, résultat u16 étendu par zéro dans D0.
    prefix = "noundef zeroext i16" if kind == "sum" else "void"
    check(re.search(r"^define (?:dso_local )?" + prefix + r" @", str(f), re.M))
    entry = blocks[0]
    start = list(entry.instructions)
    check(start[-1].opcode == "br" and len(operands(start[-1])) == 1)
    for inst in start[:-1]:
        check(inst.opcode == "call" and re.fullmatch(
            r"(?:tail )?call void @llvm\.experimental\.noalias\.scope\.decl\(metadata !\d+\)",
            str(inst).strip()))
    loop, done = blocks[1:]
    if operands(start[-1]) == [done]:
        loop, done = done, loop
    check(operands(start[-1]) == [loop])
    end = list(done.instructions)
    check(len(end) == 1 and end[0].opcode == "ret")
    ops = list(loop.instructions)
    check(len(ops) == (11 if kind == "expand" else 8))
    step, test, branch = ops[-3:]
    check(branch.opcode == "br" and operands(branch) == [test, loop, done])
    check(test.opcode == "icmp" and " = icmp eq i32 " in str(test))
    next_index, limit = operands(test)
    check(next_index == step and step.opcode == "add")
    count = constant(limit, "i32")
    check(1 <= count <= 65536)
    index, stride = operands(step)
    check(constant(stride, "i32") == 1)
    args = list(f.arguments)
    if kind == "sum":
        phi, acc, ptr, value, total = ops[:-3]
        if acc == index:
            phi, acc = acc, phi
        recurrence(acc, entry, loop, total, "i16")
        buffer(args[0], 2, count, b"readonly")
        check(operands(end[0]) == [total])
    else:
        check(not operands(end[0]))
        if kind == "offset":
            phi, ptr, value, total, store = ops[:-3]
            buffer(args[0], 2, count)
            acc = args[1]
            check(set(acc.attributes) == {b"noundef", b"zeroext"})
            memory(store, "store", [total, ptr], "i16")
        else:
            phi, src, byte, extend, lookup, word, dst, store = ops[:-3]
            buffer(args[0], 1, count, b"readonly")
            buffer(args[1], 2, 256, b"readonly")
            buffer(args[2], 2, count, b"writeonly")
            address(src, "i8", args[0], index)
            memory(byte, "load", [src], "i8")
            check(extend.opcode == "zext" and operands(extend) == [byte])
            check(str(extend.type) == "i32")
            address(lookup, "i16", args[1], extend)
            memory(word, "load", [lookup], "i16")
            address(dst, "i16", args[2], index)
            memory(store, "store", [word, dst], "i16")
    check(index == phi)
    recurrence(phi, entry, loop, step, "i32")
    if kind != "expand":
        address(ptr, "i16", args[0], index)
        memory(value, "load", [ptr], "i16")
        check(total.opcode == "add" and " = add i16 " in str(total))
        check(operands(total) in ([value, acc], [acc, value]))
    return kind, count


def kernel(kind, count, dbra):
    """Assembleur et estimation MC68000 en cycles, RTS compris, sans attente."""
    finish = []
    if kind == "expand":
        # D0.w contient encore l'indice doublé au tour suivant. Remettre
        # son octet haut à zéro avant chaque lecture, notamment après 255.
        setup = ["move.l a2,-(sp)", "movea.l 8(sp),a0", "movea.l 12(sp),a1",
                 "movea.l 16(sp),a2"]
        body = ["moveq #0,d0", "move.b (a0)+,d0", "add.w d0,d0",
                "move.w (a1,d0.w),(a2)+"]
        finish = ["movea.l (sp)+,a2"]
        fixed, per = 12 + 3 * 16 + 12, 4 + 8 + 4 + 18
    elif kind == "offset":
        setup = ["movea.l 4(sp),a0", "move.w 10(sp),d0"]
        body = ["add.w d0,(a0)+"]
        fixed, per = 16 + 12, 12
    else:
        check(kind == "sum")
        setup = ["movea.l 4(sp),a0", "moveq #0,d0"]
        body = ["add.w (a0)+,d0"]
        fixed, per = 16 + 4, 8
    # SUBQ.W part de zéro pour 65 536 passages. DBRA part de $ffff.
    initial = (count - int(dbra)) & 0xffff
    if initial <= 127 or initial >= 0xff80:
        setup.append(f"moveq #{initial if initial <= 127 else initial - 65536},d1")
        fixed += 4
    else:
        setup.append("move.w #$%04x,d1" % initial)
        fixed += 8
    tail = ["dbra d1,again"] if dbra else ["subq.w #1,d1", "bne.s again"]
    cycles = fixed + count * (per + (10 if dbra else 14)) + (4 if dbra else -2) + 16
    lines = setup + ["again:"] + body + tail + finish + ["rts"]
    asm = "".join(("" if line.endswith(":") else "    ") + line + "\n" for line in lines)
    return asm, cycles


def specialize_array(obj, f, directory, dbra):
    try:
        kind, count = recognize(f)
        section = ".text." + f.name
        check(section in obj.names)
        idx = obj.names.index(section)
        check(not any(s[1] in (4, 9) and s[7] == idx for s in obj.sh))
        asm, cycles = kernel(kind, count, dbra)
        with tempfile.TemporaryDirectory(dir=directory) as tmp:
            src = Path(tmp) / "array.s"
            src.write_text(asm)
            out = src.with_suffix(".bin")
            subprocess.run([os.environ.get("IR68_VASM", "./vasmm68k_mot"),
                            "-quiet", "-m68000", "-no-opt", "-Fbin", "-o", out, src],
                           check=True)
            block = out.read_bytes()
        before = obj.replace(f.name, block, False)
        return dict(kind="array-" + kind, before=before, after=len(block), asm=asm,
                    elements=count, counter="dbra" if dbra else "subq-bne",
                    estimated_cycles_68000=cycles)
    except Keep:
        return None
