"""Blocs miroir pour l'interface en registres des paires à exposant nul."""
from vectors import match,mirror_code
from ranges57 import sparse_pair
from lower import check,narrow

def dense(f):
    kind,_=match(f)
    check(kind=='mirror')
    # D1-D3 sont rechargés en sortie. D6-D7 et A1 ont déjà été sauvés
    # par l'appelant. Ce bloc est réservé à cette convention en ligne.
    code=['movem.w -36(a6),d0/d4-d7/a1']
    for d in ('d0','d4','d5'):code.append('muls.w d1,'+d)
    for i,(dx,acc) in enumerate([('d0','d6'),('d4','d7'),('d5','d6')]):
        if i==2:code.append('move.w a1,d6')
        code+=[f'muls.w d2,{acc}',f'move.w {-24+i*2}(a6),d1','muls.w d3,d1',
               f'add.l d1,{acc}',f'add.l {dx},{acc}']
        code+=narrow(acc,23)+[f'ext.l {acc}',f'move.l {acc},{20+4*i}(a0)']
        code+=narrow(dx,23)+[f'add.w {dx},{dx}',f'sub.w {dx},{acc}',f'ext.l {acc}',
                             f'move.l {acc},{52+4*i}(a0)']
    return code

def pair(f,mode):
    if mode=='dense':return dense(f)
    ops=sparse_pair(f)
    if mode=='hybrid':
        i=ops.index('dense57:')+1
        check(ops[i:-1]==mirror_code(native=True))
        ops[i:-1]=dense(f)
    else:check(mode=='guard')
    return ops

