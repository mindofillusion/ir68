"""Régression de la sélection des plans. À lancer sur le banc autorisé."""
import os,sys,unittest,hashlib
from pathlib import Path
from unittest.mock import patch
import ground68
from object51 import Object

class Ground(unittest.TestCase):
    def setUp(self):
        self.obj=Object(self.source)
        self.index=self.obj.names.index('.text.'+ground68.NAME)

    def test_generic(self):
        with patch.dict(os.environ,{'IR68_FPS_GENERIC':'1'}):
            self.assertIsNone(ground68.specialize(self.obj,ground68.NAME))
            self.assertEqual(bytes(self.obj.raw),self.source)

    def test_unknown(self):
        self.obj.raw[self.obj.sh[self.index][4]]^=1
        data=bytes(self.obj.raw)
        self.assertIsNone(ground68.specialize(self.obj,ground68.NAME))
        self.assertEqual(bytes(self.obj.raw),data)

    def test_selection(self):
        src=self.obj.contents(self.index)
        digest=hashlib.sha256(src).hexdigest()
        result=ground68.specialize(self.obj,ground68.NAME)
        if digest not in ground68.DIGESTS:
            self.assertIsNone(result)
            self.assertEqual(bytes(self.obj.raw),self.source)
            self.skipTest('Objet inconnu, transfert Rust conservé '+digest)
        self.assertIsNotNone(result)
        stats=result['checks']
        self.assertEqual(stats['port_words'],256*580)
        self.assertEqual(len(stats['by_set']),2)
        for rust,selected in stats['by_set']:
            self.assertLess(selected,rust)
        self.assertLess(stats['cycles_selected'],stats['cycles_rust'])
        self.assertEqual(len(Object(bytes(self.obj.raw)).contents(self.index)),result['after'])

if __name__=='__main__':
    Ground.source=Path(sys.argv.pop(1)).read_bytes()
    unittest.main()
