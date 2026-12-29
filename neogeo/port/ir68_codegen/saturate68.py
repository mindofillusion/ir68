"""Conversions et opérations saturées sur entiers, fonctions C complètes."""
import os
from pathlib import Path
import re
import subprocess
import tempfile

from lower import Keep, check, operands


# Types Rust des arguments et du résultat. Le signe n'est pas porté par
# les types entiers LLVM. Il faut vérifier les extensions et les intrinsics.
FORMS = {
    "i32_to_i16": ("i32", "i16"),
    "i32_to_u16": ("i32", "u16"),
    "i32_to_u8": ("i32", "u8"),
    "i16_to_u8": ("i16", "u8"),
    "u16_to_u8": ("u16", "u8"),
    "u32_to_u16": ("u32", "u16"),
    "add_i32": ("i32", "i32"),
    "sub_i32": ("i32", "i32"),
    "add_u16": ("u16", "u16"),
    "sub_u16": ("u16", "u16"),
}


def abi(ty):
    if ty.endswith("32"):
        return "noundef"
    return "noundef " + ("signext" if ty[0] == "i" else "zeroext")


def literal(value, number):
    check(value.is_constant and value.get_constant_value() == number)


def binary(inst, name, left, right):
    check(inst.opcode == "call")
    args = operands(inst)
    check(len(args) == 3 and args[0] == left)
    if isinstance(right, int):
        literal(args[1], right)
    else:
        check(args[1] == right)
    ty = str(inst.type)
    target = f"llvm.{name}.{ty}"
    check(args[2].name == target)
    check(re.fullmatch(r"%[-\w.]+ = (?:tail )?call (?:noundef )?" + ty + " @" +
                       re.escape(target) + r"\([^()]+\)", str(inst).strip()))


def recognize(f):
    check(str(f.global_value_type) in ("i16 (i32)", "i8 (i32)", "i8 (i16)",
                                       "i32 (i32, i32)", "i16 (i16, i16)"))
    blocks = list(f.blocks)
    check(len(blocks) == 1)
    ops = list(blocks[0].instructions)
    check(2 <= len(ops) <= 5 and ops[-1].opcode == "ret")
    check(operands(ops[-1]) == [ops[-2]])
    args = list(f.arguments)
    x = args[0]
    width = str(x.type)[1:]
    if len(args) == 2:
        check(len(ops) == 2 and ops[0].opcode == "call")
        target = operands(ops[0])[-1].name
        sign = "s" if width == "32" else "u"
        op = "add" if target == f"llvm.{sign}add.sat.i{width}" else "sub"
        binary(ops[0], sign + op + ".sat", x, args[1])
        kind = op + ("_i32" if width == "32" else "_u16")
    else:
        out = str(ops[-2].type)[1:]
        if len(ops) == 4:
            upper, lower, trunc, _ = ops
            binary(upper, "smin", x, 32767)
            binary(lower, "smax", upper, 0xffff8000)
            check(width == "32" and out == "16")
            kind = "i32_to_i16"
        else:
            check(len(ops) in (3, 5))
            signed = len(ops) == 5
            if signed:
                test, lower, trunc, select, _ = ops
                check(test.opcode == "icmp" and " = icmp slt " in str(test))
                check(operands(test)[0] == x)
                literal(operands(test)[1], 0)
                check(select.opcode == "select")
                cond, zero, value = operands(select)
                check(cond == test and value == trunc)
                literal(zero, 0)
            else:
                lower, trunc, _ = ops
            kind = ("i" if signed else "u") + width + "_to_u" + out
            check(kind in FORMS)
            binary(lower, "umin", x, (1 << int(out)) - 1)
        check(trunc.opcode == "trunc" and operands(trunc) == [lower])
    arg, ret = FORMS[kind]
    check(all(set(a.attributes) == set(abi(arg).encode().split()) for a in args))
    check(re.search(r"^define (?:dso_local )?" + abi(ret) + " i" + ret[1:] + " @",
                    str(f), re.M))
    return kind


def emit(kind):
    if kind in ("add_i32", "sub_i32"):
        # V signale le dépassement. Le bit de signe du résultat rebouclé
        # passe dans X puis SUBX étend X à tous les bits. Inverser le bit 31
        # donne MAX si le résultat rebouclé était négatif, MIN sinon.
        body = ["move.l 4(sp),d0", kind[:3] + ".l 8(sp),d0", "bvc.s done",
                "add.l d0,d0", "subx.l d0,d0", "bchg #31,d0"]
    elif kind in ("add_u16", "sub_u16"):
        body = ["moveq #0,d0", "move.w 6(sp),d0", kind[:3] + ".w 10(sp),d0",
                "bcc.s done", "move.w #$ffff,d0" if kind == "add_u16" else "moveq #0,d0"]
    elif kind == "i32_to_i16":
        # Comparer la valeur au mot réétendu détecte les deux débordements.
        body = ["move.l 4(sp),d0", "move.w d0,d1", "ext.l d1", "cmp.l d1,d0",
                "beq.s done", "add.l d0,d0", "subx.l d0,d0", "eori.w #$7fff,d0"]
    elif kind == "i32_to_u8":
        body = ["move.l 4(sp),d0", "bmi.s zero", "cmpi.l #255,d0", "bls.s done",
                "moveq #0,d0", "st d0", "rts", "zero:", "moveq #0,d0"]
    else:
        # Gros-boutiste. Tester d'abord la moitié haute distingue zéro,
        # les valeurs négatives signées et les dépassements positifs.
        check(kind in ("i16_to_u8", "u16_to_u8", "i32_to_u16", "u32_to_u16"))
        byte = kind.endswith("u8")
        body = ["moveq #0,d0", "tst.b 6(sp)" if byte else "tst.w 4(sp)"]
        if kind.startswith("i"):
            body += ["bmi.s done"]
        body += ["bne.s high", "move.b 7(sp),d0" if byte else "move.w 6(sp),d0",
                 "rts", "high:", "st d0" if byte else "move.w #$ffff,d0"]
    return body + ["done:", "rts"]


def specialize_saturation(obj, f, directory):
    try:
        kind = recognize(f)
        section = ".text." + f.name
        check(section in obj.names)
        index = obj.names.index(section)
        check(not any(s[1] in (4, 9) and s[7] == index for s in obj.sh))
        asm = "".join(("" if line.endswith(":") else "    ") + line + "\n"
                      for line in emit(kind))
        with tempfile.TemporaryDirectory(dir=directory) as tmp:
            src = Path(tmp) / "saturate.s"
            src.write_text(asm)
            out = src.with_suffix(".bin")
            subprocess.run([os.environ.get("IR68_VASM", "./vasmm68k_mot"),
                            "-quiet", "-m68000", "-no-opt", "-Fbin", "-o", out, src],
                           check=True)
            block = out.read_bytes()
        check(len(block) < obj.sh[index][5])
        before = obj.replace(f.name, block, False)
        return dict(kind="saturate-" + kind, before=before, after=len(block), asm=asm)
    except Keep:
        return None
