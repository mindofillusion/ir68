"""Régressions du noyau de murs et isolation du journal des ports vidéo."""
from pathlib import Path
import os, struct, sys, tempfile, subprocess, unittest
from unittest.mock import patch
from object51 import Object
from verify68 import Mismatch,run
import wall68 as wall


class WallKernel(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        global wall
        import hashlib, indexed68, wall68
        wall=wall68
        obj=Object(cls.raw)
        cls.idx=obj.names.index('.text.'+wall.NAME)
        cls.src=obj.contents(cls.idx)
        if hashlib.sha256(cls.src).hexdigest() in indexed68.DIGESTS:
            wall=indexed68
        with tempfile.TemporaryDirectory() as td:
            out=Path(td)/'wall.bin'
            subprocess.run([os.environ.get('IR68_VASM','./vasmm68k_mot'),'-quiet',
                '-m68000','-Fbin','-o',out,Path(wall.__file__).with_suffix('.s')],check=True)
            cls.kernel=out.read_bytes()

    def test_selected(self):
        obj=Object(self.raw)
        result=wall.specialize(obj,wall.NAME)
        self.assertEqual(Object(bytes(obj.raw)).contents(self.idx),self.kernel)
        stats=result['checks']
        self.assertGreater(stats['port_words'],150000)
        self.assertLess(stats['cycles_selected'],stats['cycles_rust'])

    def test_fallback(self):
        obj=Object(self.raw)
        with patch.dict(os.environ,{'IR68_FPS_GENERIC':'1'}):
            self.assertIsNone(wall.specialize(obj,wall.NAME))
        self.assertIsNone(wall.specialize(obj,wall.NAME+'_alt'))
        self.assertEqual(obj.raw,self.raw)

    def test_unknown_object(self):
        obj=Object(self.raw)
        obj.raw[obj.sh[self.idx][4]+2]^=1
        before=bytes(obj.raw)
        self.assertIsNone(wall.specialize(obj,wall.NAME))
        self.assertEqual(obj.raw,before)

    def test_relocation(self):
        obj=Object(self.raw)
        j=next(i for i,s in enumerate(obj.sh) if s[1]==4)
        struct.pack_into('>I',obj.raw,obj.base+40*j+28,self.idx)
        obj=Object(bytes(obj.raw))
        before=bytes(obj.raw)
        self.assertIsNone(wall.specialize(obj,wall.NAME))
        self.assertEqual(obj.raw,before)

    def test_dark_palette_carry(self):
        # OR.W D1,D2 au lieu de ADD.W D1,D2 échoue si le matériau est >= 16.
        add=bytes.fromhex('d441')
        self.assertEqual(self.kernel.count(add),1)
        with self.assertRaisesRegex(Mismatch,'Transferts SCB'):
            wall.audit(self.src,self.kernel.replace(add,bytes.fromhex('8441')))

    def test_wrong_port_and_cleanup(self):
        bad=self.kernel.replace(bytes.fromhex('003c0002'),bytes.fromhex('003c0000'),1)
        with self.assertRaisesRegex(Mismatch,'Transferts SCB'):
            wall.audit(self.src,bad)
        self.check_ports_closed()

    def check_ports_closed(self):
        ram=bytearray(0x110000)
        ram[0x1000:0x1008]=bytes.fromhex('33c0 003c0002 4e75')
        sp=0x10fe80
        struct.pack_into('>I',ram,sp,0x600)
        with self.assertRaisesRegex(Mismatch,'rejet 4'):
            run(ram,[0]*15+[sp],0x1000,0x600,0x100000,0x100002,sp-512)

    def test_wrong_height(self):
        bad=self.kernel.replace(bytes.fromhex('c010'),bytes.fromhex('c011'),1)
        with self.assertRaisesRegex(Mismatch,'Hauteurs'):
            wall.audit(self.src,bad)

    def test_long_write(self):
        # L'écriture longue ne peut pas se faire passer pour deux mots du journal.
        with self.assertRaisesRegex(Mismatch,'rejet 10'):
            wall.audit(self.src,bytes.fromhex('23c0 003c0000 4e75'))
        self.check_ports_closed()

    def test_trace_limit(self):
        with self.assertRaisesRegex(Mismatch,'rejet 9'):
            wall.audit(self.src,bytes.fromhex('33c0 003c0002 60f8'))
        self.check_ports_closed()


if __name__=='__main__':
    WallKernel.raw=Path(sys.argv.pop(1)).read_bytes()
    unittest.main()

