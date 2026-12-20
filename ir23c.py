"""IR68 23. Emit assembled 68000 routines from a supported no_std Rust file
or m68k LLVM IR. No build of Musashi, game or BIOS is needed for export."""

from pathlib import Path
import ir18c
import argparse, json, functools
from traits23 import A, interval, decode, recognize

assert __debug__


def shift_pieces(n, profile):
    ops = []
    ticks = 0
    while n:
        step = min(8, n)
        if step == 1 or (profile == "speed" and step == 2):
            ops += ["add.w d0,d0"] * step
            ticks += 4 * step
        else:
            ops += [f"lsl.w #{step},d0"]
            ticks += 6 + step * 2
        n -= step
    return ticks, tuple(ops)


@functools.lru_cache(maxsize=16384)
def chain(k, profile):
    # D1.W holds the initial multiplier input. Odd steps admit +x or -x.
    if k == 1:
        return 0, ()
    assert k > 1
    options = []
    if k & 1:
        for delta, op in [(1, "add"), (-1, "sub")]:
            t, q = chain((k - delta) // 2, profile)
            options.append((t + 8, q + ("add.w d0,d0", f"{op}.w d1,d0")))
    else:
        for amount in range(1, (k & -k).bit_length()):
            t, q = chain(k >> amount, profile)
            cost, ops = shift_pieces(amount, profile)
            options.append((t + cost, q + ops))
    return min(
        options,
        key=lambda item: (
            (item[0], len(item[1])) if profile == "speed" else (len(item[1]), item[0])
        ),
    )


def product(k, profile):
    if k == 0:
        return ["moveq #0,d0"], 4
    direct = 42 + 2 * k.bit_count()
    signed = 42 + 2 * ((k ^ (k << 1)) & 65535).bit_count()
    options = [(direct, 2, [f"mulu.w #{k},d0"]), (signed, 2, [f"muls.w #{k},d0"])]
    for value, negate in [(k, False), (65536 - k, True)]:
        cost, ops = chain(value, profile)
        seq = list(ops)
        if any("d1" in x for x in seq):
            seq.insert(0, "move.w d0,d1")
            cost += 4
        if negate:
            seq += ["neg.w d0"]
            cost += 4
        options.append((cost, len(seq), seq))
    t, _, seq = min(
        options, key=lambda x: (x[0], x[1]) if profile == "speed" else (x[1], x[0])
    )
    return seq, t


def affine(x):
    if x == A:
        return 1, 0
    if isinstance(x, int):
        return 0, x
    op, left, right = x
    a, b = affine(left)
    c, d = affine(right)
    if op == "addi16":
        return (a + c) & 65535, (b + d) & 65535
    if op == "subi16":
        return (a - c) & 65535, (b - d) & 65535
    if op == "muli16" and not c:
        return a * d & 65535, b * d & 65535
    if op == "shli16" and not c and 0 <= d < 16:
        return a << d & 65535, b << d & 65535
    raise ValueError("nonlinear or unsupported expression")


def scan(f):
    spec = recognize(f)
    if spec.count > 128:
        raise ValueError("unroll limit exceeded")
    seq = []
    for i in range(spec.count):
        seq += [
            f"move.w {i * spec.stride + spec.depth}(a0),d0",
            "sub.w d5,d0",
            "cmp.w d4,d0",
            f"bcc.s skip{i}",
            f"move.w {i * spec.stride + spec.x}(a0),d1",
            f"moveq #{spec.kind},d2",
            "jsr (a2)",
            f"skip{i}:",
        ]
    seq += ["rts"]
    return seq, dict(
        pattern="project",
        cycles=dict(
            minimum=16 + 30 * spec.count,
            maximum=16 + 60 * spec.count,
            per_hit=30,
            includes_rts=True,
            callback_body_included=False,
        ),
        source_alignment=2,
        arguments="A0=base, D5.W=origin, D4.W=limit, A2=callback",
        result="callback(D0.W=depth,D1.W=x,D2.W=kind)",
        scratch=["d0", "d1", "d2"],
        ccr="native",
        callback_preserves=["a0", "a2", "d4", "d5", "input slice"],
        **vars(spec),
    )


def detect(f, profile="speed", flags="word"):
    ret = str(f.global_value_type.get_function_return())
    if f.global_value_type.is_function_vararg:
        raise ValueError("variadic")
    if ret == "void":
        return scan(f)
    if [str(i.type) for i in f.arguments] != ["i16"]:
        return ir18c.detect(f, profile, flags)
    scratch = []
    overhead = 16 + (12 if flags == "word" else 0)
    if ret == "i1":
        start, end = interval(f)
        seq = [
            f"subi.w #{(start + 248) * 128},d0",
            f"cmpi.w #{(end - start) * 128},d0",
            "scs d0",
            "andi.w #1,d0",
        ]
        info = dict(
            pattern="beam",
            start=start,
            end=end,
            cycles=dict(
                minimum=overhead + 28, maximum=overhead + 30, includes_rts=True
            ),
        )
    elif ret == "i16":
        try:
            a, b = affine(decode(f))
        except (ValueError, TypeError, AssertionError):
            return ir18c.detect(f, profile, flags)
        seq, cost = product(a, profile)
        if any("d1" in op for op in seq):
            scratch.append("d1")
        if 1 <= b <= 8:
            seq += [f"addq.w #{b},d0"]
        elif 65528 <= b <= 65535:
            seq += [f"subq.w #{65536 - b},d0"]
        elif b:
            seq += [f"addi.w #{b},d0"]
        total = overhead + cost + (0 if not b else 4 if b <= 8 or b >= 65528 else 8)
        info = dict(
            pattern="affine",
            factor=a,
            offset=b,
            multiply_cycles=cost,
            cycles=dict(minimum=total, maximum=total, includes_rts=True),
        )
    else:
        raise ValueError("unsupported result")
    if flags == "word":
        scratch += ["d7"]
        seq = ["subx.w d7,d7"] + seq + ["add.w d7,d7", "tst.w d0"]
    info.update(
        arguments="d0.w",
        result="d0.w",
        scratch=scratch,
        ccr="X preserved, NZ from result.w, VC zero" if flags == "word" else "native",
    )
    return seq + ["rts"], info


class BudgetError(RuntimeError):
    """The calibrated worst-case bound cannot be met."""


def bounded(f, profile, flags, request):
    if (
        not isinstance(request, dict)
        or type(request.get("cycles")) is not int
        or request["cycles"] < 0
    ):
        raise BudgetError(f"{f.name} requires a nonnegative integer cycle limit")
    profiles = ("size", "speed") if profile == "auto" else (profile,)
    failed = []
    for proposal in profiles:
        seq, info = detect(f, proposal, flags)
        costs = info.get("cycles")
        if (
            not isinstance(costs, dict)
            or "maximum" not in costs
            or not costs.get("includes_rts")
        ):
            raise BudgetError(f"{f.name} has no checked 68000 bound")
        total = costs["maximum"]
        if info["pattern"] == "project":
            if (
                set(request) != {"cycles", "callback"}
                or type(request["callback"]) is not int
                or request["callback"] < 16
            ):
                raise BudgetError(
                    f"{f.name} requires a callback upper bound including RTS"
                )
            total += info["count"] * request["callback"]
        elif set(request) != {"cycles"}:
            raise BudgetError(f"{f.name} expects only cycles")
        if total <= request["cycles"]:
            info["budget"] = dict(
                **request,
                worst=total,
                slack=request["cycles"] - total,
                selected=proposal,
            )
            return seq, info
        failed.append(total)
    raise BudgetError(
        f"{f.name} needs at least {min(failed)} cycles in this profile, limit {request['cycles']}"
    )


def emit(
    path,
    out,
    entries=(),
    profile="speed",
    flags="word",
    assemble=True,
    weights=None,
    budget=None,
):
    detector = detect
    if budget is not None:
        if (
            not isinstance(budget, dict)
            or not budget
            or (entries and set(entries) != set(budget))
        ):
            raise BudgetError("budget keys must exactly match the requested symbols")
        entries = list(budget)

        def detector(f, layout, flags):
            return bounded(f, profile, flags, budget[f.name])

    return ir18c.emit(
        path, out, entries, profile, flags, assemble, weights, detector=detector
    )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("input", type=Path)
    cli.add_argument("--out", type=Path, default=Path("build/export23"))
    cli.add_argument("--entry", action="append", default=[])
    cli.add_argument("--profile", choices=["speed", "size", "auto"], default="speed")
    cli.add_argument("--flags", choices=["word", "native"], default="word")
    cli.add_argument("--weights", type=Path)
    cli.add_argument(
        "--budget", type=Path, help="JSON limits per symbol, including RTS"
    )
    cli.add_argument("--asm-only", action="store_true")
    a = cli.parse_args()
    m = emit(
        a.input,
        a.out,
        a.entry,
        a.profile,
        a.flags,
        not a.asm_only,
        json.loads(a.weights.read_bytes()) if a.weights else None,
        json.loads(a.budget.read_bytes()) if a.budget else None,
    )
    for k, i in m["functions"].items():
        price = i.get("cycles", {})
        detail = (
            f"{price['minimum']}..{price['maximum']} cycles"
            if isinstance(price, dict) and "minimum" in price
            else ""
        )
        if i.get("pattern") == "project":
            detail += " + rappels"
        if "budget" in i:
            detail += f" (maximum {i['budget']['worst']}, marge {i['budget']['slack']})"
        print(k, i["pattern"], i.get("bytes", ""), detail)
    print("Non reconnus", len(m["skipped"]))
