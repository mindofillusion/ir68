"""LLVM shape checks. No ROM file or emulator is required."""

from dataclasses import dataclass
from ir18 import tree, A
import llvmlite.binding as llvm

assert __debug__


@dataclass(frozen=True)
class Scan:
    count: int
    stride: int
    depth: int
    x: int
    kind: int


def extract(text):
    m = llvm.parse_assembly(text.replace(", target_mem: none", ""))
    m.verify()
    assert m.triple == "m68k"
    f = m.get_function("visible")
    return recognize(f)


def recognize(f):
    assert [str(i.type) for i in f.arguments] == ["ptr", "i16", "i16", "ptr"]
    cars, origin, reach, offer = f.arguments
    attrs = set(cars.attributes)
    assert {b"noalias", b"readonly"}.issubset(attrs)
    assert any(v.startswith(b"align ") and int(v.split()[1]) >= 2 for v in attrs)
    assert b"nonnull" in offer.attributes
    entry, loop, tail, send, end = f.blocks

    def ops(block, expected):
        a = list(block.instructions)
        assert [x.opcode for x in a] == expected.split()
        return a

    def src(i):
        return list(i.operands)

    def const(x, width="i32"):
        assert x.is_constant and str(x.type) == width
        v = x.get_constant_value()
        assert type(v) == int
        return v

    def offset(i, base):
        assert " i8," in str(i)
        x, n = src(i)
        assert x == base
        return const(n)

    (start,) = ops(entry, "br")
    assert src(start) == [loop]
    index, ptr, nxt, zptr, z, distance, guard, go = ops(
        loop, "phi getelementptr add getelementptr load sub icmp br"
    )
    assert (
        list(index.incoming_blocks) == [entry, tail]
        and const(src(index)[0]) == 0
        and src(index)[1] == nxt
    )
    assert src(ptr) == [cars, index] and " i8," in str(ptr)
    assert src(nxt)[0] == index
    stride = const(src(nxt)[1])
    assert stride >= 4 and stride % 2 == 0
    dz = offset(zptr, ptr)
    assert (
        src(z) == [zptr] and src(distance) == [z, origin] and "sub i16" in str(distance)
    )
    assert (
        "icmp ugt i16" in str(guard)
        and src(guard) == [reach, distance]
        and src(go) == [guard, tail, send]
    )
    done, back = ops(tail, "icmp br")
    assert (
        "icmp eq i32" in str(done)
        and src(done)[0] == nxt
        and src(back) == [done, loop, end]
    )
    size = const(src(done)[1])
    assert 0 < size <= 32766 and not size % stride
    assert f"dereferenceable({size})".encode() in list(cars.attributes)
    xp, x, call, jump = ops(send, "getelementptr load call br")
    assert all(
        str(i.type) == "i16" and "volatile" not in str(i) and "atomic" not in str(i)
        for i in [x, z]
    )
    dx = offset(xp, ptr)
    assert all(not v % 2 and v + 2 <= stride for v in [dx, dz])
    assert src(x) == [xp] and src(jump) == [tail]
    a, b, k, cb = src(call)
    assert [a, b, cb] == [distance, x, offer] and str(call.type) == "void"
    kind = const(k, "i16")
    assert kind < 128
    ops(end, "ret")
    return Scan(size // stride, stride, dz, dx, kind)


def decode(f):
    assert [str(i.type) for i in f.arguments] == ["i16"]
    for i in next(iter(f.blocks)).instructions:
        assert all(
            m not in str(i)
            for m in [" poison", " undef", " exact ", " freeze ", " volatile "]
        )
    return tree(f)


def interval(f):
    op, left, size = decode(f)
    add, masked, negative = left
    bit, bias, mask = masked
    assert (op, add, bit) == ("ulti1", "addi16", "andi16")
    assert bias == ("addi16", ("lshri16", A, 7), 264) and mask in (510, 511)
    start = (0 - negative) & 65535
    stop = start + size
    assert start < stop <= 264
    assert all(
        ((((((m >> 7) + 264) & mask) - start) & 65535) < size)
        == (start <= ((m >> 7) - 248) < stop)
        for m in range(65536)
    )
    return start, stop
