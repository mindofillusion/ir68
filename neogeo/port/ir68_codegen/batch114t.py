"""Abaissement local de la boucle Rust de projection pour le MC68000.

Seul le corps de boucle validé est remplacé, dans la section ELF.
Le prologue Rust, son chemin n=0 et l'épilogue conservent leurs adresses.
Un autre encodage, une relocation inattendue ou une autre ABI désactive la passe.
"""
import struct
import tempfile,subprocess,os
from pathlib import Path
from lower import check,Keep
from object51 import Object
from verify68 import require,verify_batch

# Émission rustc 1.85.1 pour la cible m68k. Seule l'adresse de la table varie.
PRE=bytes.fromhex("""
9ffc0000 003448ef 1cfc0010 262f0040 0c830000 00006700 00c0282f 0044286f
003c266f 00382a04 cabc0000 001fd8bc 00000006 c8bc0000 001f247c
""")
START=bytes.fromhex("701548ef 0001000c 705448ef 00010008")
BODY=bytes.fromhex("""
2013eaa0 c0bc0000 ffff2c2b 0004222b 00082e80 e8a9e389 3e321800 cebc0000
ffff2f47 0004eaa6 4eb90000 08002400 2f470004 ccbc0000 ffff2e86 4eb90000
08004cef 0002000c e2a04cef 00020008 9280c2bc 0000ffff ea82c4bc ffff0000
8481d4bc 00a00000 2882200c d0bc0000 0004220b d2bc0000 000cd6bc ffffffff
26412840 6600ff7a
""")
END=bytes.fromhex("4cef1cfc 0010dffc 00000034 4e75")


def specialize(obj,name):
    section=".text."+name
    if obj.names.count(section)!=1:return None
    ix=obj.names.index(section)
    raw=obj.contents(ix)
    if len(raw)!=len(PRE)+4+len(START+BODY+END):return None
    # MOVEQ #Y et ADDI.L #(X << 16). Les seules valeurs variables
    # autorisées en plus de la table sont les immédiats du centre écran.
    pos=BODY.index(bytes.fromhex("d4bc00a00000"))+2
    cx=struct.unpack_from(">H",raw,len(PRE)+4+len(START)+pos)[0]
    cy=raw[len(PRE)+4+9]
    if not (0<=cx<=320 and 0<=cy<=127):return None
    start=START[:9]+bytes([cy])+START[10:]
    body=BODY[:pos]+struct.pack(">H",cx)+BODY[pos+2:]
    src=PRE+bytes(4)+start+body.replace(bytes.fromhex("4eb900000800"),bytes.fromhex("4eb900000000"))+END
    if obj.contents(ix)!=src:return None
    rel=[i for i,h in enumerate(obj.sh) if h[1]==4 and h[7]==ix]
    if len(rel)!=1:return None
    entries=list(struct.iter_unpack(">IIi",obj.contents(rel[0])))
    if [r[0] for r in entries]!=[60,122,142]:return None
    syms=obj.syms[obj.sh[rel[0]][6]]
    if syms[entries[0][1]>>8][1]==0:return None
    # a3 = src, a4 = dst, d3 = n, d4 = s+6, d5 = s, a2 = réciproques.
    # SWAP suivi de ASR.W #5 extrait les bits 21..31 avec leur signe.
    asm=f"""    org $0
again:
    move.l (a3)+,d0
    move.l (a3)+,d6
    move.l (a3)+,d1
    lsr.l d4,d1
    add.w d1,d1
    move.w (a2,d1.w),d7
    asr.l d5,d0
    asr.l d5,d6
    muls.w d7,d0
    muls.w d7,d6
    swap d0
    swap d6
    asr.w #5,d0
    asr.w #5,d6
    addi.w #{cx},d0
    moveq #{cy},d1
    sub.w d6,d1
    move.w d0,(a4)+
    move.w d1,(a4)+
    subq.l #1,d3
    bne.s again
"""
    with tempfile.TemporaryDirectory() as td:
        path=Path(td)/"loop.s"
        path.write_text(asm)
        dest=path.with_suffix(".bin")
        subprocess.run([os.environ.get("IR68_VASM","./vasmm68k_mot"),"-quiet","-m68000","-Fbin","-o",dest,path],check=True)
        opt=dest.read_bytes()
    size=len(START+BODY)
    pad=size-len(opt)-2

    require(0<=pad<=126 and pad%2==0,"Taille de la boucle")
    magic=bytes.fromhex("51abcdef")
    block=PRE+magic+opt+bytes([0x60,pad])+bytes.fromhex("4e71")*(pad//2)+END
    staged=Object(bytes(obj.raw))
    try:staged.replace(name,block,True)
    except Keep:return None
    addr=struct.pack(">I",0x4000)
    audit=verify_batch(PRE+addr+start+body+END,block.replace(magic,addr),center=(cx,cy))
    require(audit["cycles_selected"]<audit["cycles_rust"],"Aucun gain sur les lots de contrôle")
    obj.raw[:]=staged.raw
    return dict(kind="verified-batch",before=len(src),after=len(block),checks=audit,asm=asm)


def check_link(elf,layout,p1,summary):
    # Vérifie aussi la résolution réelle de la table, après placement du code.
    obj=Object(elf)
    linked={}
    for name,item in summary.items():
        if item['kind']!='verified-batch':continue
        section='.text.'+name
        i=obj.names.index(section)
        code=obj.contents(i)
        slots=[s for s in layout['sections'] if s['nom']==section]
        require(len(slots)==1 and slots[0]['octets']==len(code),"Section 3D absente ou tronquée")
        start=slots[0]['adresse']
        require(start>=4096 and start%2==0 and start+len(code)<=layout['initial'],"Adresse de projection")
        actual=p1[start:start+len(code)]
        k=len(PRE)
        require(len(actual)==len(code) and actual[:k]==code[:k] and actual[k+4:]==code[k+4:],"Projection altérée au lien")
        lut=struct.unpack_from(">I",actual,k)[0]
        table=struct.pack(">1024h",*(min(32767,8388608//max(1,x)) for x in range(1024)))
        require(4096<=lut<=layout['initial']-len(table) and lut%2==0 and p1[lut:lut+len(table)]==table,"Table de projection altérée au lien")
        linked[name]=dict(address=start,table=lut)
    return linked
