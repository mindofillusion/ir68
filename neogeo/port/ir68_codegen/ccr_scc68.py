"""Protect the comparison shared by Scc and Bcc in LLVM 19 MC68000 output."""
import re

# SUB sets flags. Scc reads them without changing them. MOVE to Dn changes
# them. Hoist only an independent register copy, never a memory access.
_PAIR = re.compile(
    r"^(?P<test>[ \t]+sub\.[bwl][ \t]+#-?\d+,[ \t]*(?P<reg>%d[0-7])\n)"
    r"(?P<set>[ \t]+s(?P<cond>eq|ne)[ \t]+(?P=reg)\n)"
    r"(?P<spill>[ \t]+movem\.l[ \t]+(?P<saved>%d[0-7]),[ \t]*\(\d+,%sp\)\n)?"
    r"(?P<copy>[ \t]+move\.[bwl][ \t]+(?P<src>%d[0-7]),[ \t]*(?P<dst>%d[0-7])\n)"
    r"(?=[ \t]+b(?P=cond)[ \t]+\.LBB\d+_\d+[ \t]*$)", re.M)


def preserve(text):
    def fix(m):
        if m["reg"] in (m["src"], m["dst"]) or m["saved"]==m["dst"]:
            return m[0]
        return m["copy"] + m["test"] + m["set"] + (m["spill"] or "")
    text = _PAIR.sub(fix, text)
    # A byte spill cannot use MOVEM. Place an independent spill before OR
    # so a branch on a boolean disjunction still sees its own Z flag.
    spill = re.compile(
        r"^(?P<test>[ \t]+or\.b[ \t]+%d[0-7],[ \t]*(?P<dst>%d[0-7])\n)"
        r"(?P<store>[ \t]+move\.b[ \t]+(?P<src>%d[0-7]),[ \t]*\(\d+,%sp\)\n)"
        r"(?=[ \t]+b(?:ne|eq)[ \t]+\.LBB\d+_\d+[ \t]*$)", re.M)
    text = spill.sub(lambda m: m[0] if m["dst"] == m["src"]
                     else m["store"] + m["test"], text)

    # A repeated camera predicate may have two non-flag-setting saves
    # before the copy. Only move a register copy independent of the OR
    # and both saves, and only in the known high/low projection select.
    camera = re.compile(
        r"^(?P<test>[ \t]+or\.w[ \t]+(?P<a>%d[0-7]),[ \t]*(?P<b>%d[0-7])\n"
        r"[ \t]+movem\.l[ \t]+(?P=b),[ \t]*\(\d+,%sp\)\n"
        r"[ \t]+movem\.l[ \t]+(?P=a),[ \t]*\(\d+,%sp\)\n)"
        r"(?P<copy>[ \t]+move\.l[ \t]+(?P<src>%d[0-7]),[ \t]*(?P<dst>%d[0-7])\n)"
        r"(?=[ \t]+beq[ \t]+(?P<hi>\.LBB\d+_\d+)\n"
        r"[ \t]+moveq[ \t]+#40, (?P=a)\n[ \t]+bra[ \t]+\.LBB\d+_\d+\n"
        r"(?P=hi):\n[ \t]+moveq[ \t]+#124, (?P=a)$)", re.M)
    def reorder(m):
        if {m["src"], m["dst"]} & {m["a"], m["b"]}:
            return m[0]
        return m["copy"] + m["test"]
    return camera.sub(reorder, text)


if __name__ == "__main__":
    sample = "\tsub.l\t#2, %d2\n\tseq\t%d2\n\tmove.w\t%d7, %d1\n\tbeq\t.LBB43_8\n"
    fixed = preserve(sample)
    assert fixed.startswith("\tmove.w") and fixed == preserve(fixed)
    for x, y in (("%d7", "%d2"), ("%d1", "%d2"), ("beq", "bne"), ("%d7", "(%a1)")):
        unsafe = sample.replace(x, y)
        assert preserve(unsafe) == unsafe
    spill = sample.replace("\tmove.w", "\tmovem.l\t%d7, (212,%sp)\n\tmove.w")
    assert preserve(spill).startswith("\tmove.w")
    danger = spill.replace("%d7, (", "%d1, (")
    assert preserve(danger)==danger
    disjunction = "\tor.b\t%d2, %d3\n\tmove.b\t%d1, (28,%sp)\n\tbne\t.LBB43_10\n"
    assert preserve(disjunction).startswith("\tmove.b")
    alias = disjunction.replace("%d1","%d3")
    assert preserve(alias)==alias
    print("PASS Scc / MOVE / Bcc")
    depth = ("\tor.w\t%d5, %d3\n\tmovem.l\t%d3, (104,%sp)\n"
             "\tmovem.l\t%d5, (216,%sp)\n\tmove.l\t%d0, %d2\n"
             "\tbeq\t.LBB45_4\n\tmoveq\t#40, %d5\n\tbra\t.LBB45_6\n"
             ".LBB45_4:\n\tmoveq\t#124, %d5\n")
    fixed = preserve(depth)
    assert fixed.startswith("\tmove.l") and preserve(fixed) == fixed
    for alias in ("%d3", "%d5"):
        for reg in ("%d0", "%d2"):
            overlap = depth.replace(reg, alias)
            assert preserve(overlap) == overlap
    unknown = depth.replace("#124", "#32")
    assert preserve(unknown) == unknown
    print("PASS projection depth")
