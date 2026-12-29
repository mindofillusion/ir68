"""Contrôles du profil optionnel de secteurs dans l'ELF, la P1 et la cartouche."""
import hashlib,struct

NAME='.ir68.sectors'
SYMBOL='IR68_TABLE'
def need(ok,msg):
    if not ok:raise ValueError('Secteurs '+msg)

def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not indices:
        need(not named,'symbole sans section')
        return None
    need(len(indices)==1,'section répétée')
    idx=indices[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need((ty,flags,align)==(1,2,2) and size>=40,'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,objects,pairs,check=struct.unpack_from('>4H',data)
    need(magic in (0x7401,0x7602) and 0<objects and pairs<=objects,'en-tête')
    need(size==8+32*objects+16*pairs,'dimensions')
    need(255 not in data[8:8+32*objects],'objet vide')
    need((sum(i*x for i,x in enumerate(data[8:],1))&65535)==(check^(0x7602 if magic==0x7602 else 0)),'somme')
    need(not any(s[1]in(4,9)and s[7]==idx for s in obj.sh),'table modifiable')
    return idx,objects,pairs,data

def verify(obj,layout,raw,cart):
    preset=profile(obj)
    if preset is None:return None
    idx,objects,pairs,data=preset
    report=relocated(obj,layout,raw,cart,NAME,SYMBOL,idx,data)
    report.update(objects=objects,pairs=pairs)
    if data[:2]==b'\x76\x02':report['folded']=True
    return report

def relocated(obj,layout,raw,cart,section_name,symbol_name,idx,data):
    def where(name):
        group=[s for s in layout['sections']if s['nom']==name]
        need(len(group)==1,'placement')
        return group[0]
    section=where(section_name)
    addr=section['adresse']
    end=addr+len(data)
    need(addr==layout['symboles'].get(symbol_name)and addr%2==0 and 4096<=addr
         and section['octets']==len(data)and end<=layout['initial']<=len(raw),'adresse')
    need(raw[addr:end]==data,'contenu P1')
    def check_cart(start,stop):
        pairs=cart[4096+start:4096+stop]
        need(len(pairs)==stop-start and pairs[::2]==raw[start+1:stop:2]
             and pairs[1::2]==raw[start:stop:2],'entrelacement')
    check_cart(addr,end)
    refs=[]
    for j,s in enumerate(obj.sh):
        if s[1]!=4:continue
        need(s[6] in obj.syms and s[7]<len(obj.sh) and len(obj.contents(j))%12==0,'relocalisations')
        symbols=obj.syms[s[6]]
        for pos,info,add in struct.iter_unpack('>IIi',obj.contents(j)):
            need(info>>8<len(symbols),'indice')
            _,dest,value,*_=symbols[info>>8]
            if dest!=idx:continue
            need(info&255==1 and 0<=value+add<len(data),'référence')
            name=obj.names[s[7]]
            need(obj.sh[s[7]][2]==6 and pos%2==0 and pos+4<=obj.sh[s[7]][5],'source')
            at=where(name)['adresse']+pos
            need(4096<=at and at+4<=layout['initial'] and not (addr<at+4 and at<end),'source')
            need(int.from_bytes(raw[at:at+4],'big')==addr+value+add,'pointeur P1')
            check_cart(at,at+4)
            refs.append(at)
    need(len(set(refs))==len(refs),'doublon')
    return dict(address=addr,bytes=len(data),offset=8,
                references=sorted(refs),sha256=hashlib.sha256(data).hexdigest())


def guard(assembly):
    """Repérer le rechargement qui écrase C après SUB avant un test non signé."""
    import re
    state=0
    for line in assembly.splitlines():
        op=line.strip().split(None,1)
        if not op:continue
        code=op[0].lower()
        if code=='movem.l':continue
        if state==2 and code in ('bhi','bls','bcs','bcc','bhs','blo'):
            raise ValueError('Secteurs indicateurs écrasés avant '+code)
        if state==1 and code in ('move.b','move.w','move.l') and re.search(r',\s*%d[0-7]$',line):
            state=2
        else:
            state=int(code in ('sub.l','sub.w','sub.b','cmp.l','cmp.w','cmp.b'))


