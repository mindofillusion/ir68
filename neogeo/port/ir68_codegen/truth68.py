"""Conversions numériques des comparaisons de mots, rustc 1.85.1 pour MC68000."""
import re

import llvmlite.binding as llvm
from bool68 import VERSION


FUNCTION = re.compile(r"^([A-Za-z_][\w.$]*):\n(.*?)(?=^\.Lfunc_end\d+:)", re.M | re.S)
CC = {"eq": "eq", "ne": "ne", "ult": "cs", "uge": "cc", "ule": "ls", "ugt": "hi",
      "slt": "lt", "sle": "le", "sgt": "gt", "sge": "ge"}


def literal(value):
    if value.is_constant and value.value_kind == llvm.ValueKind.constant_int:
        return value.get_constant_value()


def expected(f):
    """Construire la séquence complète permise à partir du graphe SSA."""
    args = list(f.arguments)
    if len(args) not in (2, 3) or any(str(a.type) != "i16" for a in args[:2]):
        return
    blocks = list(f.blocks)
    if len(blocks) != 1:
        return
    ops = list(blocks[0].instructions)
    masked = ops[0].opcode == "and"
    if masked:
        mask = ops.pop(0)
        if set(mask.operands) != set(args[:2]):
            return
    if len(ops) not in (3, 5) or ops[0].opcode != "icmp" or ops[-1].opcode != "ret":
        return
    cmp, number = ops[:2]
    pred = re.search(r"\bicmp (\w+) i16 ", str(cmp))
    if not pred or pred[1] not in CC or list(ops[-1].operands) != [ops[-2]]:
        return
    code = ["move.w (6,%sp), %d0"]
    left, right = cmp.operands
    if masked:
        if left != mask or literal(right) != 0 or pred[1] not in ("eq", "ne"):
            return
        code += ["move.w (10,%sp), %d1", "and.w %d0, %d1", "cmpi.w #0, %d1"]
    else:
        if [left, right] != args[:2]:
            return
        code.append("sub.w (10,%sp), %d0")
    code.append("s" + CC[pred[1]] + " %d0")
    site = len(code)
    code.append("and.l #255, %d0")

    inputs = list(number.operands)
    if not inputs or inputs[0] != cmp or str(number.type) not in ("i8", "i16", "i32"):
        return
    value = 1
    if len(ops) == 5:
        gep, read = ops[2:4]
        if (number.opcode != "zext" or str(number.type) != "i32" or len(args) != 3
                or str(args[2].type) != "ptr" or gep.opcode != "getelementptr"
                or list(gep.operands) != [args[2], number]
                or "getelementptr inbounds i16, ptr " not in str(gep)
                or read.opcode != "load" or list(read.operands) != [gep]
                or not re.search(r"= load i16, ptr [^,]+, align 2(?:,|$)", str(read))):
            return
        kind = "index_word"
        code += ["lsl.l #1, %d0", "move.l (12,%sp), %a0", "move.w (0,%a0,%d0), %d0",
                 "and.l #65535, %d0"]
    elif len(args) != 2:
        return
    elif number.opcode == "select":
        value = literal(inputs[1])
        if not value or value & (value - 1) or value > 256 or literal(inputs[2]) != 0:
            return
        kind = "select_bit"
        if value > 1:
            code.append(f"lsl.l #{value.bit_length()-1}, %d0")
    elif number.opcode == "zext":
        kind = "zext"
    else:
        return
    return code + ["rts"], site, kind, value


def numeric_truth(asm, ir):
    """Ne toucher ni aux masques signés, ni aux fonctions retournant directement i1."""
    if VERSION not in asm or "#255" not in asm or not ("zext i1" in ir or "select i1" in ir):
        return asm, []
    candidates = {m[1]: m for m in FUNCTION.finditer(asm) if "#255" in m[2]}
    if not candidates:
        return asm, []
    lines = asm.splitlines(keepends=True)
    sites = []
    with llvm.create_context() as ctx, llvm.parse_assembly(ir, context=ctx) as module:
        module.verify()
        if module.triple != "m68k-unknown-linux-gnu":
            return asm, []
        for f in module.functions:
            match = candidates.get(f.name)
            if not match or f.is_declaration:
                continue
            plan = expected(f)
            if plan is None:
                continue
            code, site, kind, value = plan
            if [" ".join(s.split()) for s in match[2].splitlines()] != code:
                continue
            # Scc dépose $ff pour vrai. L'extension entière exige exactement 1.
            i = asm.count("\n", 0, match.start(2)) + site
            lines[i] = lines[i].replace("#255", "#1")
            sites.append(dict(function=f.name, line=i+1, register="%d0", kind=kind, value=value))
    return "".join(lines), sites
