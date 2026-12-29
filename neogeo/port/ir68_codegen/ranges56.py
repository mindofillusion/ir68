"""Reconnaissance SSA de projections à profondeur dynamique quantifiée."""
from lower import check, operands, narrow, right

def bounded(f):
    args=list(f.arguments)
    header=str(f).split('{',1)[0]
    check('define dso_local noundef i32 @' in header and len(args)==3
          and '...' not in header and 'cc ' not in header)
    check(all(str(x.type)=='i16' for x in args))
    blocks=list(f.blocks)
    check(len(blocks)==1)
    seq=list(blocks[0].instructions)
    check(len(seq) in (18,19))
    def take(op,ty,*inputs):
        check(seq)
        v=seq.pop(0)
        check(v.opcode==op and str(v.type)==ty)
        xs=operands(v)
        check(len(xs)==len(inputs))
        for a,b in zip(xs,inputs):
            if b is None:continue
            if isinstance(b,int):
                check(a.value_kind.name=='constant_int' and a.get_constant_value()==b)
            elif isinstance(b,str):check(a.value_kind.name=='function' and a.name==b)
            else:check(a==b)
        return v
    def imm(op,x):
        v=take(op,'i16',x,None)
        q=operands(v)[1]
        check(q.value_kind.name=='constant_int')
        return v,q.get_constant_value()
    # Intervalle signé issu du décalage d'un i16 arbitraire.
    x,fx=imm('ashr',args[0])
    y,fy=imm('ashr',args[1])
    check(all(1<=n<=8 and (-32768>>n)>=-7935 and (32767>>n)<7936 for n in (fx,fy)))
    z,k=imm('lshr',args[2]) if seq[0].opcode=='lshr' else (args[2],0)
    check(k in (0,2,4))
    z,mask=imm('and',z)
    z,base=imm('or',z)
    end=base|mask
    # Une seule tranche, indice toujours dans la table de 1024 mots.
    check(not base&mask and (64 if k==0 else 256)<=base<=end<1024)
    idx=take('zext','i32',z)
    addr=take('getelementptr','ptr',None,idx)
    table=operands(addr)[0]
    check('getelementptr inbounds i16,' in str(addr) and table.value_kind.name=='global_variable')
    load=take('load','i16',addr)
    check('load i16,' in str(load) and 'align 2' in str(load))
    a=take('zext','i32',x)
    coeff=take('zext','i32',load)
    u=take('call','i32',a,coeff,'ir68_mul16')
    b=take('zext','i32',y)
    v=take('call','i32',b,coeff,'ir68_mul16')
    h=take('ashr' if k else 'shl','i32',u,abs(k-1))
    hi=take('and','i32',h,0xffff0000)
    lo=take('ashr' if k else 'lshr','i32',v,15+k)
    lo=take('and','i32',lo,65535)
    result=take('or','i32',lo,hi)
    take('ret','void',result)
    check(not seq)
    # ABI C. Le mot utile est en fin du créneau de quatre octets.
    code=['move.l d2,-(sp)','move.w 10(sp),d0','move.w 14(sp),d1','move.w 18(sp),d2',
          f'asr.w #{fx},d0',f'asr.w #{fy},d1']
    if k:code.append(f'lsr.w #{k},d2')
    code += [f'andi.w #{mask},d2',f'ori.w #{base},d2','add.w d2,d2',
             'movea.l #$51abcdef,a0','move.w (a0,d2.w),d2','muls.w d2,d0','muls.w d2,d1']
    code += right('d0',k-1) if k else ['add.l d0,d0']
    code += narrow('d1',15+k)+['move.w d1,d0','move.l (sp)+,d2','rts']
    return code,dict(x=[-32768>>fx,32767>>fx],y=[-32768>>fy,32767>>fy],
                     index=[base,end],depth=[base<<k,((end+1)<<k)-1],shift=15+k)

def register_kernel(proof):
    """Entrées caméra décodées D0..D2, tranche déjà prouvée par bounded."""
    k=proof['shift']-15
    check(k in (0,2,4))
    code=[f'lsr.w #{k},d2'] if k else []
    code+=['add.w d2,d2','move.w table(pc,d2.w),d2','muls.w d2,d0','muls.w d2,d1']
    return code+narrow('d0',15+k)+narrow('d1',15+k)+['rts']

