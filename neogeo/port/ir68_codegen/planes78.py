"""Contrôle du profil Rust de poses discrètes et des accès depuis le code lié."""
import struct
from sectors74 import relocated
NAME='.ir68.planes'
SYMBOL='IR68_PLANES'
def need(test,why):
    if not test:raise ValueError('Plans '+why)

def profile(obj):
    slots=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not slots:
        need(not named,'symbole sans section')
        return
    need(len(slots)==1,'plusieurs tables')
    idx=slots[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need((ty,flags,size)==(1,2,172) and align in (2,4),'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    need(not any(s[1] in (4,9) and s[7]==idx for s in obj.sh),'données modifiables')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,shift,n,check,last=struct.unpack_from('>4HI',data)
    need(magic==0x7801 and 0<=shift<=29 and 1<=n<=8,'en-tête')
    need((shift+n+sum(i*x for i,x in enumerate(data[8:],1)))&65535==check,'somme')
    keys=struct.unpack_from('>8I',data,12)
    full={z for i,z in enumerate(keys) if z and ((z>>shift)&7)==i}
    need(len(full)==n and set(keys)==full,'clés')
    empty=set()
    for i,z in enumerate(keys):
        pairs=struct.unpack_from('>4I',data,44+i*16)
        if ((z>>shift)&7)!=i:
            need(not any(pairs),'case vide')
            empty.add(z)
        else:
            a,b,c,d=pairs
            need(a>>16==c>>16 and b>>16==d>>16 and (a&65535)==(b&65535)
                 and (c&65535)==(d&65535),'positions')
    need(len(empty)<=1,'remplissage')
    for s in range(shift):
        need(len({(z>>s)&7 for z in full})<n,'décalage non minimal')
    return idx,data,shift,last,sorted(full)

def verify(obj,layout,raw,cart):
    preset=profile(obj)
    if preset is None:return
    idx,data,shift,last,planes=preset
    result=relocated(obj,layout,raw,cart,NAME,SYMBOL,idx,data)
    need(result['references'],'aucun accès')
    addr=result['address']
    result.update(offset=12,positions=addr+44,shift=shift,last=last,depths=planes)
    return result
