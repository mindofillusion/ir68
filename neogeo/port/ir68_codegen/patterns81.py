"""Contrôles des corrections angulaires liées à la table de secteurs."""
import struct
import sectors74
NAME='.ir68.patterns'
SYMBOL='IR68_PATTERNS'
def need(ok,message):
    if not ok:raise ValueError('Motifs '+message)

def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not indices:
        need(not named,'symbole sans section')
        return
    need(len(indices)==1,'plusieurs tables')
    idx=indices[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need((ty,flags)==(1,2) and align in (2,4) and size>=140,'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    need(not any(s[1] in (4,9) and s[7]==idx for s in obj.sh),'données modifiables')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,n,pairs,tag,count,check,pad=struct.unpack_from('>3H2B2H',data)
    need(magic==0x8101 and 1<=n and pairs<=n and size==76+64*n+32*pairs,'en-tête')
    need(pad==0 and tag%16==0 and count<=16,'format')
    words=struct.unpack_from('>16I',data,12)
    need(not any(words[count:]) and len(set(words[:count]))==count,'dictionnaire')
    need(all(word&0xeeeeeeee for word in words[:count]),'motif simple')
    base=sectors74.profile(obj)
    need(base is not None and base[1:3]==(n,pairs) and base[3][:2]==b'\x76\x02','secteurs requis')
    total=n+257*pairs+tag+count*17+sum((i+1)*(w>>16)+(i+17)*(w&65535)for i,w in enumerate(words))
    used=set()
    seen=set()
    for i,code in enumerate(base[3][8:]):
        left,right=data[76+2*i:78+2*i]
        for margin,key in ((code>>4,left),(code&15,right)):
            prefix=key&240
            if prefix==tag:
                pos=key&15
                need(pos<count and pos<=len(seen),'ordre des motifs')
                seen.add(pos)
                delta=max((words[pos]>>(4*j))&15 for j in range(8))
            else:
                used.add(prefix)
                delta=int(key!=0)
            need(margin+delta<=15,'retrait saturé')
        total+=(3*i+33)*code+(3*i+34)*left+(3*i+35)*right
    need(len(seen)==count and all(x in used for x in range(0,tag,16)),'préfixe non canonique')
    need(total&65535==check,'somme combinée')
    return idx,data,n,pairs

def verify(obj,layout,raw,cart):
    preset=profile(obj)
    if preset is None:return
    idx,data,n,pairs=preset
    result=sectors74.relocated(obj,layout,raw,cart,NAME,SYMBOL,idx,data)
    need(result['references'],'aucun accès')
    result.update(objects=n,pairs=pairs,offset=76,words=result['address']+12,tag=data[6],count=data[7])
    return result
