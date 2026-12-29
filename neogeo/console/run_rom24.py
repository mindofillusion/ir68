"""Exécuter le code lié sur le cœur M68000 d'Unicorn dans l'atelier SER5."""
import os
from pathlib import Path
import struct
import unittest

from elf68 import link
from test_elf68 import assemble, HEAD
from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN
from unicorn.m68k_const import (UC_CPU_M68K_M68000, UC_M68K_REG_A7, UC_M68K_REG_D0,
                               UC_M68K_REG_D1, UC_M68K_REG_PC, UC_M68K_REG_SR)


class Execution(unittest.TestCase):
    def execute(self, obj, entry, args=b"", counter=0):
        image, info = link(obj)
        cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
        cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
        cpu.mem_map(0, 0x110000)
        cpu.mem_write(0x1000, image)
        sp, stop = 0x108000, 0x400
        cpu.mem_write(sp, struct.pack(">I", stop)+args)
        cpu.reg_write(UC_M68K_REG_SR, 0x2000)
        cpu.reg_write(UC_M68K_REG_A7, sp)
        cpu.reg_write(UC_M68K_REG_D0, counter)
        cpu.emu_start(info["symboles"][entry], stop, count=128)
        self.assertEqual(cpu.reg_read(UC_M68K_REG_PC), stop)
        self.assertEqual(cpu.reg_read(UC_M68K_REG_A7), sp+4)
        return cpu.reg_read(UC_M68K_REG_D0), cpu.reg_read(UC_M68K_REG_D1)

    def test_return_and_condition(self):
        obj = assemble(HEAD + """
__ir68_branch_call:
    bsr.w target
    addq.l #1,%d0
    rts
ir68_frame:
    tst.l %d0
__ir68_branch_cond:
    bne.s target
    moveq #7,%d0
    rts
.section .rodata.gap,"a"
    .space 40000
.section .text.end,"ax"
target:
    moveq #41,%d0
    rts
""")
        self.assertEqual(self.execute(obj, "ir68_init")[0], 42)
        self.assertEqual(self.execute(obj, "ir68_frame", counter=0)[0], 7)
        self.assertEqual(self.execute(obj, "ir68_frame", counter=1)[0], 41)

    def test_dbra(self):
        obj = assemble(HEAD + """
ir68_frame:
__ir68_branch_count:
    dbra %d0,target
    moveq #7,%d1
    rts
.section .rodata.gap,"a"
    .space 40000
.section .text.end,"ax"
target:
    moveq #9,%d1
    rts
""")
        self.assertEqual(self.execute(obj, "ir68_init", counter=1), (0, 9))
        self.assertEqual(self.execute(obj, "ir68_init", counter=0), (65535, 7))

    def test_table(self):
        obj = Path(os.environ["IR68_ROM24_OBJECT"]).read_bytes()
        for base, frame, expected in [(0x21000, 0, 0x21000), (0x21000, 1, 0x21080),
                                       (0x21000, 2, 0x21100), (0x33000, 3, 0x33080),
                                       (0xffff80, 1, 0xffffffff), (0, 4, 0xffffffff),
                                       (0x1000000, 0, 0xffffffff), (0, 65535, 0xffffffff)]:
            with self.subTest(base=base, frame=frame):
                args = struct.pack(">II", base, frame)
                self.assertEqual(self.execute(obj, "tile_address", args)[0], expected)


if __name__ == "__main__":
    unittest.main()
