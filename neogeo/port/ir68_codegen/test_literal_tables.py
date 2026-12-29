import unittest
from stack_words import check_stack_words

def pair(width):
    line='define void @choose(i32 %i) {\n  %arr = alloca ['+str(width*4)+' x i8], align 2\n'
    k='i'+str(width*8)
    for i in range(4):
        line+=f'  %p{i} = getelementptr inbounds i8, ptr %arr, i32 {i*width}\n  store {k} {i}, ptr %p{i}, align 1\n'
    line+=f'  %r = getelementptr inbounds {k}, ptr %arr, i32 %i\n  %x = load {k}, ptr %r, align 1\n}}\n'
    code='choose:\n'
    if width==1:
        for i in range(3,-1,-1):code+=f'  move.b #{i}, ({6+i},%sp)\n'
    else:
        code+='  move.l #131075, (10,%sp)\n  move.l #1, (6,%sp)\n'
    return line,code+('  move.b (6,%sp), %d0\n' if width==1 else '  move.w (6,%sp), %a0\n')+'.Lfunc_end7:\n'

class Tables(unittest.TestCase):
    def test_bytes(self):
        with self.assertRaisesRegex(ValueError,'initialisation'):check_stack_words(*pair(1))
    def test_words(self):
        with self.assertRaisesRegex(ValueError,'initialisation'):check_stack_words(*pair(2))
    def test_indexed(self):
        ir,s=pair(1)
        check_stack_words(ir,s.replace('(6,%sp), %d0','(6,%sp,%d2), %d0'))
    def test_static_index(self):
        ir,s=pair(2)
        check_stack_words(ir.replace('i32 %i\n','i32 0\n'),s)
    def test_other_values(self):
        ir,s=pair(1)
        check_stack_words(ir,s.replace('#3,','#9,'))
    def test_another_function(self):
        ir,s=pair(1)
        check_stack_words(ir,s.replace('choose','other'))
if __name__=='__main__':unittest.main()
