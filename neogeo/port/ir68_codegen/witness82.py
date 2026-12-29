"""Contrôles des décisions partagées liées aux bords et aux niveaux."""
import struct
import sectors74,edges76
NAME='.ir68.witness'
SYMBOL='IR68_WITNESS'
def need(ok,message):
    if not ok:raise ValueError('Témoins '+message)

def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not indices:
        need(not named,'symbole sans section')
        return
    need(len(indices)==1,'plusieurs tables')
    idx=indices[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need((ty,flags)==(1,2) and align in (2,4) and 144<=size<=780,'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    need(not any(s[1] in (4,9) and s[7]==idx for s in obj.sh),'données modifiables')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,n,even,odd,length,objects,check,pad=struct.unpack_from('>2H4B2H',data)
    bias=12 if magic==0x8602 else 0
    offsets=magic in (0x8502,0x8602)
    angular=magic in (0x8402,0x8502,0x8602)
    if offsets:need(n<=(61 if bias else 64),'déplacements')
    span=256 if angular else 128
    need(magic in (0x8201,0x8301,0x8402,0x8502,0x8602) and 1<=n<=128 and size==12+span+4*n,'en-tête')
    need(pad==0 and (even|odd)&1==0 and 1<=length<=128,'fenêtre')
    base=edges76.profile(obj)
    need(base is not None and base[1]==objects and base[2][:2]==(b'\x84\x01' if angular else b'\x77\x01'),'bords ordonnés requis')
    levels=base[2][-256:]
    mask=(1<<objects)-1
    total=n+3*even+5*odd+7*length+11*(objects if angular else mask)
    words=list(struct.iter_unpack('>BBH',data[12:-span]))
    for i,(l,r,m) in enumerate(words):
        need(not (m&~(mask|mask<<8)) and not (m&(m>>8)),'masques')
        total+=(2*i+13)*(256*l+r)+(2*i+15)*m
    codes=data[-span:]
    if angular:
        need(set(codes)==set(range(bias,bias+n*4,4) if offsets else range(n))|{255},'indices directs')
    else:
        need(set(codes[:length])==set(range(n)) and all(x==255 for x in codes[length:]),'indices')
    for j,value in enumerate(levels):
        slot=(j+(odd if j&1 else even))&255
        direct=bool(value&(mask+1))
        need((slot>=length)==direct,'angles')
        if angular:need((codes[j]==255)==direct,'indice et capture')
        if not direct:
            l,r,m=words[(codes[j]-bias)//4 if offsets else codes[j if angular else slot]]
            need(l+r<320 or ((m&255)==0 and not (m>>8)&~value),'intervalle vide')
        total+=(j+17)*value
    total+=sum((2*i+19)*v for i,v in enumerate(codes))
    if not angular:total+=sum((i+23)*v for i,v in enumerate(base[2][8:330]))
    if magic in (0x8301,0x8402,0x8502,0x8602):total^=magic
    need(total&65535==check,'somme combinée')
    return idx,data,n,length

def verify(obj,layout,raw,cart):
    preset=profile(obj)
    if preset is None:return
    idx,data,n,length=preset
    result=sectors74.relocated(obj,layout,raw,cart,NAME,SYMBOL,idx,data)
    need(result['references'],'aucun accès')
    start=result['address']
    result.update(objects=data[7],offset=12,words=start+12,indices=start+12+4*n,
                  shifts=list(data[4:6]),count=n,angles=length)
    if data[:2]==b'\x86\x02':
        result['offset_origin']=start
        result['dispatch']=dispatch(data,n,start,raw)
    if data[:2] in (b'\x85\x02',b'\x86\x02'):result['byte_offsets']=True
    if data[:2] in (b'\x84\x02',b'\x85\x02',b'\x86\x02'):result['direct_index']=True
    if data[:2] in (b'\x83\x01',b'\x84\x02',b'\x85\x02',b'\x86\x02'):
        result['audit']=audit(obj,layout,raw,cart,result)
        need(result['audit']['copies']==[start+12],'copie multiple du dictionnaire')
    return result

def audit(obj,layout,raw,cart,result):
    """Repérer les copies du bloc utile, même avec un en-tête différent.

    Les adresses suivent le repère du programme P1. La liste des lecteurs
    est déduite des relocalisations directes de l'objet Rust.
    """
    base=result['address']
    payload=bytes(raw[base+12:base+result['bytes']])
    need(len(payload)==result['bytes']-12 and len(payload)>=132,'bloc incomplet')
    def occurrences(haystack):
        positions=[]
        at=haystack.find(payload)
        while at!=-1:
            positions.append(at)
            at=haystack.find(payload,at+1)
        return positions
    copies=occurrences(raw)
    need(base+12 in copies and len(raw)%2==0,'copie attendue absente')
    region=cart[4096:4096+len(raw)]
    need(len(region)==len(raw),'programme tronqué')
    program=bytearray(len(raw))
    program[::2],program[1::2]=region[1::2],region[::2]
    need(occurrences(program)==copies,'copies différentes en cartouche')
    functions=[]
    for group in obj.syms.values():
        for name,section,offset,length,kind,_ in group:
            if kind!=2 or not (0<section<len(obj.sh)) or not length:continue
            entries=[q for q in layout['sections'] if q['nom']==obj.names[section]]
            if len(entries)!=1:continue
            entry=entries[0]
            need(offset+length<=entry['octets'],'taille de routine')
            start=entry['adresse']+offset
            functions.append((start,start+length,name))
    readers=[]
    for ref in result['references']:
        owners=sorted(set(name for a,b,name in functions if a<=ref and ref+4<=b))
        need(owners,'accès hors routine')
        target=int.from_bytes(raw[ref:ref+4],'big')
        readers.append(dict(address=ref,offset=target-base,functions=owners))
    return dict(copies=copies,readers=readers,payload=len(payload))

def dispatch(data,n,start,raw):
    """Associer les angles aux adresses P1 et aux décisions de chaque témoin.

    Adresses en octets dans le programme, sans l'en-tête NeoGeo.
    Les intervalles de couverture sont semi-ouverts. Les angles marqués
    255 ne consultent aucun témoin. La carte ne consomme aucune ROM.
    """
    entries=[]
    codes=data[12+4*n:]
    need(len(codes)==256 and start>=0 and start%2==0,'origine des décisions')
    for i in range(n):
        offset=12+4*i
        at=start+offset
        angles=[j for j,code in enumerate(codes) if code==offset]
        need(angles and bytes(raw[at:at+4])==data[offset:offset+4],'adresse de décision')
        x,margin,mask=struct.unpack_from('>BBH',raw,at)
        entries.append(dict(address=at,angles=angles,left_max=x,right_min=320-margin,
                            hidden=mask&255,reduced=mask>>8))
    direct=[j for j,code in enumerate(codes) if code==255]
    need(len(direct)+sum(len(q['angles']) for q in entries)==256,'angle sans décision')
    return dict(direct=direct,entries=entries)
