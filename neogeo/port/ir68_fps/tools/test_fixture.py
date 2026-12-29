"""Tests de géométrie sans données de jeu. Lancer sur SER5 dans ce dossier."""
from fixture import Surface,view,project,bake
import unittest,struct

class TestFixture(unittest.TestCase):
    def test_middle(self):
        for z in range(1,4096):
            v=view(z,focal=219,horizon=92,eye=128,room=256)
            self.assertEqual(v.ceiling+v.ground,184)
            self.assertEqual(v.ground,92+round(28032/z))
            self.assertEqual(v.wall_eighths,round(224256/z))
            self.assertEqual(v.floor_factor,v.ceiling_factor)
    def test_off_center(self):
        for z in range(1,4096):
            v=view(z,focal=219,horizon=92,eye=96,room=256)
            self.assertEqual(v.ceiling,92-round(35040/z))
            self.assertEqual(v.ground,92+round(21024/z))
            self.assertEqual(v.wall_eighths,round(224256/z))
    def test_uniform_zoom(self):
        item=Surface(False,104,76,0,16,tuple(range(13)))
        for z in range(16,3000):
            v=view(z,focal=219,horizon=92,eye=128,room=256)
            n,_,_,_,zoom,w,_,h=project(v,item,184)
            if not n:
                self.assertLessEqual(v.ceiling+round(16644/z),0)
                continue
            self.assertEqual(w,round(22776/z))
            self.assertEqual(zoom+1,h)
            self.assertEqual(h,round(16644/z))
            self.assertTrue(1<=n<=12 and 16*n>=w)
    def test_pair(self):
        planes=[view(max(z,1),focal=219,horizon=92,eye=128,room=256) for z in range(4096)]
        a=Surface(False,104,76,0,16,tuple(range(13)))
        b=Surface(True,180,0,180,4,(0,)*10+(10,))
        out=bytearray(131072)
        bake(out,0,[a,b],planes,viewport=184)
        for z in range(16,3000):
            above=struct.unpack_from('>8H',out,16*z)
            below=struct.unpack_from('>8H',out,65536+16*z)
            if above[0] and below[0]:
                self.assertEqual((1008-(above[3]>>7)-(below[3]>>7)+below[7]//2)%512,184)
if __name__=='__main__':unittest.main()
