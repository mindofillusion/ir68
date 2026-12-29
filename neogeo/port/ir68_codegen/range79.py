"""Vérification d'une plage continue de profondeurs dans la cartouche."""
import struct
from sectors74 import relocated

NAME='.ir68.range'
SYMBOL='IR68_RANGE'

def need(test,why):
    if not test:raise ValueError('Plage '+why)

def profile(obj):
    slots=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not slots:
        need(not named,'symbole sans section')
        return
    need(len(slots)==1,'plusieurs tables')
    idx=slots[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need(ty==1 and flags==2 and align in (2,4) and 28<=size<=4092,'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    need(not any(s[1] in (4,9) and s[7]==idx for s in obj.sh),'données modifiables')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,n,capture,end,check,first=struct.unpack_from('>2H2BHI',data)
    need(magic==0x7901 and size==12+n*16 and 0<=capture<=end<=n<=255,'en-tête')
    need(first>0 and first+n<=2**32,'profondeurs')
    need((n+capture+257*end+sum(i*x for i,x in enumerate(data[8:],1)))&65535==check,'somme')
    for a,b,c,d in struct.iter_unpack('>4I',data[12:]):
        need(a>>16==c>>16 and b>>16==d>>16 and (a&65535)==(b&65535)
             and (c&65535)==(d&65535),'positions')
    return idx,data,first,n,capture,end

def verify(obj,layout,raw,cart):
    preset=profile(obj)
    if preset is None:return
    idx,data,first,n,capture,end=preset
    result=relocated(obj,layout,raw,cart,NAME,SYMBOL,idx,data)
    need(result['references'],'aucun accès')
    addr=result['address']
    result.update(offset=12,first=first,count=n,captures=capture,whole=end-capture,positions=addr+12)
    return result
