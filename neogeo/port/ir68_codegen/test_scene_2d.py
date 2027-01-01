"""Scénarios différés du profil 2D. Le pilote indices.py impose le banc SER5."""
import unittest
from unittest.mock import patch
from pathlib import Path
import flags68 as flags

class Profil2D(unittest.TestCase):
    # Le dernier MOVEM doit partir car sa moitié haute recouvre un octet.
    # Il libère ainsi les deux octets qui manquaient au premier MOVEM.
    mixed = """fn:
 suba.l #40, %sp
 move.b %d3, (20,%sp)
 move.b (20,%sp), %d1
 movem.l %d0, (20,%sp)
 movem.l %d1, (22,%sp)
 move.b %d3, (24,%sp)
 movem.l (20,%sp), %d4
 movem.l (22,%sp), %d5
 move.l (44,%sp), %d0
 adda.l #40, %sp
 rts
.Lfunc_end0:
"""

    def test_mixed_slot_reuses_released_space(self):
        fixed, sites = flags.spills(self.mixed)
        self.assertEqual(sites, [22])
        self.assertEqual(fixed.count('(20,%sp)'), 4)
        self.assertEqual(fixed.count('(40,%sp)'), 2)
        self.assertEqual(fixed.count('#44, %sp'), 2)
        self.assertIn('move.l (48,%sp), %d0', fixed)
        self.assertEqual(flags.spills(fixed), (fixed, []))

    def test_long_chain_keeps_pure_spills_separate(self):
        asm = self.mixed.replace(' move.b %d3, (24,%sp)',
            ' movem.l %d2, (24,%sp)\n movem.l (24,%sp), %d6\n move.b %d3, (26,%sp)')
        fixed, sites = flags.spills(asm)
        self.assertEqual(sites, [22, 24])
        self.assertEqual(fixed.count('#48, %sp'), 2)
        self.assertEqual(fixed.count('(20,%sp)'), 4)

    def test_mixed_slot_requires_proof(self):
        for extra in ('move.b %d6, (23,%sp)', 'movem.l %d4-%d6, (12,%sp)',
                      'lea (18,%sp), %a1', 'move.b (12,%sp,%d0), %d1'):
            with self.subTest(extra=extra):
                asm = self.mixed.replace(' adda.l', ' '+extra+'\n adda.l')
                self.assertEqual(flags.spills(asm)[1], [20, 22])

    def test_two_mixed_slots_are_not_mutually_eliminated(self):
        asm = self.mixed.replace(' movem.l %d1, (22,%sp)',
            ' move.b %d3, (22,%sp)\n movem.l %d1, (22,%sp)')
        self.assertEqual(flags.spills(asm)[1], [20, 22])

    def test_byte_before_word_spills(self):
        asm = """fn:
 suba.l #40, %sp
 move.b %d3, (20,%sp)
 move.b (20,%sp), %d1
 movem.l %d0, (20,%sp)
 movem.l %d1, (22,%sp)
 movem.l (20,%sp), %d4
 movem.l (22,%sp), %d5
 adda.l #40, %sp
 rts
.Lfunc_end0:
"""
        fixed, sites = flags.spills(asm)
        self.assertEqual(sites, [20])
        self.assertIn('movem.l %d0, (40,%sp)', fixed)
        self.assertIn('movem.l (40,%sp), %d4', fixed)
        self.assertEqual(flags.spills(fixed)[1], [])
        later = asm.replace(' rts', ' move.b %d0, (20,%sp)\n rts')
        self.assertEqual(flags.spills(later)[1], [])

    def test_spill_before_borrowed_word(self):
        asm = """fn:
 suba.l #40, %sp
 move.w %d1, (22,%sp)
 lea (22,%sp), %a1
 movem.l %d2, (20,%sp)
 movem.l (20,%sp), %d3
 adda.l #40, %sp
 rts
.Lfunc_end0:
"""
        fixed, sites = flags.spills(asm)
        self.assertEqual(sites, [20])
        self.assertIn('lea (22,%sp), %a1', fixed)
        self.assertIn('movem.l (40,%sp), %d3', fixed)
        self.assertEqual(flags.spills(asm.replace(' lea (22,%sp), %a1', ''))[1], [])

    def test_namespace_et_symbole(self):
        for ir in ('%"ir68_2d::sprite::Tile" = type { i16 }',
                   'declare void @_ZN7ir68_2d6sprite10horizontal17h0000E()',
                   'source_filename = "ir68_2d.abcdef-cgu.0"',
                   "; ModuleID = 'ir68_2d.abc-cgu.0'"):
            with self.subTest(ir=ir):
                self.assertTrue(flags.scene_2d(ir))

    def test_pas_de_selection_par_chemin(self):
        for ir in ('; chemin /tmp/ir68_2d/essai.rs','%"autre_ir68_2d::Tuile" = type { i16 }',
                   'source_filename = "ir68_2d_extra.01"', 'declare void @ir68_2d_log()'):
            with self.subTest(ir=ir):
                self.assertFalse(flags.scene_2d(ir))

    def test_arguments(self):
        for args in (['--extern','ir68_2d=libs/lib.rlib'],['--extern=ir68_2d=abc'],
                     ['--extern','ir68_2d'],['--crate-name=ir68_2d'],
                     ['--crate-name','ir68_2d']):
            with self.subTest(args=args):
                self.assertTrue(flags.scene_2d('',args))

    def test_arguments_voisins(self):
        for args in (['--extern','ir68_2d_x=libs/lib.rlib'],['--extern=jeu=ir68_2d'],
                     ['--cfg','ir68_2d'],['--extern'],['--crate-name','ir68_3d']):
            with self.subTest(args=args):
                self.assertFalse(flags.scene_2d('',args))

    def test_scene_liee_aux_deux_bibliotheques(self):
        ir=Path('scene26.ll').read_text()
        self.assertIn('ir68_3d',ir)
        self.assertTrue(flags.scene_2d(ir))

    def test_ordre(self):
        asm=Path('scene26.s').read_text()
        clean,sites=flags.spills(asm)
        protected,branches=flags.protect(clean)
        self.assertTrue(sites)
        self.assertEqual(flags.prepare_assembly(asm),(protected,sites,branches))

    def test_objet_stable(self):
        with patch.object(flags,'assemble_prepared') as emit:
            self.assertEqual(flags.assemble_3d('    rts\n',b'',None),(None,[]))
            emit.assert_not_called()
            emit.return_value=b'code'
            self.assertEqual(flags.assemble_3d('    rts\n',b'',None,True),(b'code',[]))
            emit.assert_called_once_with('    rts\n',b'',None)

    def test_btst_unique(self):
        text=('    btst %d0, %d1\n    beq .LBB1_2\n.LBB1_2:\n    rts\n'
              '    .ident "rustc version 1.85.1 (4eb161250 2025-03-15)"\n')
        with patch.object(flags,'assemble_prepared',return_value=b'code') as emit:
            code,branches=flags.assemble_3d(text,b'',None)
            self.assertEqual(code,b'code')
            self.assertEqual(len(branches),1)
            emit.assert_called_once_with(text.replace('beq','bne'),b'',None)

