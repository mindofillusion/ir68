"""Sélection de transitions cubiques bornées en Q8 et Q10 sur MC68000."""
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


def recognize(f):
    check(str(f.global_value_type) == "i16 (i16)")
    blocks = list(f.blocks)
    check(len(blocks) == 3)
    start, body, end = blocks
    entry, ops, exit_ops = [list(b.instructions) for b in blocks]
    check(len(entry) == 2 and len(ops) == 9 and len(exit_ops) == 2)
    header = str(f).split("{", 1)[0].splitlines()[-1]
    check(re.fullmatch(r"define dso_local noundef zeroext (?:range\(i16 0, \d+\) )?"
                       r"i16 @[\w.$]+\(i16 noundef zeroext %[-.\w]+\) unnamed_addr #\d+ ", header))
    check(not any(b"naked" in a or b"interrupt" in a for a in f.attributes))

    arg, = f.arguments
    cmp, branch = entry
    check(cmp.opcode == "icmp" and "icmp ugt i16 " in str(cmp))
    limit = integer(operands(cmp)[1]) + 1
    check(limit in (256, 1024))
    bits = limit.bit_length() - 1
    expect(cmp, "icmp", arg, limit-1)
    # LLVM expose les successeurs faux puis vrai dans la liste des opérandes.
    expect(branch, "br", cmp, body, end)
    t, square, twice, factor, product, bias, shifted, short, jump = ops
    expect(t, "zext", arg)
    check(str(t.type) == "i32")
    expect(square, "mul", t, t)
    expect(twice, "shl", t, 1)
    expect(factor, "sub", 3*limit, twice)
    expect(product, "mul", square, factor)
    expect(bias, "add", product, limit*limit//2)
    expect(shifted, "lshr", bias, 2*bits)
    expect(short, "trunc", shifted)
    expect(jump, "br", end)
    result, ret = exit_ops
    expect(result, "phi", short, limit)
    check(list(result.incoming_blocks) == [body, start])
    expect(ret, "ret", result)
    return bits


def emit(bits):
    check(bits in (8, 10))
    limit = 1 << bits
    code = ["move.w 6(sp),d0", f"cmpi.w #{limit},d0", "bcs.s curve",
            f"move.l #{limit},d0", "rts", "curve:", f"move.w #{3*limit},d1",
            "sub.w d0,d1", "sub.w d0,d1", "mulu.w d0,d0"]
    if bits == 10:
        # Le carré atteint 1 046 529. Multiplier les deux moitiés de ce
        # carré par le même facteur. La moitié haute vaut au plus 15.
        code += ["move.l d0,a0", "swap d0", "mulu.w d1,d0", "swap d0",
                 "move.l d0,a1", "move.l a0,d0", "mulu.w d1,d0",
                 "move.l a1,d1", "add.l d1,d0"]
    else:
        # Après le test initial, 255² tient dans un seul mot non signé.
        code += ["mulu.w d1,d0"]
    code += [f"addi.l #{limit*limit//2},d0", "clr.w d0", "swap d0"]
    if bits == 10:
        code.append("lsr.w #4,d0")
    return code + ["rts"]


def specialize_ease(obj, f, directory):
    try:
        bits = recognize(f)
        section = ".text." + f.name
        check(section in obj.names)
        index = obj.names.index(section)
        rel = [s for s in obj.sh if s[1] == 4 and s[7] == index]
        # Object.replace refuse toute autre référence que __mulsi3.
        check(len(rel) == 1 and rel[0][5] == 24)
        asm = "".join(("" if line.endswith(":") else "    ") + line + "\n"
                      for line in emit(bits))
        with tempfile.TemporaryDirectory(dir=directory) as tmp:
            src = Path(tmp) / "ease.s"
            src.write_text(asm)
            out = src.with_suffix(".bin")
            subprocess.run([os.environ.get("IR68_VASM", "./vasmm68k_mot"),
                            "-quiet", "-m68000", "-no-opt", "-Fbin", "-o", out, src],
                           check=True)
            block = out.read_bytes()
        check(len(block) < obj.sh[index][5])
        before = obj.replace(f.name, block, False)
        return dict(kind=f"ease-q{bits}", before=before, after=len(block), asm=asm)
    except Keep:
        return None
