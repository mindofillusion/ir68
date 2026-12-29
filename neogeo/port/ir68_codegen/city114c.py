"""Profil 114C pour une caméra XZ et des surfaces opaques. Liaison stricte."""
from object51 import Object
from reuse105 import assemble
from pathlib import Path
import struct

def compile_city(d):
    obj=Object((d/'urban.o').read_bytes())
    if bytes(obj.contents(obj.names.index('.ir68.city'))) != struct.pack('>7H',114,3,80,50,64,22,20):
        raise ValueError('ABI des surfaces')
    i=obj.names.index('.text.span114c')
    if any(s[1] in (4,9) and s[7]==i for s in obj.sh):
        raise ValueError('relocalisation inattendue')
    raster=assemble(d,'draw',Path(__file__).with_name('city114b.s').read_text())
    return raster,bytes(obj.contents(i))

def validate(blob):
    # Le profil borne la caméra à X dans [-4,6], Z dans [-8,12], Y nul.
    if len(blob)<2 or len(blob)>4096 or len(blob)==2 or 22*int.from_bytes(blob[:2],'big')!=len(blob)-2:
        raise ValueError('taille de scène')
    for words in struct.iter_unpack('>11h',blob[2:]):
        if not(0<=words[8]<=14 and words[9] in (0,1) and words[10] in (0,1,2,5,6,7,8,9,10)):
            raise ValueError('style')
        for k in (0,4):
            a,l,h,z=words[k:k+4]
            if l>h or max(map(abs,(a,l,h)))>474 or not 44<=z<=2039:
                raise ValueError('projection hors domaine')
    return blob

def table(raw):
    """4096 décalages puis une page de 16 mots par suffixe modifié."""
    if len(raw)!=131072: raise ValueError('taille de la table Rust')
    src=struct.unpack('>65536H',raw)
    pages=bytearray(8192)
    for low in range(4096):
        group=src[low::4096]
        if all(v==(h<<12|low) for h,v in enumerate(group)):continue
        for h,v in enumerate(group):
            if v!=(h<<12|low) and (v>>12>=15 or not 0xf60<=v&4095<0xfc4):
                raise ValueError('encre ou motif hors réserve')
        if len(pages)+32>32768:raise ValueError('index signé trop grand')
        struct.pack_into('>H',pages,low*2,len(pages))
        pages.extend(struct.pack('>16H',*group))
    for w in range(65536):
        offset=struct.unpack_from('>H',pages,(w&4095)*2)[0]
        got=struct.unpack_from('>H',pages,offset+2*(w>>12))[0] if offset else w
        if got!=src[w]: raise ValueError('page incohérente')
    return bytes(pages)

def specialize(src,fast=True,blank=False):
    """Deux chemins strictement équivalents, y compris pour le noir."""
    marker='    move.w d0,(a1)+'
    begin='    rept 25\n'
    end='    endr\n'
    if src.count(begin)!=1 or src.count('pack111:')!=1:
        raise ValueError('boucle de conversion inconnue')
    prefix,tail=src.split(begin)
    body,suffix=tail.split(end,1)
    if body.count(marker)!=1 or body.count('    lea 318(a2),a2')!=1:
        raise ValueError('corps non qualifié')
    prefix=prefix.replace('pack111:', '    lea $18000.l,a3\n    lea $16000.l,a4\npack111:')
    parts=[]
    if blank:
        prefix=prefix.replace('pack111:', '    moveq #0,d4\npack111:')
        suffix='    move.l d4,(a1)+\n    move.l d4,(a1)+\n'+suffix
    for j in range(21 if blank else 25):
        if fast:
            parts.append(f"""    move.l (a2),d0
    cmp.l 160(a2),d0
    bne.s detail{j}
    cmp.w (a2),d0
    bne.s detail{j}
    add.w d0,d0
    move.w (a4,d0.w),(a1)+
    lea 320(a2),a2
    bra.s next{j}
detail{j}:
""")
        parts.append(body.replace(marker,f"""    move.w d0,d1
    andi.w #4095,d1
    add.w d1,d1
    move.w (a3,d1.w),d2
    beq.s keep{j}
    move.w d0,d1
    rol.w #4,d1
    and.w d5,d1
    add.w d1,d1
    add.w d2,d1
    move.w (a3,d1.w),d0
keep{j}:
    move.w d0,(a1)+"""))
        parts.append(f'next{j}:\n')
    return prefix+''.join(parts)+suffix

def uniform(raw):
    # Le mot uniforme sera lu dans la table sans recomposition.
    values=[struct.unpack_from('>H',raw,2*i*0x1111)[0]for i in range(16)]
    return struct.pack('>16H',*values)

def instrument_strip(scenes,rules):
    """Élimination d'une occultation finale seulement si la preuve est globale."""
    last=struct.pack('>11h',20,-40,39,64,27,-40,39,64,0,0,1)
    if not scenes or rules[:2]!=bytes(2) or not all(len(s)>=46 and s[-22:]==last for s in scenes):
        return False,scenes
    return True,[validate((int.from_bytes(s[:2],'big')-1).to_bytes(2,'big')+s[2:-22]) for s in scenes]

