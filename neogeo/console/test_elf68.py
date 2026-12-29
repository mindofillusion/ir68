"""Essais de liaison sur de vrais objets GNU ELF32 m68k. Exécution sur SER5."""
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest

from elf68 import absolute_word, link


HEAD = """
.section .text.head,"ax"
.global ir68_init,ir68_frame
ir68_init:
"""
TAIL = """
ir68_frame:
    rts
.section .rodata.gap,"a"
    .space {gap}
.section .text.tail,"ax"
.global target
target:
    rts
"""


def assemble(source):
    with tempfile.TemporaryDirectory() as tmp:
        obj = Path(tmp) / "probe.o"
        subprocess.run([os.environ.get("IR68_AS", "m68k-linux-gnu-as"),
                        "-m68000", "--pcrel", "-o", obj, "-"],
                       input=source.encode(), check=True)
        return obj.read_bytes()


def build(body, gap=4):
    return link(assemble(HEAD + body + TAIL.format(gap=gap)))


def word(data, p):
    return struct.unpack_from(">h", data, p)[0]


class Link(unittest.TestCase):
    def test_direct_and_shared(self):
        body = """
__ir68_branch_call:
    bsr.w target
__ir68_branch_cond:
    bne.s target
__ir68_branch_loop:
    dbra %d0,target
"""
        data, info = build(body)
        self.assertEqual(data[:12].hex(), "6100000e660a51c800084e75")
        self.assertEqual(info["placement"]["octets"], 0)
        data, info = build(body, 40000)
        self.assertEqual(data[:12].hex(), "6100000e660a51c800084e75")
        self.assertEqual(data[12:18].hex(), "600000084ef9")
        dest = info["symboles"]["target"]
        self.assertEqual(int.from_bytes(data[18:22], "big"), dest)
        self.assertEqual(dest, 0x1000+22+40000)
        layout = info["placement"]
        self.assertEqual({s["relais"] for s in layout["sites"]}, {0x1010})
        self.assertEqual(layout["octets"], 10)
        self.assertEqual(layout["passes"], 2)

    def test_backward(self):
        source = HEAD + """
    rts
.section .rodata.gap,"a"
    .space 42000
.section .text.tail,"ax"
ir68_frame:
__ir68_branch_back:
    bra.w ir68_init
"""
        data, info = link(assemble(source))
        self.assertEqual(data[-14:].hex(), "60000006600000084ef900001000")
        self.assertEqual(info["placement"]["sites"][0]["cible"], 0x1000)

    def test_multiple_targets_and_initial_ram(self):
        body = """
__ir68_branch_first:
    beq.w target
__ir68_branch_second:
    bsr.w target+2
"""
        source = HEAD + body + TAIL.format(gap=40000) + """
    rts
.data
    .long target
"""
        data, info = link(assemble(source))
        sites = info["placement"]["sites"]
        self.assertEqual(sites[1]["relais"]-sites[0]["relais"], 6)
        for site in sites:
            pos = site["relais"]-0x1000
            self.assertEqual(data[pos:pos+6], b"\x4e\xf9" + site["cible"].to_bytes(4,"big"))
        self.assertEqual(info["initial"]-0x1000, len(data)-4)
        self.assertEqual(int.from_bytes(data[-4:], "big"), info["symboles"]["target"])

    def test_cascade(self):
        # L'ajout d'un premier relais entre l'appel et near le déplace de 10 octets.
        source = HEAD + """
__ir68_branch_short:
    bne.s near
__ir68_branch_far:
    bsr.w target
ir68_frame:
    rts
.section .rodata.pad,"a"
    .space 120
.section .text.near,"ax"
near:
    rts
.section .rodata.hole,"a"
    .space 40000
.section .text.tail,"ax"
target:
    rts
"""
        data, info = link(assemble(source))
        self.assertEqual(info["placement"]["passes"], 3)
        self.assertEqual(info["placement"]["octets"], 16)
        self.assertEqual(data[1]+2, 18)
        self.assertEqual(word(data, 4)+4, 12)

    def test_pc8_zero(self):
        source = HEAD + """
__ir68_branch_zero:
    bra.s ir68_frame
.section .text.next,"ax"
ir68_frame:
    rts
"""
        data, _ = link(assemble(source))
        self.assertEqual(data.hex(), "6004600000084ef90000100c4e75")

    def test_unmarked_data(self):
        # Une donnée précédée de 0x6100 n'est pas forcément un BSR.
        body = "    .word 0x6100\n    .word target-.\n"
        data, info = build(body)
        self.assertEqual(data[:4].hex(), "61000008")
        self.assertNotIn("placement", info)
        with self.assertRaisesRegex(ValueError, "hors portée"):
            build(body, 40000)

    def test_invalid_sites(self):
        for body, why in [
            ("__ir68_branch_x:\n nop\n .word target-.", "opcode"),
            ("__ir68_branch_x:\n nop", "sans relocalisation"),
            ("__ir68_branch_x:\n bsr.w target+1", "cible"),
            ("__ir68_branch_x:\n bne.s target\n .space 128", "relais hors portée"),
            ("__ir68_branch_x:\n bra.w target\n .space 32768", "relais hors portée"),
            ("__ir68_absw_x:\n .long target", "type de relocalisation"),
        ]:
            with self.subTest(body=body), self.assertRaisesRegex(ValueError, why):
                build(body, 40000)

    def test_signed_limits_and_alignment(self):
        for op, gap, expected in (("bra.s", 124, 126), ("bra.w", 32762, 32766)):
            data, info = build(f"__ir68_branch_bound:\n {op} target", gap)
            self.assertEqual(info["placement"]["octets"], 0)
            self.assertEqual(data[1] if op == "bra.s" else word(data, 2), expected)
            _, info = build(f"__ir68_branch_bound:\n {op} target", gap+2)
            self.assertEqual(info["placement"]["octets"], 10)
        source = HEAD + """
__ir68_branch_align:
    bsr.w target
ir68_frame:
    rts
.section .rodata.gap,"a"
    .space 40000
.section .text.end,"ax"
    .balign 64
target:
    rts
"""
        data, info = link(assemble(source))
        site = info["placement"]["sites"][0]
        self.assertEqual(site["cible"] % 64, 0)
        self.assertEqual(data[site["cible"]-0x1000:][:2].hex(), "4e75")

    def test_absw(self):
        self.assertEqual(absolute_word(32767), 32767)
        for base in (0xff8000, 0xffff8000, -32768):
            self.assertEqual(absolute_word(base), 0x8000)
        for bad in (0x8000, 0xffff, 0xff7fff, -32769, 0x1000000):
            with self.assertRaises(ValueError):
                absolute_word(bad)
        data, _ = build("__ir68_absw_ptr:\n .word target")
        self.assertEqual(word(data, 0), 0x1008)
        with self.assertRaisesRegex(ValueError, "absolu court"):
            build("__ir68_absw_ptr:\n .word target", 40000)
        data, _ = build(" .word target", 40000)
        self.assertEqual(int.from_bytes(data[:2], "big"), 0x1004+40000)


if __name__ == "__main__":
    unittest.main()
