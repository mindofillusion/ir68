"""Liaison des masques d'extrémité optionnels du SDK Rust."""
import struct
from sectors74 import relocated
NAME='.ir68.edges'
SYMBOL='IR68_EDGES'
def need(test,message):
    if not test:raise ValueError('Bords '+message)

def profile(obj):
    slots=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not slots:
        need(not named,'symbole sans section')
        return
    need(len(slots)==1,'plusieurs tables')
    idx=slots[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need((ty,flags,align)==(1,2,2) and size in (264,586),'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    need(not any(s[1] in (4,9) and s[7]==idx for s in obj.sh),'données modifiables')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,n,width,check=struct.unpack_from('>4H',data)
    if magic==0x8401:
        need(size==264 and 1<=n<=7 and width==320,'routage')
        need((n+sum(i*x for i,x in enumerate(data[8:],1)))&65535==(check^magic),'somme de routage')
        need(max(data[8:])<(2<<n),'détail')
        return idx,n,data
    need(size==586 and magic in (0x7601,0x7701) and 1<=n<=7 and width==320,'en-tête')
    if magic==0x7701:check^=magic
    need((n+sum(i*x for i,x in enumerate(data[8:],1)))&65535==check,'somme')
    edges,levels=data[8:330],data[330:]
    mask=(1<<n)-1
    need(edges[0]==edges[321]==0 and edges[320]==mask,'extrémités')
    if magic==0x7601:
        need(all((a&127)&~b==0 for a,b in zip(edges,edges[1:321])),'ordre')
        need(max(levels)<=mask,'niveaux')
    else:
        # Un préfixe peut rester en place, ouvrir l'objet suivant
        # ou se prolonger immédiatement par un objet large d'un pixel.
        k=0
        distance=0
        for code in edges[1:321]:
            prefix=(1<<k)-1
            if code==prefix and not distance:continue
            need(k<n,'rang')
            if code==(2<<k)-1:
                k+=1
                distance=0
            else:
                distance+=1
                need(distance<=15 and code==(128|(k<<4)|distance),'distance')
        need(k==n and distance==0,'couverture')
        need(max(levels)<(2<<n),'niveaux')
    return idx,n,data

def verify(obj,layout,raw,cart):
    preset=profile(obj)
    if preset is None:return
    idx,n,data=preset
    result=relocated(obj,layout,raw,cart,NAME,SYMBOL,idx,data)
    need(result['references'],'aucune utilisation')
    result.update(objects=n,levels=result['address']+330)
    if data[:2]==b'\x77\x01':
        result.update(ordered=True,direct_bit=1<<n)
    if len(data)==264:
        result.update(levels=result['address']+8,compact=True,direct_bit=1<<n)
    # Retrouver les symboles depuis l'objet indépendant du manifeste fourni.
    from elf68 import link
    body,replay=link(bytes(obj.raw))
    start=4096
    end=start+len(body)
    need(end==replay['initial']==layout['initial'] and end<=len(raw),'bloc Rust')
    need(raw[start:end]==body,'code P1')
    container=cart[4096+start:4096+end]
    need(len(container)==len(body) and container[0::2]==body[1::2]
         and container[1::2]==body[0::2],'code cartouche')
    result['entries']={}
    for name in ('ir68_edges','ir68_depth','ir68_pose','ir68_route'):
        syms=[v for group in obj.syms.values()for v in group if v[0]==name and v[1]!=0]
        if not syms:
            need(name not in layout['symboles'],'entrée sans définition')
            continue
        need(len(syms)==1,'entrée répétée')
        _,idx,offset,size,kind,_=syms[0]
        need(kind==2 and size>0 and size%2==0 and 0<idx<len(obj.sh),'fonction')
        section=obj.sh[idx]
        need(section[1:3]==(1,6) and offset+size<=section[5],'section de code')
        pc=replay['symboles'].get(name)
        need(pc is not None and pc==layout['symboles'].get(name) and pc%2==0
             and start<=pc and pc+size<=end,'entrée')
        result['entries'][name]=dict(address=pc,bytes=size)
    return result
