"""Sélection de l'orientation de trois points projetés transmis par valeur.

L'ABI C m68k passe chaque couple de mots sur la pile, X en premier.
Le schéma accepte seulement les trois chargements et le calcul pur qui
aboutit au choix entre zéro et une constante positive. Les différences
s'enroulent à 16 bits comme dans le code LLVM reconnu.
"""
from lower import check,operands


def orientation(f):
    args=list(f.arguments)
    check(len(args)==3 and all(str(a.type)=='ptr' for a in args))
    header = str(f).split('{',1)[0].splitlines()[-1]
    check(header.startswith('define dso_local ') and 'cc ' not in header and
          '...' not in header and ' i32 @' in header)
    check(header.count('byval([4 x i8]) align 2 dereferenceable(4)')==3)
    check(len(list(f.blocks))==1)
    ins=list(next(f.blocks).instructions)
    check(len(ins)==19)
    expr=dict(zip(args,('a','b','c')))
    for q in ins:
        op=q.opcode
        params=[]
        for p in operands(q):
            if p in expr:
                params.append(expr[p])
            elif p.value_kind.name=='constant_int' and str(p.type)=='i32':
                params.append(p.get_constant_value())
            else:
                check(p.value_kind.name=='function' and p.name=='ir68_mul16')
                params.append('ir68_mul16')
        if op=='load':
            check('load i32, ptr ' in str(q) and 'align 2' in str(q))
        elif op=='call':
            check('call noundef i32 @ir68_mul16(' in str(q))
        elif op=='icmp':
            check('icmp slt i32 ' in str(q))
        else:
            check(op in ('and','sub','ashr','shl','ret','select'))
        if op not in ('icmp','ret'):check(str(q.type)=='i32')
        expr[q]=(op,*params)
    a,b,c=[('load',p)for p in 'abc']
    def hi(p):return ('ashr',('sub',p,('and',a,0xffff0000)),16)
    def lo(p):return ('ashr',('shl',('sub',p,a),16),16)
    def mul(x,y):return ('call',x,y,'ir68_mul16')
    flag=('icmp',mul(hi(b),lo(c)),mul(lo(b),hi(c)))
    check(ins[-1].opcode=='ret' and ins[-2].opcode=='select')
    value=expr[ins[-2]][-1]
    check(type(value) is int and 0<value<=0x7fffffff)
    check(expr[ins[-1]]==('ret',('select',flag,0,value)))
    # D0, D1 et A0 sont volatils. CMP.L préserve le test signé même
    # quand la soustraction des deux produits déborderait.
    return ['move.w 8(sp),d0','sub.w 4(sp),d0',
            'move.w 14(sp),d1','sub.w 6(sp),d1','muls.w d1,d0',
            'movea.l d0,a0',
            'move.w 10(sp),d0','sub.w 6(sp),d0',
            'move.w 12(sp),d1','sub.w 4(sp),d1','muls.w d1,d0',
            'cmp.l a0,d0','bgt.s .hidden',
            ('moveq' if value<=127 else 'move.l')+f' #{value},d0','rts',
            '.hidden:','moveq #0,d0','rts']

