"""Sélection de calculs signés dans l'IR vérifié de rustc, avant le lien."""
import re

class Keep(Exception):
    """Le schéma ne satisfait pas le contrat. Conserver la fonction LLVM."""

def check(ok):
    if not ok:
        raise Keep()

def operands(v):
    return list(v.operands)

def right(reg,n,size='l'):
    # Décalage immédiat MC68000 limité à huit positions.
    ops=[]
    while n:
        k=min(n,8)
        ops.append(f'asr.{size} #{k},{reg}')
        n-=k
    return ops

def narrow(reg,n):
    """Le consommateur ne lit que les 16 bits bas."""
    if 12 <= n < 16:
        k=16-n
        return ([f'add.l {reg},{reg}'] if k==1 else [f'lsl.l #{k},{reg}'])+[f'swap {reg}']
    if n>=16:
        return [f'swap {reg}']+right(reg,n-16,'w')
    return right(reg,n)

def scalar_terms(f, expand=False):
    """Reconnaître un ou deux produits i16 signés accumulés dans i32."""
    args=list(f.arguments)
    check((1 if expand else 2)<=len(args)<=4 and all(str(p.type)=='i16' for p in args))
    header=str(f).split('{',1)[0]
    check('define dso_local ' in header and 'cc ' not in header and
          header.count('i16 noundef signext %')==len(args) and '...' not in header)
    check(len(list(f.blocks))==1)
    inst=list(next(f.blocks).instructions)
    check(inst[-1].opcode=='ret' and all(q.opcode in
          ('sext','mul','ashr','lshr','trunc','add','sub','ret') for q in inst))
    values={q:q for q in inst}
    def node(v):
        check(v in values)
        return values[v]
    def slot(v):
        e=node(v)
        check(e.opcode=='sext' and str(e.type)=='i32' and operands(e)[0] in args)
        return 6+4*args.index(operands(e)[0])

    def factor(v):
        e=node(v)
        if expand and e.opcode in ('add','sub') and str(e.type)=='i32':
            a,b=operands(e)
            return [(slot(a),1),(slot(b),1 if e.opcode=='add' else -1)]
        return [(slot(v),1)]

    def product(q):
        check(q.opcode=='mul' and str(q.type)=='i32')
        a,b=operands(q)
        return [(x,y,s*t) for x,s in factor(a) for y,t in factor(b)]
    ret=operands(inst[-1])
    check(len(ret)==1)
    q=node(ret[0])
    short=str(q.type)=='i16'
    if short:
        check(q.opcode=='trunc' and 'signext' in header.split('@')[0])
        q=node(operands(q)[0])
    check(str(q.type)=='i32')
    shift=0
    if q.opcode in ('ashr','lshr'):
        v,s=operands(q)
        check(s.is_constant and s.value_kind.name=='constant_int')
        shift=s.get_constant_value()
        check(0<=shift<32 and (q.opcode=='ashr' or short and shift<=16))
        q=node(v)
    if q.opcode in ('add','sub'):
        a,b=operands(q)
        sign=1 if q.opcode=='add' else -1
        terms=product(node(a))+[(x,y,s*sign) for x,y,s in product(node(b))]
    else:
        terms=product(q)
    # Défaire la factorisation LLVM dans Z/2^32. Un facteur x+y peut
    # déborder i16. Ne jamais le tronquer pour le donner à MULS.W.
    if len(terms)>2:
        rest=[]
        for x,y,s in terms:
            inverse=(min(x,y),max(x,y),-s)
            if inverse in rest:
                rest.remove(inverse)
            else:
                rest.append((min(x,y),max(x,y),s))
        terms=rest
    check(1<=len(terms)<=2)
    terms.sort(key=lambda t:-t[2])
    check(terms[0][2]==1)
    return terms,shift,short


def plain_products(terms,shift,short):
    code=[]
    for i,(x,y,sign) in enumerate(terms):
        code.extend([f'move.w {x}(sp),d{i}',f'muls.w {y}(sp),d{i}'])
        if i:
            code.append(('add' if sign==1 else 'sub')+'.l d1,d0')
    if short:
        code+=narrow('d0',shift)+['ext.l d0']
    else:
        code+=right('d0',shift)
    return code+['rts']


def scalar(f):
    return plain_products(*scalar_terms(f))


# Correspondance structurelle de la projection. Noms SSA libres.
# Chaque ligne décrit exactement une instruction, ses dépendances et son bloc.
# Les phi conservent leurs prédécesseurs. Les successeurs br sont dans
# l'ordre de l'API LLVM (faux puis vrai).
GRAPH="""getelementptr ptr base a0
load [3xi16] v0
extractvalue0 i16 v1
extractvalue1 i16 v1
extractvalue2 i16 v1
add i16 v4 -16384
icmpult i1 v5 -16320
call i16 v2 0 llvm.abs.i16
icmpugt i1 v7 7935
select i1 v6 1 v8
call i16 v3 0 llvm.abs.i16
icmpugt i1 v10 7935
select i1 v9 1 v11
br void v12 b1 b6
icmpult i1 v4 1024
br void v14 b2 b5
icmpult i1 v4 4096
br void v16 b3 b4
lshr i16 v4 4
br void b5
lshr i16 v4 2
br void b5
phi i16 v20 v18 v4 b4 b3 b1
phi i32 17 19 15 b4 b3 b1
zext i32 v22
getelementptr ptr table v24
load i16 v25
zext i32 v2
zext i32 v26
call i32 v27 v28 ir68_mul16
ashr i32 v29 v23
zext i32 v3
call i32 v31 v28 ir68_mul16
ashr i32 v32 v23
shl i32 v30 16
and i32 v33 65535
or i32 v35 v34
br void b6
phi i32 v36 -2147319806 b5 b0
ret void v38"""

def projection(f,ram,registers=False):
    # Le demandeur déclare un tableau en RAM ordinaire, jamais des ports E/S.
    check(ram is not None and 'define internal fastcc i32 @' in str(f))
    blocks=list(f.blocks)
    check([len(list(b.instructions))for b in blocks]==[14,2,2,2,2,16,2])
    args=list(f.arguments)
    check(len(args)==1 and str(args[0].type)=='i32')
    ins=[q for b in blocks for q in b.instructions]
    labels={b:'b'+str(j) for j,b in enumerate(blocks)}
    labels.update({q:'v'+str(j) for j,q in enumerate(ins)})
    labels[args[0]]='a0'
    check('getelementptr inbounds [3 x i16],' in str(ins[0]))
    check('load volatile [3 x i16]' in str(ins[1]) and 'align 2' in str(ins[1]))
    check('getelementptr inbounds i16,' in str(ins[25]) and 'load i16,' in str(ins[26]))
    def key(v):
        if v in labels:return labels[v]
        kind=v.value_kind.name
        if kind=='constant_int':
            return str(v.get_constant_value() if str(v.type)=='i1' else str(v).split()[-1])
        if kind=='function':return v.name
        if kind=='global_variable':
            check('private unnamed_addr constant <{ [2048 x i8] }>' in str(v) or
                  'private unnamed_addr constant [2048 x i8]' in str(v))
            return 'table'
        check(str(v)==f'ptr inttoptr (i32 {ram} to ptr)')
        return 'base'
    found=[]
    for i in ins:
        op=i.opcode
        if op=='icmp':op+=str(i).split('icmp ')[1].split()[0]
        if op=='extractvalue':op+=str(i).rsplit(', ',1)[1]
        xs=list(i.operands)
        if op=='phi':xs+=list(i.incoming_blocks)
        found.append(' '.join([op,str(i.type).replace(' ',''),*map(key,xs)]))
    check(found==GRAPH.splitlines())
    return emit_view(ram,registers)

def emit_view(base,registers=False):
    # D0 est l'indice fastcc. D2 est non volatil et A0/A1 sont libres.
    # Adresse complète, sans tronquer l'indice sur 16 bits.
    code=['move.l d0,d1','add.l d0,d0','add.l d1,d0','add.l d0,d0',
          f'movea.l #{base},a0','adda.l d0,a0','move.l d2,-(sp)',
          'movem.w (a0),d0-d2','cmpi.w #64,d2','blo.w reject',
          'cmpi.w #16384,d2','bhs.w reject']
    for d in ('d0','d1'):
        code += [f'cmpi.w #7936,{d}',f'blo.s ok{d}',f'cmpi.w #-7935,{d}',
                 'blo.w reject',f'ok{d}:']
    # Le marqueur est remplacé par une relocalisation ELF R_68K_32.
    if registers:
        # L'appelant a vérifié le domaine. Convention D0.W D1.W D2.W.
        code=[]
    else:
        code+=['movea.l #$51abcdef,a0']
    code+=['cmpi.w #1024,d2','bhs.s mid']
    for n in (15,17,19):
        if n==17:code+=['mid:','lsr.w #2,d2','cmpi.w #1024,d2','bhs.s far']
        if n==19:code+=['far:','lsr.w #2,d2']
        code+=['add.w d2,d2','move.w (a0,d2.w),d2','muls.w d2,d0','muls.w d2,d1']
        if registers:
            code[-3]='move.w table(pc,d2.w),d2'
            code+=narrow('d0',n)+narrow('d1',n)+['rts']
            continue
        # Le mot haut du premier produit reste directement à sa place.
        if n==15:code+=['add.l d0,d0']
        else:code+=right('d0',n-16)
        code+=narrow('d1',n)+['move.w d1,d0','move.l (sp)+,d2','rts']
    if registers:return code+['table:']
    return code+['reject:', 'move.l #$80028002,d0','move.l (sp)+,d2','rts']

