"""Décoder des polynômes entiers sans dépendre des noms SSA ou Rust."""
import re
from collections import Counter
from lower import Keep, check, narrow

def val(i):return ('arg',i)
def word(i,j):return ('word',i,j)
def mul(x,y):return ('mul',*sorted((x,y)))
def plus(*terms):return ('sum',tuple(sorted(terms)))
def reduced(expr,n):return ('short',expr,n)

def decode(f):
    args=list(f.arguments)
    header=str(f).split('{',1)[0]
    check('define dso_local ' in header and 'cc ' not in header and '...' not in header)
    check(2<=len(args)<=4 and len(list(f.blocks))==1)
    env={};sizes={};output={};result=None
    for j,a in enumerate(args):
        attrs=set(a.attributes)
        if str(a.type)=='i16':
            check(b'signext' in attrs)
            env[a]=val(j)
            continue
        check(str(a.type)=='ptr' and {b'noalias',b'align 2'}<=attrs)
        size=[int(g[0]) for s in attrs if (g:=re.findall(rb'^dereferenceable\((\d+)\)$',s))]
        check(len(size)==1 and 2<=size[0]<=128)
        sizes[j]=size[0]
        check((b'readonly' in attrs) != (b'writeonly' in attrs))
        env[a]=('ptr',j,0,b'writeonly' in attrs)
    def get(x):
        if x in env:return env[x]
        check(x.value_kind.name=='constant_int')
        return ('const',x.get_constant_value())
    def offset(p):
        check(p[0]=='ptr' and 0<=p[2]<=sizes[p[1]]-2 and not p[2]%2)
        return p[1],p[2]//2
    for q in next(f.blocks).instructions:
        op=q.opcode
        raw=list(q.operands);args0=list(map(get,raw))
        typ=str(q.type)
        line=str(q)
        if op=='getelementptr':
            check('getelementptr inbounds i8,' in line and len(raw)==2 and str(raw[1].type)=='i32')
            p,n=args0
            check(n[0]=='const' and p[0]=='ptr')
            expr=('ptr',p[1],p[2]+n[1],p[3])
        elif op=='load':
            check('load i16,' in line and 'align 2' in line)
            p=args0[0];j,k=offset(p)
            check(not p[3])
            expr=word(j,k)
        elif op=='store':
            check('store i16 ' in line and 'align 2' in line)
            value,p=args0;j,k=offset(p)
            check(p[3] and (j,k) not in output)
            output[j,k]=value
            continue
        elif op=='sext' and str(raw[0].type)=='i1':
            check(typ=='i32')
            expr=('mask',args0[0])
        elif op=='sext':
            check(str(raw[0].type)=='i16' and typ=='i32')
            expr=('sx',args0[0])
        elif op=='mul':
            x,y=args0
            check(typ=='i32' and x[0]==y[0]=='sx')
            expr=mul(x[1],y[1])
        elif op=='add':
            check(typ=='i32' and all(x[0] in ('mul','sum')for x in args0))
            terms=[]
            for x in args0:
                terms.extend(x[1] if x[0]=='sum' else [x])
                check(len(terms)<=12)
            expr=plus(*terms)
        elif op in ('ashr','lshr'):
            a,n=args0
            check(typ=='i32' and n[0]=='const' and n[1]<32 and (op=='ashr' or n[1]<=16))
            expr=('shift',a,n[1])
        elif op=='trunc':
            x=args0[0]
            check(typ=='i16' and x[0]=='shift')
            expr=reduced(x[1],x[2])
        elif op in ('and','sub'):
            check(typ=='i16')
            expr=(op,*args0)
        elif op=='icmp':
            check('icmp ule i32 ' in line)
            expr=('ule',*args0)
        elif op=='ret':
            check(not args0 or len(args0)==1 and 'i32 @' in header)
            result=args0[0] if args0 else None
            continue
        else:raise Keep()
        env[q]=expr
    return output,result

def mirror_expr():
    outputs={}
    for i in range(3):
        products=[mul(word(0,i+3*j),word(1,j))for j in range(3)]
        first=reduced(plus(*products),23)
        outputs[2,i]=first
        outputs[2,i+3]=('sub',first,('and',reduced(products[0],22),('const',65534)))
    return outputs

def mix_expr():
    weight=('sub',('const',256),val(2))
    return {(3,i):reduced(plus(mul(word(0,i),weight),mul(word(1,i),val(2))),8) for i in range(3)}

def sphere_expr():
    return ('ule',plus(*(mul(word(0,i),word(0,i))for i in range(3))),mul(val(1),val(1)))

def match(f):
    outputs,result=decode(f)
    if result is not None:
        check(not outputs and result==('mask',sphere_expr()))
        return 'ball',[]
    if outputs==mirror_expr():return 'mirror',[]
    if outputs==mix_expr():return 'interpolate',[]
    # Un lot de produits scalaires de longueur constante ou variable.
    check(1<=len(outputs)<=16)
    dots=[]
    for i in range(len(outputs)):
        check((2,i)in outputs)
        s=outputs[2,i]
        check(s[0]=='short' and s[1][0]=='sum')
        terms=s[1][1]
        for op,a,b in terms:
            check(op=='mul' and a[:2]==('word',0) and b[:2]==('word',1))
        dots.append(([(a[2],b[2])for _,a,b in terms],s[2]))
    return 'dots',dots

def mem(n,base):
    return f'{n}({base})' if n else f'({base})'

def wrap(body,pointers,saved):
    pro=[];end=[]
    if saved:
        mask='/'.join(saved)
        pro=['movem.l '+mask+',-(sp)']
        end=['movem.l (sp)+,'+mask]
    for j in pointers:
        pro.append(f'movea.l {4+len(saved)*4+j*4}(sp),a{pointers.index(j)}')
    return pro+body+end+['rts']

def allocation(dots):
    # Une suite d'opérandes contigus peut être relue plusieurs fois
    # avant de céder les registres au groupe suivant (matrice par lignes).
    best=0;plan=None
    for side in (0,1):
        for count in range(2,7):
            groups=[];cost=16*count
            for i,(terms,_) in enumerate(dots):
                offsets=tuple(sorted(t[side] for t in terms))
                if len(offsets)!=count or offsets!=tuple(range(offsets[0],offsets[0]+count)):
                    break
                if not groups or groups[-1][1]!=offsets:
                    groups.append((i,offsets))
                    cost+=12+count*4+(4 if offsets[0] else 0)
                cost-=sum(4 if x==0 else 8 for x in offsets)
            else:
                if -cost>best:
                    best=-cost;plan=(side,count,dict(groups))
    return plan

def dots_code(dots,allocate):
    plan=allocation(dots) if allocate else None
    saved=['a2'];body=[]
    if plan:
        side,n,groups=plan
        saved=[f'd{k+2}' for k in range(n)]+saved
    for i,(terms,shift) in enumerate(dots):
        if plan and i in groups:
            start=groups[i][0]
            body.append(f'movem.w {mem(start*2,"a"+str(side))},d2-d{n+1}')
        for j,(u,v) in enumerate(terms):
            sources=[mem(u*2,'a0'),mem(v*2,'a1')]
            if plan:sources[side]=f'd{2+(u,v)[side]-start}'
            d='d1' if j else 'd0'
            body+=[f'move.w {sources[0]},{d}',f'muls.w {sources[1]},{d}']
            if j:body+=['add.l d1,d0']
        body+=narrow('d0',shift)+['move.w d0,(a2)+']
    return wrap(body,[0,1,2],saved)

def stream_code(mirror):
    # Lire le vecteur une seule fois puis réaffecter A1 à la sortie.
    saved=['d2','d3','d4']
    body=['movem.w (a1),d2-d4', f'movea.l {12+4*len(saved)}(sp),a1']
    for i in range(3):
        if mirror:
            # Après ADD, la contribution Y est morte. D1 garde X pour le miroir.
            body+=['move.w 12(a0),d0','muls.w d4,d0','move.w 6(a0),d1',
                   'muls.w d3,d1','add.l d1,d0','move.w (a0)+,d1',
                   'muls.w d2,d1','add.l d1,d0']
            body+=narrow('d0',23)+['move.w d0,(a1)+']
            body+=narrow('d1',23)+['add.w d1,d1','sub.w d1,d0','move.w d0,4(a1)']
        else:
            body+=['move.w (a0)+,d0','muls.w d2,d0']
            for r in ('d3','d4'):
                body+=['move.w (a0)+,d1','muls.w '+r+',d1','add.l d1,d0']
            body+=narrow('d0',15)+['move.w d0,(a1)+']
    return wrap(body,[0,1],saved)

def mirror_code(native=False):
    # La spécialisation en registres est destinée à la fenêtre entre
    # le chargement du triplet et la translation caméra de Frontier.
    acc,tmp,dx=('d4','d5','d0') if native else ('d0','d1','d2')
    body=[]
    for i in range(3):
        for j,d in [(2,acc),(1,tmp),(0,dx)]:
            coefficient=mem(6*j+2*i+(-36 if native else 0),'a6' if native else 'a0')
            v=f'd{1+j}' if native else mem(j*2,'a1')
            body+=[f'move.w {coefficient},{d}',f'muls.w {v},{d}']
            if j!=2:body+=[f'add.l {d},{acc}']
        body+=narrow(acc,23)
        if native:body+=['ext.l '+acc,f'move.l {acc},{20+4*i}(a0)']
        else:body+=[f'move.w {acc},{mem(2*i,"a2")}']
        body+=narrow(dx,23)+[f'add.w {dx},{dx}',f'sub.w {dx},{acc}']
        if native:body+=['ext.l '+acc,f'move.l {acc},{52+4*i}(a0)']
        else:body+=[f'move.w {acc},{6+2*i}(a2)']
    return body if native else wrap(body,[0,1,2],['d2','a2'])

def geometry(f,allocate=True):
    kind,dots=match(f)
    if kind=='dots':
        if allocate and dots==[([(3*i+j,j) for j in range(3)],15)for i in range(3)]:
            return kind,stream_code(False)
        return kind,dots_code(dots,allocate)
    if kind=='mirror':
        return kind,stream_code(True) if allocate else mirror_code()
    if kind=='ball':
        body=['move.w (a0)+,d0','muls.w d0,d0']
        body+=['move.w (a0)+,d1','muls.w d1,d1','add.l d1,d0']*2
        body+=['move.w 10(sp),d1','muls.w d1,d1','cmp.l d0,d1',
               'scc d0','ext.w d0','ext.l d0']
        return kind,wrap(body,[0],[])
    check(kind=='interpolate')
    body=['move.w 26(sp),d2','move.w #256,d3','sub.w d2,d3']
    body+=['move.w (a0)+,d0','muls.w d3,d0','move.w (a1)+,d1',
           'muls.w d2,d1','add.l d1,d0','asr.l #8,d0','move.w d0,(a2)+']*3
    return kind,wrap(body,[0,1,3],['d2','d3','a2'])

def register_block(f):
    """Entrée pour un appelant qui fournit directement les registres."""
    kind,dots=match(f)
    if kind=='mirror':
        return 'mirror',mirror_code(native=True)
    check(kind=='dots')
    transform=[([(3*i+j,j) for j in range(3)],15) for i in range(3)]
    product=[([(3*i+j,3*j+k) for j in range(3)],15) for i in range(3) for k in range(3)]
    check(dots==transform or dots==product)
    matrix=dots==product
    code=[]
    # D0-D2 contiennent les trois coefficients; D4-D6 reçoivent les résultats.
    # Pour la composition on parcourt B séquentiellement, par lignes.
    for i in range(3 if matrix else 1):
        if matrix:
            code+=[f'movem.w {mem(6*i,"a1")},d0-d2','movea.l a0,a2']
        for n in range(9):
            k,j=(n%3,n//3) if matrix else (n//3,n%3)
            acc=f'd{4+k}'
            reg='d3' if j else acc
            # À la dernière colonne de la dernière ligne, restaurer le
            # produit temporaire X et le curseur A2 attendus à la sortie.
            if matrix and i==2 and k==2:
                if j==0:
                    code+=['move.w 16(a0),d6','muls.w d2,d6','addq.l #2,a2']
                    continue
                if j==2:
                    code+=['move.w 4(a0),d3','muls.w d0,d3','add.l d3,d6']
                    continue
            src='(a2)+' if matrix else '(a0)+'
            code+=[f'move.w {src},{reg}',f'muls.w d{j},{reg}']
            if j:code+=[f'add.l {reg},{acc}']
        for reg in ('d4','d5','d6'):code+=narrow(reg,15)
        if matrix:
            code+=[f'movem.w d4-d6,{70+6*i}(a0)']
    if matrix:code+=['lea 6(a0),a2']
    return ('matrix' if matrix else 'transform'),code

