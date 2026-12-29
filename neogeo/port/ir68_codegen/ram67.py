"""Adaptateur de placement pour les données d'une cartouche à flux vidéo.

Le lieur du kit conserve la disposition ROM, résout les symboles externes
et construit l'image initiale. La deuxième passe translate uniquement les
sections modifiables et leurs références. Aucune recherche par motif.
"""
import hashlib
import struct
from elf68 import link, need
from object51 import Object

KIT_BASE = 0x101000
BASE = 0x10A000
LIMIT = 0x10D000
DELTA = BASE - KIT_BASE


def relocate(raw):
    obj = Object(raw)
    image, meta = link(raw)
    length = meta['ram']
    need(0 < length <= LIMIT-BASE and length % 2 == 0, 'Taille de la fenêtre Rust')
    need(len(image)+0x1000 == meta['initial']+length, 'Fin des données initiales')
    data = bytearray(image)
    sections = [i for i,s in enumerate(obj.sh) if s[2]&2 and s[5]]
    need(len(sections)==len(meta['sections']), 'Carte du kit incompatible')
    address = {}
    writable = set()
    blocks = []
    for i,rec in zip(sections,meta['sections']):
        name, size, pos = rec['nom'], rec['octets'], rec['adresse']
        sh = obj.sh[i]
        need(name==obj.names[i] and size==sh[5], 'Ordre des sections incompatible')
        if sh[2]&1:
            need(not sh[2]&4, 'Section Rust modifiable et exécutable')
            need(KIT_BASE<=pos and pos+size<=KIT_BASE+length, 'Section Rust hors allocation')
            pos+=DELTA
            need(pos%max(sh[8],2)==0, 'Alignement RAM Rust incompatible')
            need(BASE<=pos and pos+size<=LIMIT, 'Dépassement RAM Rust')
            writable.add(i)
            rec['adresse']=pos
            blocks.append(dict(name=name,start=pos,size=size,zero=sh[1]==8))
        address[i]=pos
    need(writable, 'Aucune section Rust modifiable')
    names={}
    for symbols in obj.syms.values():
        for name,sect,offset,size,kind,_ in symbols:
            if sect in writable and name:
                need(meta['symboles'].get(name)==address[sect]-DELTA+offset, 'Symbole RAM ambigu')
                names[name]=address[sect]+offset
    meta['symboles'].update(names)
    seen=set()
    translated=0
    for i,sh in enumerate(obj.sh):
        dest=sh[7]
        if dest not in address or sh[1]!=4:continue
        for offset,info,addend in struct.iter_unpack('>IIi',obj.contents(i)):
            kind=info&255
            if not kind:continue
            name,sect,value,_,_,_=obj.syms[sh[6]][info>>8]
            if sect not in writable and dest not in writable:continue
            need(kind in (1,4),'RAM Rust exige R_68K_32 ou R_68K_PC32')
            place=address[dest]+offset
            p=place-0x1000
            if dest in writable:
                p=meta['initial']-0x1000+place-BASE
            need(p%2==0 and 0<=p<=len(data)-4, 'Emplacement RAM de relocalisation')
            need(not seen.intersection(range(p,p+4)), 'Relocalisations RAM superposées')
            seen.update(range(p,p+4))
            if sect in address:
                target=address[sect]+value+addend
            elif sect==0xfff1:
                target=value+addend
            else:
                need(sect==0 and name in meta['symboles'], 'Cible de RAM non résolue')
                target=meta['symboles'][name]+addend
            if sect in writable:
                need(BASE<=target<=BASE+length,'Pointeur hors fenêtre Rust')
            expected=target-(DELTA if sect in writable else 0)
            if kind==4:
                expected-=place-(DELTA if dest in writable else 0)
                target-=place
            need(int.from_bytes(data[p:p+4],'big')==expected&0xffffffff, 'Relocalisation du kit incohérente')
            need((-0x80000000<=target<0x80000000) if kind==4 else (-0x80000000<=target<=0xffffffff),
                 'Relocalisation RAM hors plage')
            data[p:p+4]=struct.pack('>I',target&0xffffffff)
            translated+=1
    meta['rust_ram']=dict(start=BASE,limit=LIMIT,bytes=length,rom=meta['initial'],sections=blocks,
                          symbols=names,relocations=translated,sha256=hashlib.sha256(data[-length:]).hexdigest())
    return bytes(data),meta


def verify(p,rec):
    count=rec['bytes']
    start=rec['rom']
    need(rec['start']==BASE and rec['limit']==LIMIT and 0<count<=LIMIT-BASE and count%2==0,'Carte de RAM Rust')
    need(start>=0x1000 and start%2==0 and start+count<=len(p),'Source des données Rust')
    need(hashlib.sha256(p[start:start+count]).hexdigest()==rec['sha256'],'Image de RAM Rust')
    # Vérifier les deux adresses, le compteur et la boucle de copie du kit.
    signature=bytes.fromhex('41f9')+struct.pack('>I',start)+bytes.fromhex('43f9')+struct.pack('>I',BASE)
    signature+=bytes.fromhex('303c')+struct.pack('>H',count//2-1)+bytes.fromhex('32d851c8fffc')
    need(p[0x400:0x780].count(signature)==1,'Copie de démarrage Rust')
