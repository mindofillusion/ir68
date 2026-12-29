"""Sélection des fonctions pures sur masques u16 dans l'IR vérifié de Rust."""
import re

from lower import check, operands


def literal(value, ty, number):
    return str(value.type) == ty and value.is_constant and value.get_constant_value() == number


def intrinsic(call, value):
    check(call.opcode == "call" and str(call.type) == "i16")
    args = operands(call)
    check(len(args) in (2, 3) and args[0] == value)
    name = args[-1].name
    # Une invocation directe, sans convention exotique ni paquet d'opérandes.
    check(re.fullmatch(
        r"%[-\w.]+ = (?:tail )?call (?:noundef )?(?:range\(i16 0, 17\) )?i16 "
        r"@llvm\.(?:ctpop|cttz|ctlz)\.i16\(i16 %[-\w.]+(?:, i1 false)?\)",
        str(call).strip()))
    if name == "llvm.ctpop.i16":
        check(len(args) == 2)
        return "count"
    check(name in ("llvm.cttz.i16", "llvm.ctlz.i16"))
    check(len(args) == 3 and literal(args[1], "i1", 0))
    return "first" if name == "llvm.cttz.i16" else "leading"


def recognize(f):
    """Sélectionner par signature, graphe des valeurs et instruction de retour."""
    check(str(f.global_value_type) in ("i16 (i16)", "i16 (i16, i16)"))
    args = list(f.arguments)
    check(all(set(a.attributes) == {b"noundef", b"zeroext"} for a in args))
    check(re.search(r"^define (?:dso_local )?noundef zeroext (?:range\(i16 0, 17\) )?i16 @",
                    str(f), re.M))
    blocks = list(f.blocks)
    check(len(blocks) == 1)
    ops = list(blocks[0].instructions)
    check(len(ops) in (2, 3))
    check(ops[-1].opcode == "ret" and operands(ops[-1]) == [ops[-2]])
    a = args[0]
    if len(ops) == 2:
        check(len(args) == 1)
        return intrinsic(ops[0], a)
    first, last = ops[:2]
    check(first.opcode in ("add", "sub", "xor") and str(first.type) == "i16")
    left, right = operands(first)
    if len(args) == 2 and last.opcode == "call":
        check(first.opcode == "xor" and {left, right} == set(args))
        check(intrinsic(last, first) == "count")
        return "distance"
    check(last.opcode == "and" and set(operands(last)) == {first, args[-1]})
    if len(args) == 2:
        check(first.opcode == "xor" and left == a and literal(right, "i16", 65535))
        return "added"
    if first.opcode == "sub":
        check(literal(left, "i16", 0) and right == a and " = sub i16 " in str(first))
        return "lowest"
    check(first.opcode == "add" and " = add i16 " in str(first))
    check(left == a and literal(right, "i16", 65535))
    return "without-lowest"


def scan(leading):
    # Le mot nul doit donner 16. Éliminer l'octet puis le quartet vides
    # borne le dernier parcours à quatre décalages, même pour $8000 ou $0001.
    lines = ["moveq #16,d0", "move.w 6(sp),d1", "beq.s done", "moveq #0,d0"]
    if leading:
        lines += ["cmpi.w #$0100,d1", "bhs.s octet", "lsl.w #8,d1", "moveq #8,d0",
                  "octet:", "cmpi.w #$1000,d1", "bhs.s start", "lsl.w #4,d1"]
    else:
        lines += ["tst.b d1", "bne.s octet", "lsr.w #8,d1", "moveq #8,d0",
                  "octet:", "movea.w d1,a0", "andi.w #15,d1", "bne.s start",
                  "move.w a0,d1", "lsr.w #4,d1"]
    return lines + ["addq.w #4,d0", "start:", "bra.s test", "next:", "addq.w #1,d0",
                    "test:", "add.w d1,d1" if leading else "lsr.w #1,d1",
                    "bcc.s next", "done:", "rts"]


def emit(kind):
    if kind in ("first", "leading"):
        return scan(kind == "leading")
    lines = ["moveq #0,d0", "move.w 6(sp),d0"]
    if kind == "added":
        lines += ["not.w d0", "and.w 10(sp),d0"]
    elif kind in ("lowest", "without-lowest"):
        lines += ["move.w d0,d1", "neg.w d1" if kind == "lowest" else "subq.w #1,d1",
                  "and.w d1,d0"]
    else:
        check(kind in ("count", "distance"))
        if kind == "distance":
            lines += ["move.w 10(sp),d1", "eor.w d1,d0"]
        # Compter par paires puis par quartets. Après le masque $0f0f,
        # chaque octet vaut au plus 8. L'addition finale tient dans D0.b.
        lines += ["move.w d0,d1", "lsr.w #1,d1", "andi.w #$5555,d1", "sub.w d1,d0",
                  "move.w d0,d1", "lsr.w #2,d1", "andi.w #$3333,d0", "andi.w #$3333,d1",
                  "add.w d1,d0", "move.w d0,d1", "lsr.w #4,d1", "add.w d1,d0",
                  "andi.w #$0f0f,d0", "move.w d0,d1", "lsr.w #8,d0", "add.b d1,d0"]
    return lines + ["rts"]


def lower_mask(f, obj):
    kind = recognize(f)
    section = ".text." + f.name
    check(section in obj.names)
    index = obj.names.index(section)
    check(not any(s[1] in (4, 9) and s[7] == index for s in obj.sh))
    return "mask-" + kind, emit(kind)
