"""Scénarios différés du profil 2D. Le pilote indices.py impose le banc SER5."""
import unittest
from unittest.mock import patch
from pathlib import Path
import flags68 as flags

class Profil2D(unittest.TestCase):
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

