"""Reconnaissance des boucles sur triplets, par flux de contrôle et expressions."""
from lower import Keep,check,narrow

def match(f):
    args=list(f.arguments);bs=list(f.blocks)
    n=len(args)
    check(n in (4,5,6) and len(bs)==4)
    check(str(f).split('{',1)[0].find('define dso_local void @')>=0 and '...' not in str(f).split('{',1)[0])
    blend=n!=4
    rotate=n!=5
    types={4:['a','m','count','out'],5:['a','b','t','count','out'],
           6:['a','b','m','t','count','out']}[n]
    env={};outputs={}
    for q,name in zip(args,types):
        att=set(q.attributes)
        if name in ('t','count'):
            check(str(q.type)==('i32' if name=='t' else 'i16'))
            if name=='count':check(b'zeroext' in att)
            env[q]=name
        else:
            size=18 if name=='m' else 768
            check(str(q.type)=='ptr' and {b'noalias',b'align 2',f'dereferenceable({size})'.encode(),
                  b'writeonly' if name=='out' else b'readonly'}<=att)
            env[q]=('ptr',name,0,name=='m')
    enter,pre,done,body=map(lambda b:list(b.instructions),bs)
    check(len(done)==1 and done[0].opcode=='ret' and len(body)>5 and pre and enter)
    top=pre[0].opcode=='phi'
    if top:
        check(len(pre)==3)
        idx=pre[0];inc=body[0]
        codeblocks=[(0,enter[:-1]),(1,pre[1:-1]),(3,body[1:-1])]
    else:
        check(len(enter)==(7 if blend else 4) and body[0].opcode=='phi')
        idx=body[0];inc=body[1]
        codeblocks=[(0,enter[:-1]),(1,pre[:-1]),(3,body[2:-1])]
    check(list(idx.incoming_blocks)==[bs[0 if top else 1],bs[3]] and str(idx.type)=='i32')
    zero,back=list(idx.operands)
    check(str(zero)=='i32 0' and back==inc)
    check(inc.opcode=='add' and list(inc.operands)[0]==idx and str(list(inc.operands)[1])=='i32 1')
    env[idx]='idx';env[inc]='next'
    def operand(v):
        if v in env:return env[v]
        if v.value_kind.name=='constant_int':return v.get_constant_value()
        if v.value_kind.name=='function':return v.name
        raise Keep()
    def arithmetic(op,x,y):
        return (op,)+tuple(sorted((x,y),key=repr))
    for block,code in codeblocks:
        for q in code:
            op=q.opcode;line=str(q);ty=str(q.type)
            xs=[operand(v)for v in q.operands]
            if op=='call':
                check(block==0 and xs[-1] in ('llvm.umin.i16','llvm.umin.i32'))
                e=('min',*xs[:2])
            elif op=='icmp':
                check('icmp eq ' in line or 'icmp slt ' in line)
                e=('eq' if 'icmp eq ' in line else 'lt',*xs)
            elif op=='select':e=('select',*xs)
            elif op=='zext':
                check(ty=='i32' and str(list(q.operands)[0].type)=='i16')
                e=('zext',*xs)
            elif op=='getelementptr':
                check(len(xs)==2 and xs[0][0]=='ptr')
                (_,name,off,indexed),offset=xs
                if 'getelementptr inbounds [3 x i16],' in line:
                    check(block==3 and not indexed and offset=='idx' and off==0)
                    indexed=True
                else:
                    check('getelementptr inbounds i8,' in line and type(offset)==int)
                    off+=offset
                e=('ptr',name,off,indexed)
            elif op=='load':
                check('load i16,' in line and 'align 2' in line and xs[0][0]=='ptr')
                _,name,off,indexed=xs[0]
                check(name!='out' and indexed and off%2==0 and off<(18 if name=='m' else 6))
                e=('word',name,off//2)
            elif op=='store':
                check(block==3 and 'store i16 ' in line and 'align 2' in line)
                val,p=xs
                check(p[:2]==('ptr','out') and p[3] and p[2]in(0,2,4) and p[2]not in outputs)
                outputs[p[2]]=val
                continue
            elif op=='sext':
                check(ty=='i32' and str(list(q.operands)[0].type)=='i16')
                e=('sx',xs[0])
            elif op=='trunc':
                check(ty=='i16' and str(list(q.operands)[0].type)=='i32')
                e=('trunc',xs[0])
            else:
                check(ty=='i32' and op in ('sub','add','mul','ashr','shl','lshr'))
                e=arithmetic(op,*xs) if op in ('mul','add') else (op,*xs)
            env[q]=e
    # Ordre LLVM des successeurs conditionnels dans l'API C, faux puis vrai.
    def branch(inst,test,edges):
        check(inst.opcode=='br')
        operands=list(inst.operands)
        if test is not None:check(operand(operands.pop(0))==test)
        check(operands==[bs[j]for j in edges])
    if top:
        branch(enter[-1],None,[1])
        branch(pre[-1],('eq','idx',('zext',('min','count',128))),[3,2])
        branch(body[-1],None,[1])
    else:
        branch(enter[-1],('eq','count',0),[1,2])
        branch(pre[-1],None,[3])
        branch(body[-1],('eq','next',('zext',('min','count',128))),[3,2])
    wt=('select',('lt','t',0),0,('min','t',256))
    def src(name,i):return ('sx',('word',name,i))
    def dot3(j):
        a,b,c=[arithmetic('mul',v[i],src('m',3*j+i))for i in range(3)]
        return ('trunc',('lshr',arithmetic('add',arithmetic('add',a,b),c),15))
    v=[]
    for i in range(3):
        if blend:
            mix=arithmetic('add',arithmetic('mul',src('a',i),('sub',256,wt)),arithmetic('mul',src('b',i),wt))
            v.append(('ashr',('shl',mix,8),16) if rotate else ('trunc',('lshr',mix,8)))
        else:v.append(src('a',i))
    check(outputs=={2*i:(dot3(i)if rotate else v[i])for i in range(3)})
    return blend,rotate

def lower_loop(f,cache=True,dbra=True):
    blend,rotate=match(f)
    # D7 compteur. D2-D4 point courant, D5-D6 poids, D0-D1 produits.
    # A0/A1 sources, A2 matrice, A3 destination.
    regs=(['d2','d3','d4'] if cache and rotate else [])+(['d5','d6'] if blend else [])+['d7']+(['a2'] if rotate else [])+['a3']
    saved='/'.join(regs)
    pos=lambda j:4+4*(len(regs)+j)
    n=len(list(f.arguments))
    lines=[f'movem.l {saved},-(sp)',f'move.w {pos(n-2)+2}(sp),d7','beq.w finish',
           'cmpi.w #128,d7','bls.s valid','move.w #128,d7','valid:',
           f'movea.l {pos(0)}(sp),a0',f'movea.l {pos(n-1)}(sp),a3']
    if rotate:lines+=[f'movea.l {pos(2 if blend else 1)}(sp),a2']
    if blend:
        lines+=[f'movea.l {pos(1)}(sp),a1',f'move.l {pos(n-3)}(sp),d6',
                'bpl.s positive','moveq #0,d6','positive:', 'cmpi.l #256,d6',
                'bls.s limited','move.l #256,d6','limited:',
                'move.w #256,d5','sub.w d6,d5']
    spill=0
    if not cache:
        if blend:lines+=['movem.w d5-d6,-(sp)'];spill+=4
        if blend and rotate:lines+=['subq.l #6,sp'];spill+=6
    if dbra:lines+=['subq.w #1,d7']
    lines+=['again:']
    if blend:
        a,b=('d5','d6') if cache else (f'{spill-4}(sp)',f'{spill-2}(sp)')
        for i in range(3):
            dst='(a3)+' if not rotate else (f'd{2+i}' if cache else f'{2*i}(sp)')
            lines+=['move.w (a0)+,d0',f'muls.w {a},d0','move.w (a1)+,d1',f'muls.w {b},d1',
                    'add.l d1,d0','asr.l #8,d0',f'move.w d0,{dst}']
    elif cache:lines+=['movem.w (a0)+,d2-d4']
    if rotate:
        for j in range(3):
            for i in range(3):
                dst='d0' if not i else 'd1'
                v=f'd{i+2}' if cache else f'{2*i}('+('sp' if blend else 'a0')+')'
                lines+=[f'move.w {2*(i+3*j)}(a2),{dst}',f'muls.w {v},{dst}']
                if i:lines+=['add.l d1,d0']
            lines+=narrow('d0',15)+['move.w d0,(a3)+']
        if not cache and not blend:lines+=['addq.l #6,a0']
    lines+=['dbra d7,again'] if dbra else ['subq.w #1,d7','bne.w again']
    if spill:lines+=[f'lea {spill}(sp),sp']
    lines+=['finish:',f'movem.l (sp)+,{saved}','rts']
    return 'batch',lines

