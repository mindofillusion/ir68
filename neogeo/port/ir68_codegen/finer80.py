"""Contrôles des corrections angulaires liées à la table de secteurs."""
import struct
import sectors74
NAME='.ir68.finer'
SYMBOL='IR68_FINER'
def need(ok,message):
    if not ok:raise ValueError('Retraits '+message)

def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not indices:
        need(not named,'symbole sans section')
        return
    need(len(indices)==1,'plusieurs tables')
    idx=indices[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need((ty,flags,align)==(1,2,2) and size>=72,'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    need(not any(s[1] in (4,9) and s[7]==idx for s in obj.sh),'données modifiables')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,n,pairs,check=struct.unpack_from('>4H',data)
    need(magic==0x8001 and 1<=n and pairs<=n and size==8+64*n+32*pairs,'en-tête')
    base=sectors74.profile(obj)
    need(base is not None and base[1:3]==(n,pairs) and base[3][:2]==b'\x76\x02','secteurs requis')
    total=n+257*pairs
    for i,code in enumerate(base[3][8:]):
        left,right=data[8+2*i:10+2*i]
        need(not (code>>4==15 and left) and not (code&15==15 and right),'retrait saturé')
        total+=(3*i+1)*code+(3*i+2)*left+(3*i+3)*right
    need(total&65535==check,'somme combinée')
    return idx,data,n,pairs

def verify(obj,layout,raw,cart):
    preset=profile(obj)
    if preset is None:return
    idx,data,n,pairs=preset
    result=sectors74.relocated(obj,layout,raw,cart,NAME,SYMBOL,idx,data)
    need(result['references'],'aucun accès')
    result.update(objects=n,pairs=pairs)
    return result
