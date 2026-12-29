"""Ajouter la routine sélectionnée et les tables de paires au programme P1."""
import struct,hashlib,subprocess,tempfile,os
from pathlib import Path
from pair_program94 import profile,emit
from object51 import Object

def need(ok,message):
    if not ok:raise ValueError(message)

def check_table(data):
    need(4864<=len(data)<=13056 and len(data)%2==0,'Taille de la table')
    words=struct.unpack('>'+str(len(data)//2)+'H',data)
    stream=words[2432:]
    for desc in words[384:2432]:
        n=desc&15
        need(n or not desc,'Liste vide non canonique')
        at=desc>>4
        for _ in range(n):
            need(0<=at<len(stream),'Dépassement du flux')
            v=stream[at]
            if v&0x8000:
                need((v&32767)<at,'Renvoi invalide')
                at=v&32767
                v=stream[at]
            need(not v&0x8001,'Paire ou renvoi invalide')
            at-=1

def install(cart,p1,elf,table,variant,limit=1048576):
    """Retourner la cartouche, sa P1 utile grand-boutiste et le relevé de placement."""
    need(len(cart)>=4096+1048576 and cart[:4]==b'NEO\x01' and
        struct.unpack_from('<I',cart,4)[0]==1048576,'Image de cartouche')
    plan=profile(Object(elf))
    need(plan is not None,'Profil .ir68.pairs absent')
    addr=plan[0]
    entry=addr-768
    need(4096<=len(p1)<=entry and len(p1)%2==0,'Chevauchement du programme')
    need(addr+len(table)<=min(limit,1048576),'Budget P1')
    need(variant in ('loop','unroll'),'Variante inconnue')
    check_table(table)
    current=cart[4096:4096+1048576]
    need(current[0::2]==p1[1::2].ljust(524288,b'\0') and
         current[1::2]==p1[0::2].ljust(524288,b'\0'),'Programme d’origine divergent')
    # Le compilateur émet un JSR absolu vers le point d'entrée.
    need((b'\x4e\xb9'+struct.pack('>I',entry))in p1[4096:],'Appel de la routine absent')
    with tempfile.TemporaryDirectory()as wd:
        source=Path(wd)/'pairs.s'
        dest=source.with_suffix('.bin')
        source.write_text(emit(plan,variant=='unroll'))
        subprocess.run([os.environ.get('IR68_VASM','./vasmm68k_mot'),'-quiet','-m68000','-Fbin','-o',dest,source],check=True)
        code=dest.read_bytes()
    need(0<len(code)<=768 and not len(code)%2,'Espace de code insuffisant')
    linked=p1.ljust(entry,b'\0')+code.ljust(768,b'\0')+table
    raw=bytearray(cart)
    raw[4096:4096+len(linked):2]=linked[1::2]
    raw[4097:4096+len(linked):2]=linked[0::2]
    meta=dict(variant=variant,base=len(p1),entry=entry,code=len(code),table=addr,data=len(table),
              used=len(linked),padding=addr-len(p1)-len(code),
              sha256=hashlib.sha256(raw).hexdigest())
    return bytes(raw),linked,meta
