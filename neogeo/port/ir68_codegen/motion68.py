"""Phases de pistes et interpolation Q8, fonctions entières de l'ABI C."""
import os
from pathlib import Path
import re
import subprocess
import tempfile

from lower import Keep, check, operands


def integer(x):
    check(x.is_constant and x.value_kind.name == "constant_int")
    return x.get_constant_value()


def expect(op, name, *values):
    check(op.opcode == name)
    actual = operands(op)
    check(len(actual) == len(values))
    for arg, target in zip(actual, values):
        check(integer(arg) == target if isinstance(target, int) else arg == target)


def interpolation(ops, lo, hi, weight):
    check(len(ops) == 9)
    low, high, delta, product, bias, shifted, short, result, ret = ops
    expect(low, "sext", lo)
    expect(high, "sext", hi)
    check(str(low.type) == str(high.type) == "i32")
    expect(delta, "sub", high, low)
    expect(product, "mul", delta, weight)
    expect(bias, "add", product, 128)
    expect(shifted, "lshr", bias, 8)
    expect(short, "trunc", shifted)
    check(result.opcode == "add" and set(operands(result)) == {short, lo})
    expect(ret, "ret", result)


def position(ops, distance):
    mask, product = ops[:2]
    expect(mask, "and", distance, 262143)
    check(product.opcode == "mul")
    n = integer(operands(product)[1])
    check(1 <= n <= 16384)
    expect(product, "mul", mask, n)
    return n


def read(gep, load, table, index):
    expect(gep, "getelementptr", table, index)
    check("getelementptr inbounds i16, ptr " in str(gep))
    expect(load, "load", gep)
    check(re.search(r"= load i16, ptr %[-.\w]+, align 2(?:,|$)", str(load)))


def recognize(f):
    signature = str(f.global_value_type)
    check(signature in ("i16 (i16, i16, i16)", "i16 (i32)", "i32 (i32)", "i16 (ptr, i32)"))
    blocks = list(f.blocks)
    check(len(blocks) == 1)
    ops = list(blocks[0].instructions)
    args = list(f.arguments)
    header = str(f).split("{", 1)[0].splitlines()[-1]
    check(not any(b"naked" in a or b"interrupt" in a for a in f.attributes))

    def abi(result, params):
        types = ", ".join(t + r" %[-.\w]+" for t in params)
        pattern = r"define dso_local noundef " + result + r" @[\w.$]+\(" + types + r"\) unnamed_addr #\d+ "
        check(re.fullmatch(pattern, header))

    if len(args) == 3:
        check(len(ops) == 11)
        abi("signext i16", ["i16 noundef signext"]*2 + ["i16 noundef zeroext"])
        limit, weight = ops[:2]
        check(limit.opcode == "call" and re.fullmatch(
            r"%[-.\w]+ = (?:tail )?call (?:noundef )?i16 @llvm\.umin\.i16\(i16 %[-.\w]+, i16 256\)",
            str(limit).strip()))
        expect(limit, "call", args[2], 256, operands(limit)[-1])
        expect(weight, "zext", limit)
        interpolation(ops[2:], args[0], args[1], weight)
        return "blend", None

    check(len(ops) >= 4)
    n = position(ops, args[-1])
    if len(args) == 1:
        if signature == "i16 (i32)":
            check(len(ops) == 5)
            abi(r"zeroext (?:range\(i16 0, \d+\) )?i16", ["i32 noundef"])
            expect(ops[2], "lshr", ops[1], 18)
            expect(ops[3], "trunc", ops[2])
            kind = "phase"
        else:
            check(len(ops) == 4)
            abi(r"(?:range\(i32 0, \d+\) )?i32", ["i32 noundef"])
            expect(ops[2], "lshr", ops[1], 10)
            kind = "phase_q8"
        expect(ops[-1], "ret", ops[-2])
        return kind, n

    check(len(ops) == 21)
    abi("signext i16", [rf"ptr noalias nocapture noundef readonly align 2 dereferenceable\({2*n}\)",
                        "i32 noundef"])
    index, following, wrap, chosen, a, lo, pos, b, hi, weight = ops[2:12]
    expect(index, "lshr", ops[1], 18)
    expect(following, "add", index, 1)
    expect(wrap, "icmp", following, n)
    check("icmp eq i32 " in str(wrap))
    expect(chosen, "select", wrap, 0, following)
    read(a, lo, args[0], index)
    expect(pos, "lshr", ops[1], 10)
    read(b, hi, args[0], chosen)
    expect(weight, "and", pos, 255)
    interpolation(ops[12:], lo, hi, weight)
    return "sample", n


def mix(lo, hi):
    # La différence de deux mots signés peut nécessiter 17 bits.
    # Multiplier chaque extrémité par son propre poids, puis arrondir une fois.
    return ["move.w d0,d1", f"muls.w {hi},d0", "neg.w d1", "addi.w #256,d1",
            f"muls.w {lo},d1", "add.l d1,d0", "addi.l #128,d0", "asr.l #8,d0", "rts"]


def emit(kind, n):
    if kind == "blend":
        return (["move.w 14(sp),d0", "cmpi.w #256,d0", "bcc.s high"]
                + mix("6(sp)", "10(sp)") + ["high:", "move.w 10(sp),d0", "ext.l d0", "rts"])
    # Distance sur 18 bits. Les deux bits de poids fort contribuent à
    # la moitié haute du produit. Leurs trois valeurs non nulles tiennent
    # dans un mot même si n vaut 16384.
    offset = 8 if kind == "sample" else 4
    code = [f"move.l {offset}(sp),d0", "move.l d0,d1", f"mulu.w #{n},d0",
            "swap d1", "andi.w #3,d1", f"mulu.w #{n},d1"]
    if kind == "phase":
        return code + ["clr.w d0", "swap d0", "add.w d1,d0", "lsr.w #2,d0", "rts"]
    code += ["swap d1", "add.l d1,d0", "lsr.l #8,d0", "lsr.l #2,d0"]
    if kind == "phase_q8":
        return code + ["rts"]
    check(kind == "sample")
    # L'offset signé de la dernière clé ne dépasse jamais 32766.
    return (code + ["move.l d0,d1", "lsr.l #8,d1", "add.w d1,d1", "movea.l 4(sp),a0",
                    "adda.w d1,a0", "movea.l a0,a1", "addq.l #2,a1",
                    f"cmpi.w #{2*(n-1)},d1", "bne.s next", "movea.l 4(sp),a1",
                    "next:", "andi.w #255,d0"] + mix("(a0)", "(a1)"))


def specialize_motion(obj, f, directory):
    try:
        kind, n = recognize(f)
        section = ".text." + f.name
        check(section in obj.names)
        index = obj.names.index(section)
        rel = [s for s in obj.sh if s[1] == 4 and s[7] == index]
        # Ne pas substituer deux multiplications aux décalages déjà autonomes.
        # Object.replace contrôle aussi les cibles et les symboles intérieurs.
        check(len(rel) == 1 and rel[0][5] == (24 if kind == "sample" else 12))
        asm = "".join(("" if line.endswith(":") else "    ") + line + "\n"
                      for line in emit(kind, n))
        with tempfile.TemporaryDirectory(dir=directory) as tmp:
            src = Path(tmp) / "motion.s"
            src.write_text(asm)
            out = src.with_suffix(".bin")
            subprocess.run([os.environ.get("IR68_VASM", "./vasmm68k_mot"),
                            "-quiet", "-m68000", "-no-opt", "-Fbin", "-o", out, src],
                           check=True)
            block = out.read_bytes()
        check(len(block) < obj.sh[index][5])
        before = obj.replace(f.name, block, False)
        return dict(kind="motion-" + kind, before=before, after=len(block), asm=asm, keys=n)
    except Keep:
        return None
