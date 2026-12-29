"""Régression des spécialisations FPS sur l'objet Rust non spécialisé du projet."""
import os,sys,struct,unittest
from pathlib import Path
from unittest.mock import patch
from object51 import Object
import basis68,fps68,nearest68

class VerifiedFPS(unittest.TestCase):
    def candidates(self):
        programs=Object(self.source).names
        points=[m for m in (basis68,nearest68) if '.text.'+m.NAME in programs]
        self.assertTrue(points,"Noyau de rotation ou de tri absent")
        for module in (*points,fps68):
            obj=Object(self.source)
            ix=obj.names.index('.text.'+module.NAME)
            ri,=[j for j,h in enumerate(obj.sh) if h[1]==4 and h[7]==ix]
            yield module,obj,ix,ri

    def test_selected(self):
        for mod,obj,ix,ri in self.candidates():
            report=mod.specialize(obj,mod.NAME)
            self.assertTrue(report)
            out=Object(bytes(obj.raw))
            self.assertEqual(len(out.contents(ix)),report['after'])
            self.assertEqual(len(out.contents(ri)),0)
            self.assertLess(report['checks']['cycles_selected'],report['checks']['cycles_rust'])

    def test_generic_opt_out(self):
        with patch.dict(os.environ,{'IR68_FPS_GENERIC':'1'}):
            for mod,obj,_,_ in self.candidates():
                self.assertIsNone(mod.specialize(obj,mod.NAME))
                self.assertEqual(obj.raw,self.source)

    def test_unknown_body(self):
        for mod,obj,ix,_ in self.candidates():
            obj.raw[obj.sh[ix][4]+1]^=1
            prev=bytes(obj.raw)
            self.assertIsNone(mod.specialize(obj,mod.NAME))
            self.assertEqual(obj.raw,prev)

    def test_grid_mask(self):
        for mod,obj,_,ri in self.candidates():
            if mod!=fps68:continue
            links=list(struct.iter_unpack('>IIi',obj.contents(ri)))
            (t,off),=[(t,a) for p,t,a in links if p==max(e[0] for e in links)]
            sec=obj.syms[obj.sh[ri][6]][t>>8][1]
            obj.raw[obj.sh[sec][4]+off+31]^=1
            prev=bytes(obj.raw)
            self.assertIsNone(mod.specialize(obj,mod.NAME))
            self.assertEqual(obj.raw,prev)

    def test_other_constant(self):
        for mod,obj,_,ri in self.candidates():
            if mod!=fps68:continue
            links=list(struct.iter_unpack('>IIi',obj.contents(ri)))
            (j,t,off),=[(j,t,a) for j,(p,t,a) in enumerate(links) if p==max(e[0] for e in links)]
            sec=obj.syms[obj.sh[ri][6]][t>>8][1]
            wrong=0 if off else 32
            struct.pack_into('>i',obj.raw,obj.sh[ri][4]+12*j+8,wrong)
            prev=bytes(obj.raw)
            self.assertIsNone(mod.specialize(obj,mod.NAME))
            self.assertEqual(obj.raw,prev)

    def test_wrong_addend(self):
        for mod,obj,_,ri in self.candidates():
            struct.pack_into('>i',obj.raw,obj.sh[ri][4]+8,4)
            prev=bytes(obj.raw)
            self.assertIsNone(mod.specialize(obj,mod.NAME))
            self.assertEqual(obj.raw,prev)

if __name__=='__main__':
    VerifiedFPS.source=Path(sys.argv.pop(1)).read_bytes()
    unittest.main()
