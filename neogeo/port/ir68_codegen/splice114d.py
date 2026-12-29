"""Liaison de deux grammaires FIX dans une seule banque de 128 Kio."""
from pathlib import Path
import struct
from object51 import Object
from city114c import uniform

def merge(d):
    # Le premier moteur ne produit que les encres 0..14.
    original=Path('tmp/bench114/fast.neo').read_bytes()[1052672:1183744]
    ext=Path('tmp/bench114c')
    tiles=bytearray((ext/'fix.bin').read_bytes())
    pixels=bytearray((ext/'tiles.idx').read_bytes())
    if not len(original)==len(tiles)==131072:raise ValueError('FIX')
    rules=list(struct.unpack('>65536H',(ext/'rules.bin').read_bytes()))
    free=iter(range(0xfc4,0x1000))
    swaps={}
    for i in range(0xf00):
        a=slice(32*i,32*i+32)
        if original[a]==tiles[a]:continue
        j=next(free,None)
        if j is None:raise ValueError('réserve FIX épuisée')
        if any((v&4095)==j for w,v in enumerate(rules) if ((w>>8)&15)!=15):
            raise ValueError('collision avec une tuile active')
        tiles[32*j:32*j+32]=tiles[a]
        tiles[a]=original[a]
        pixels[64*j:64*j+64]=pixels[64*i:64*i+64]
        pixels[64*i:64*i+64]=bytes(15 if x<4 and y<4 else i>>(8-4*(x//4+2*(y//4)-1))&15 for y in range(8)for x in range(8))
        swaps[i]=j
    for idx,v in enumerate(rules):
        if idx<0xf000 and v&4095 in swaps:rules[idx]=(v&0xf000)|swaps[v&4095]
    assert tiles[:0xf00*32]==original[:0xf00*32]
    raw=struct.pack('>65536H',*rules)
    for name,b in [('rules.bin',raw),('tiles.idx',pixels),('fix.bin',tiles)]:
        (d/name).write_bytes(b)
    # La spécialisation C réserve les indices jusqu'à 0xfc3.
    # D étend le contrôle aux indices relogés après le dernier de C.
    return swaps,table(raw,limit=0xfc4+len(swaps)),uniform(raw)

def kernel(d):
    obj=Object((d/'bridge.o').read_bytes())
    i=obj.names.index('.text.present114d')
    if any(s[1] in (4,9) and s[7]==i for s in obj.sh):
        raise ValueError('relocalisation inattendue')
    return bytes(obj.contents(i))

def link(p,items):
    """Refus de recouvrir des données préexistantes, hors zones remplacées."""
    spans=[]
    for base,data,limit,replace in items:
        if base%2 or base+len(data)>limit or limit>len(p):raise ValueError(hex(base))
        if not replace and any(p[base:base+len(data)]):raise ValueError('collision '+hex(base))
        if any(base<b and a<base+len(data) for a,b in spans):raise ValueError('double réservation')
        spans.append((base,base+len(data)))
        p[base:base+len(data)]=data
    return p
def table(raw,limit):
    """4096 décalages puis une page de 16 mots par suffixe modifié."""
    if len(raw)!=131072: raise ValueError('taille de la table Rust')
    src=struct.unpack('>65536H',raw)
    pages=bytearray(8192)
    for low in range(4096):
        group=src[low::4096]
        if all(v==(h<<12|low) for h,v in enumerate(group)):continue
        for h,v in enumerate(group):
            if v!=(h<<12|low) and (v>>12>=15 or not 0xf60<=v&4095<limit):
                raise ValueError('encre ou motif hors réserve')
        if len(pages)+32>32768:raise ValueError('index signé trop grand')
        struct.pack_into('>H',pages,low*2,len(pages))
        pages.extend(struct.pack('>16H',*group))
    for w in range(65536):
        offset=struct.unpack_from('>H',pages,(w&4095)*2)[0]
        got=struct.unpack_from('>H',pages,offset+2*(w>>12))[0] if offset else w
        if got!=src[w]: raise ValueError('page incohérente')
    return bytes(pages)


