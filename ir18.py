"""IR68 18. Verify LLVM use-def chains and both exits before instruction selection.
Scalar kernels use word arguments. The linker supplies the physical registers.
"""

import re
from dataclasses import dataclass

assert __debug__


def integer(v, width=None):
    assert v.is_constant and str(v.type) in ("i1", "i16", "i32")
    if width:
        assert v.type.type_width == width
    x = v.get_constant_value()
    assert type(x) == int
    return x


def sint(x):
    assert isinstance(x, int) and 0 <= x < 65536
    return x - 65536 if x >= 32768 else x


def tree(f):
    (blk,) = f.blocks
    vals = {p: ("arg", k) for k, p in enumerate(f.arguments)}
    assert all(str(p.type) == "i16" for p in f.arguments)
    for i in blk.instructions:
        args = list(i.operands)
        op = i.opcode
        if op == "call":
            assert args[-1].name == "llvm.abs.i16" and len(args) == 3
            assert integer(args[1], 1) == 0
            args = args[:1]
            op = "abs"
        if op == "icmp":
            op = str(i).split("icmp ")[1].split()[0]
        if op == "ret":
            (r,) = args
            return vals[r] if r in vals else integer(r)
        assert op in (
            "or",
            "and",
            "eq",
            "slt",
            "sgt",
            "ult",
            "ugt",
            "abs",
            "zext",
            "sext",
            "sub",
            "mul",
            "shl",
            "add",
            "ult",
            "lshr",
            "ashr",
            "trunc",
            "select",
        )
        assert not any(
            t in str(i) for t in (" poison", " undef", " volatile", " exact ")
        )
        vals[i] = (
            op + str(i.type),
            *(vals[x] if x in vals else integer(x) for x in args),
        )
    raise ValueError(f.name)


A, B, C, D = [("arg", i) for i in range(4)]


def snap_spec(f):
    sel, lo, neg, tail = tree(f)
    op, hi, pos, zero = tail
    depth = sint(pos)
    assert (
        sel == op == "selecti16"
        and neg == (-depth) & 65535
        and zero == 0
        and 1 <= depth <= 127
    )
    margin = hi[2]
    assert (
        0 < margin < 32766
        and lo == ("slti1", A, (-margin) & 65535)
        and hi == ("sgti1", A, margin)
    )
    return margin + 1, depth


def snap(f):
    margin, depth = snap_spec(f)
    return [
        f"cmpi.w #-{margin},d0",
        "bgt.s positive",
        f"moveq #-{depth},d0",
        "rts",
        "positive:",
        f"cmpi.w #{margin},d0",
        "blt.s straight",
        f"moveq #{depth},d0",
        "rts",
        "straight:",
        "moveq #0,d0",
        "rts",
    ]


def mask_spec(f):
    sel, right, addbit, fallback = tree(f)

    def hit(centre, n):
        return ("ulti1", ("absi16", ("subi16", A, centre)), n + 1)

    margin = right[2] - 1
    assert 0 <= margin < 32767
    prev = ("ori16", D, ("zexti16", hit(B, margin)))
    assert (sel, right, addbit, fallback) == (
        "selecti16",
        hit(C, margin),
        ("ori16", prev, 2),
        prev,
    )
    return margin


def mask(f):
    margin = mask_spec(f)
    # abs_i16(x) <= n iff u16(x+n) < 2*n+1, including the minimum signed word.
    seq = ["move.w d2,d3"]
    for i, reg in enumerate(("d3", "d2")):
        seq += [
            f"sub.w d{i + 5},{reg}",
            f"addi.w #{margin},{reg}",
            f"cmpi.w #{2 * margin + 1},{reg}",
            f"bcc.s free{i}",
            f"moveq #{1 << i},d3",
            "or.w d3,d4",
            f"free{i}:",
        ]
    return seq + ["rts"]


def bias(f):
    expr = tree(f)
    _, _, cmp = expr
    threshold = sint(cmp[2])
    assert expr == (
        "andi1",
        ("eqi1", ("ori16", B, A), 0),
        ("slti1", C, threshold & 65535),
    )
    return threshold


@dataclass(frozen=True)
class Product:
    signed: bool
    fractional: int

    def emit(self, rhs="d1"):
        f = self.fractional
        out = [("muls.w " if self.signed else "mulu.w ") + rhs + ",d0"]
        # A word return discards the upper 16 bits. Rotates leave X untouched.
        if f > 8:
            out += ["swap d0"]
            if f < 16:
                out += [f"rol.l #{16 - f},d0"]
        elif f:
            out += [f"ror.l #{f},d0"]
        return out


def product(f):
    op, shift = tree(f)
    mode, mul, count = shift
    assert op == "trunci16" and mode in ("lshri32", "ashri32") and 1 <= count <= 16
    assert mul[0] == "muli32"
    ext = mul[1][0]
    assert ext in ("zexti32", "sexti32") and set(mul[1:]) == {(ext, A), (ext, B)}
    return Product(ext == "sexti32", count)


def search_spec(f, rows=False):
    ptr, bound = list(f.arguments)
    assert "align 2 " in str(f).split("{")[0]
    assert str(ptr.type) == "ptr" and str(bound.type) == "i16"
    entry, *rest = list(f.blocks)
    assert len(rest) == 3
    (latch,) = [bb for bb in rest if next(iter(bb.instructions)).opcode == "add"]
    (exit_block,) = [bb for bb in rest if list(bb.instructions)[-1].opcode == "ret"]
    (body,) = [bb for bb in rest if bb != latch and bb != exit_block]

    def ops(block, names):
        instructions = list(block.instructions)
        assert [x.opcode for x in instructions] == names.split()
        return instructions

    def args(i):
        return list(i.operands)

    def pred(i, p, a, b):
        assert "icmp " + p + " " in str(i) and args(i) == [a, b]

    def phi(i, init, inc, b1, b2):
        parents = list(i.incoming_blocks)
        assert len(parents) == 2 and set(parents) == {b1, b2}
        values = dict(zip(parents, args(i)))
        assert integer(values[b1]) == init and values[b2] == inc

    (enter,) = ops(entry, "br")
    offset2, number2, eof, repeat = ops(latch, "add add icmp br")
    if str(offset2.type) == "i16":
        number2, offset2 = offset2, number2
    assert str(offset2.type) == "i32" and str(number2.type) == "i16"
    if rows:
        offset, number, addr, value, match, stop = ops(
            body, "phi phi getelementptr load icmp br"
        )
    else:
        offset, number, addr, value, pos, below, match, stop = ops(
            body, "phi phi getelementptr load icmp icmp and br"
        )
    result, ret = ops(exit_block, "phi ret")
    assert args(enter) == [body] and args(ret) == [result]
    phi(offset, 0, offset2, entry, latch)
    phi(number, 0, number2, entry, latch)
    assert args(offset2)[0] == offset and integer(args(offset2)[1], 32) == 2
    assert args(number2)[0] == number and integer(args(number2)[1], 16) == 1
    assert args(addr) == [ptr, offset] and " i8, ptr " in str(addr)
    assert args(value) == [addr] and "load i16," in str(value)
    if rows:
        pred(match, "ult", bound, value)
    else:
        assert integer(args(pos)[1], 16) == 0
        pred(pos, "sgt", value, args(pos)[1])
        pred(below, "sgt", bound, value)
        assert args(match) == [pos, below]
    # LLVM C API orders successors as false, true.
    assert args(stop) == [match, latch, exit_block]
    pred(eof, "eq", offset2, args(eof)[1])
    assert args(repeat) == [eof, body, exit_block]
    n = integer(dict(zip(result.incoming_blocks, args(result)))[latch], 16)
    assert 1 <= n <= 127 and integer(args(eof)[1], 32) == 2 * n
    phi(result, n, number, latch, body)
    assert f"dereferenceable({n * 2})" in str(f).split("{")[0]
    return n


def fit(f, strategy="speed"):
    n = search_spec(f, True)
    # CMP.W (A0)+,D1 sets C when the current load is strictly over the
    # ceiling. DBCS exits on C without decrementing; otherwise it counts.
    assert strategy in ("speed", "size", "branch")
    if strategy == "speed" and n >= 2:
        # Peel the first word. The first rejection now returns in 38 cycles.
        return [
            "cmp.w (a0)+,d1",
            "bcs.s first",
            f"moveq #{n - 2},d0",
            f"movea.w #{n - 1},a1",
            "test:",
            "cmp.w (a0)+,d1",
            "dbcs d0,test",
            "suba.w d0,a1",
            "move.w a1,d0",
            "rts",
            "first:",
            "moveq #0,d0",
            "rts",
        ]
    branch = ["dbcs d0,test"] if strategy == "size" else ["bcs.s found", "dbra d0,test"]
    return (
        [f"moveq #{n - 1},d0", "movea.w d0,a1", "test:", "cmp.w (a0)+,d1"]
        + branch
        + ["found:", "suba.w d0,a1", "move.w a1,d0", "rts"]
    )


def search(f, free_address=True):
    n = search_spec(f)
    # DBRA leaves -1 on exhaustion. SUBA.W sign-extends it and never
    # changes X. Remaining iterations are the only induction variable.
    if free_address:
        return [
            f"moveq #{n - 1},d0",
            "movea.w d0,a1",
            "test:",
            "move.w (a0)+,d2",
            "ble.s next",
            "cmp.w d1,d2",
            "blt.s found",
            "next:",
            "dbra d0,test",
            "found:",
            "suba.w d0,a1",
            "move.w a1,d0",
            "rts",
        ]
    return [
        "subx.w d4,d4",
        "moveq #0,d0",
        f"moveq #{n - 1},d3",
        "test:",
        "move.w (a0)+,d2",
        "ble.s next",
        "cmp.w d1,d2",
        "blt.s found",
        "next:",
        "addq.w #1,d0",
        "dbra d3,test",
        "found:",
        "add.w d4,d4",
        "tst.w d0",
        "rts",
    ]
