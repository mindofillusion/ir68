import unittest
from raytree68 import emit_tree


class Rays(unittest.TestCase):
    def test_domain(self):
        for args in ((1,8),(129,8),(4,5),(3,2),(128,512)):
            with self.assertRaises(ValueError):
                emit_tree(*args)

    def test_branches(self):
        for count in (2,3,7,16,63,80,127,128):
            for stride in (4,8,12):
                lines=emit_tree(count,stride).splitlines()
                labels={v[:-1]:i+1 for i,v in enumerate(lines) if v.endswith(":")}
                for first in range(1,count):
                    pc=0
                    while lines[pc].startswith(" move.w "):
                        mid=int(lines[pc+1].split()[1].split("(")[0])//stride
                        self.assertEqual(lines[pc+3],f" muls.w {mid*stride+2}(%a1),%d3")
                        pc=labels[lines[pc+6].split()[1]] if mid < first else pc+7
                    self.assertEqual(lines[pc],f" moveq #{first},%d2")
                    self.assertEqual(lines[pc+1]," rts")


if __name__=="__main__":
    unittest.main()

