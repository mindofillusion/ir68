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
    return spill.sub(lambda m: m[0] if m["dst"] == m["src"]
                     else m["store"] + m["test"], text)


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
