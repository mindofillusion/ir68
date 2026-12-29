"""Propagation d'intervalles sur les valeurs SSA, et spécialisation de matrices."""
from lower import check,operands,narrow
from vectors import match,mirror_code
from itertools import product

def arithmetic(f):
    args=list(f.arguments)
    header=str(f).split('{',1)[0]
    check(len(args) in (2,3) and 'define dso_local ' in header and
          'cc ' not in header and '...' not in header and
          header.count('i16 noundef signext %')==len(args) and 'i32 @' in header)
    blocks=list(f.blocks)
    check(len(blocks)==1)
    ins=list(blocks[0].instructions)
    check(len(ins) in (8,10) and ins[-1].opcode=='ret')
    nodes={v:v for v in ins}
    def op(q,name,ty):
        check(q in nodes and nodes[q].opcode==name and str(q.type)==ty)
        return operands(nodes[q])
    def immediate(v,name,ty='i16'):
        a,b=op(v,name,ty)
        check(b.value_kind.name=='constant_int')
        return a,b.get_constant_value()
    def axis(q,reg):
        v,=op(q,'sext','i32')
        x,n=immediate(v,'ashr')
        check(1<=n<=8 and x in args)
        return ([-32768>>n,32767>>n], [f'move.w {6+4*args.index(x)}(sp),{reg}',f'asr.w #{n},{reg}'])
    a,b=op(operands(ins[-1])[0],'sdiv','i32')
    den,=op(b,'zext','i32')
    v,bias=immediate(den,'or')
    z,mask=immediate(v,'and')
    check(z in args and 1<=bias<=bias|mask<=32767)
    # Les opérations non reconnues ne doivent jamais être perdues.
    check(all(q.opcode in ('ret','sdiv','mul','ashr','shl','sext','and','or','zext') for q in ins))
    check(a in nodes)
    if nodes[a].opcode=='mul':
        x,y=operands(nodes[a])
        ra,code=axis(x,'d0')
        rb,tmp=axis(y,'d1')
        code+=tmp+['muls.w d1,d0']
    else:
        x,n=immediate(a,'shl','i32')
        check(1<=n<=8)
        ra,code=axis(x,'d0')
        rb=[1<<n]*2
        code+=['ext.l d0',f'lsl.l #{n},d0']
    values=[x*y for x,y in product(ra,rb)]
    numerator=[min(values),max(values)]
    denominator=[bias,bias|mask]
    check(-2147483648<=min(values) and max(values)<=2147483647)
    values=[(-1 if x<0 else 1)*(abs(x)//y)for x,y in product(numerator,denominator)]
    check(min(values)>=-32768 and max(values)<=32767)
    code+=[f'move.w {6+4*args.index(z)}(sp),d1',f'andi.w #{mask},d1',
           f'ori.w #{bias},d1','divs.w d1,d0','ext.l d0','rts']
    return code,dict(left=ra,right=rb,numerator=numerator,denominator=denominator,
                     quotient=[min(values),max(values)])

def sparse_pair(f):
    # Le motif Rust valide l'ordre des produits, le décalage et l'arrondi du miroir.
    kind,_=match(f)
    check(kind=='mirror')
    code=['move.w -34(a6),d5','or.w -30(a6),d5','or.w -26(a6),d5',
          'or.w -22(a6),d5','bne.w dense57','sparse57:']
    for i in range(3):
        if i==1:
            code+=['move.w -28(a6),d4','muls.w d2,d4']
        else:
            code += [f'move.w {-24+i*2}(a6),d4','muls.w d3,d4',
                     f'move.w {-36+i*2}(a6),d0','muls.w d1,d0','add.l d0,d4']
        code+=narrow('d4',23)+['ext.l d4',f'move.l d4,{20+4*i}(a0)']
        if i!=1:
            code+=narrow('d0',23)+['add.w d0,d0','sub.w d0,d4','ext.l d4']
        code+=[f'move.l d4,{52+4*i}(a0)']
    return code+['bra.w end57','dense57:']+mirror_code(native=True)+['end57:']

