"""Allocation des indices FIX inaccessibles aux quatre encres de travail."""
import struct
from pathlib import Path
import numpy as np
from object51 import Object
from reuse105 import assemble
from splice114d import link

def cell(n,offset):
    return f"""    cmp.w {50*offset}(a0),d6
    beq.s bare{n}
    cmpi.w #$2525,{50*offset}(a0)
    bne.s leave{n}
    move.w {2240+2*offset}(a1),d5
    bra.s visible{n}
bare{n}:
    move.w {2*offset}(a1),d5
visible{n}:
    tst.w d5
    beq.s leave{n}
    move.w d5,{50*offset}(a0)
leave{n}:
"""

def specialize(src,option):
    if src.count('@CELLS@')!=1:raise ValueError('boucle absente')
    if option=='quad':body=''.join(cell(i,i)for i in range(4))
    else:body='    moveq #3,d4\ncolumn:\n'+cell(0,0)+"""    lea 50(a0),a0
    addq.l #2,a1
    dbra d4,column"""
    return src.replace('@CELLS@',body)

def check(data):
    if len(data)!=32:raise ValueError('taille')
    h,b,d,e=struct.unpack_from('>hhhH',data)
    if not 128<=h<=2048 or abs(b)>2048 or not -40<=d<=80 or e>4:raise ValueError('droite')
    for x in (-64,96):
        for z in (-24,56):
            step=int(2048*(b-x+((d*z)>>8))/h)
            if not -2304<=step<=-1280:raise ValueError('pente')
    for y,z,c,r,f,n in struct.iter_unpack('>hh4H',data[8:]):
        if not (abs(y)<=700 and 48<=z<=2032 and r<21 and 0<n<=40-f and c>>12<15 and c&15<15):
            raise ValueError('arête')
    return e

def reserve(changes,rules):
    if len(changes)%34 or len(rules)!=131072:raise ValueError('format FIX')
    slots={i for i in range(3840) if i&15==15 or i&240==240}
    for w,(dest,) in enumerate(struct.iter_unpack('>H',rules)):
        if all((w>>s)&15!=15 for s in (0,4,8,12)):slots.discard(dest&4095)
    picked={}
    for idx,raw in struct.iter_unpack('>H32s',changes):
        if idx not in slots or idx in picked:raise ValueError('collision FIX')
        picked[idx]=raw
    return slots,picked

def background(scene):
    """Supprimer la troisième bande si elle ne peut recouvrir que le sol uni.

    Contrat du pilote urbain : Y caméra nul, profondeur caméra de -24 à 56
    en seizièmes. Les lignes visibles 22..41 sont initialisées avec le mot 2.
    Une face verticale, un effet ou une intersection interdit cette réduction.
    """
    if len(scene)<68 or len(scene)!=2+22*int.from_bytes(scene[:2],'big'):return scene
    bands=list(struct.iter_unpack('>8h3H',scene[2:68]))
    if any(v[9:]!=(0,0) or not all(48<=v[k]<=2032 for k in (3,7)) for v in bands):return scene
    if bands[2][8]!=2:return scene
    for z in range(-24,57):
        def bounds(v):
            edges=[22+int(v[j]*1024/(16*v[j+3]-z)) for j in (0,4)]
            return min(edges),max(edges)
        if bounds(bands[2])[0]<=max(21,bounds(bands[0])[1],bounds(bands[1])[1]):return scene
    return (int.from_bytes(scene[:2],'big')-1).to_bytes(2,'big')+scene[2:46]+scene[68:]

def reachable(data):
    """Ensemble des entrées pour toutes les positions, y compris en manuel."""
    check(data)
    h,b,d,e=struct.unpack_from('>hhhH',data)
    keys=set()
    for z in range(-24,57):
        for x in range(-64,97):
            step=int(2048*(b-x+((d*z)>>8))/h)
            q=(160+d)*256+128+step*3
            for row in range(7):
                start=q//256
                q+=step
                slope=q//256-start
                if not 8<=start<304 or not -9<=slope<=-5:raise ValueError('projection hors écran')
                i=32*(row*5+slope+9)+4*(start%8)
                keys.update(range(i,i+4))
                keys.update(range(i+1120,i+1124))
        for j,(y,depth,base,r,f,n) in enumerate(struct.iter_unpack('>hh4H',data[8:])):
            phase=88+int(y*256/(depth*16-z))-8*r
            if 0<=phase<8:keys.add(2240+8*j+phase)
    return keys

def build(d):
    old=Path('tmp/bench114i')
    obj=Object((d/'ribbon.o').read_bytes())
    def section(name):
        i=obj.names.index('.ir68.'+name)
        if any(s[1]in(4,9)and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
        return bytes(obj.contents(i))
    data=section('lane')+section('lips')
    check(data)
    if data!=(d/'lane.bin').read_bytes():raise ValueError('hôte et cible')
    slots,picked=reserve((d/'extra.fix').read_bytes(),Path('tmp/bench114d/rules.bin').read_bytes())
    for k in ('fast','manual','slow'):
        if set(np.unique(np.fromfile(old/(k+'.video'),'>u2')&4095))&slots:raise ValueError('index explicite')
    table=(d/'ribbon.bin').read_bytes()
    if len(table)!=4512 or any(w not in (0,0x4444) and w&4095 not in picked for (w,) in struct.iter_unpack('>H',table)):
        raise ValueError('motif absent')
    all_tiles=len(picked)
    reach=reachable(data)
    trimmed=bytearray(len(table))
    for j in reach:trimmed[j*2:j*2+2]=table[j*2:j*2+2]
    selected={word&4095 for word, in struct.iter_unpack('>H',trimmed) if word not in (0,0x4444)}
    picked={k:picked[k]for k in sorted(selected)}
    (d/'used.bin').write_bytes(trimmed)
    atlas=bytearray((old/'tiles.idx').read_bytes())
    full=(d/'full.idx').read_bytes()
    for k in picked:atlas[k*64:k*64+64]=full[k*64:k*64+64]
    (d/'tiles.idx').write_bytes(atlas)
    tower=(d/'scene1.bin').read_bytes()
    reduced=background(tower)
    (d/'reduced.bin').write_bytes(reduced)
    src=bytearray((old/'scene1.bin').read_bytes())
    struct.pack_into('>H',src,2+22*2+16,2)
    struct.pack_into('>10h',src,2+22*3,40,-80,9,133,40,-80,9,133,4,0)
    if src!=tower:raise ValueError('quartier incompatible')
    for name in ('anchors.bin','scene2.bin','fast.ticks','slow.ticks','manual.ticks'):
        if (d/name).read_bytes()!=(old/name).read_bytes():raise ValueError(name)
    asm=Path(__file__).with_suffix('.s').read_text()
    direct=assemble(d,'direct',specialize(asm,'direct'))
    quad=assemble(d,'quad',specialize(asm,'quad'))
    legacy=Path('tmp/bench114h')
    base_city=(legacy/'city.bin').read_bytes()
    driver=assemble(d,'city',(legacy/'city.s').read_text().replace('    jsr $7a00.l','    jsr $7e00.l\n    jsr $7a00.l'))
    for mode in ('fast','slow','direct','plain'):
        control=mode in ('direct','plain')
        base='fast' if control else mode
        p=bytearray((old/f'{base}.p1').read_bytes())
        if p[0x9c00:0x9e00]!=base_city.ljust(512,b'\0') or p[0x41000:0x41000+len(tower)]!=(old/'scene1.bin').read_bytes():
            raise ValueError('version de départ')
        link(p,[(0x9c00,driver,0x9e00,True),(0x7e00,direct if mode=='direct' else quad,0x8000,False),
             (0x41000,tower if control else reduced.ljust(len(tower),bytes(1)),0x42000,True),(0x58000,table if control else trimmed,0x59200,False),(0x59200,data,0x59400,False)])
        (d/f'{mode}.p1').write_bytes(p)
        if control:continue
        cart=bytearray((old/f'{mode}.neo').read_bytes())
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        for idx,raw in picked.items():
            pos=1052672+idx*32
            cart[pos:pos+32]=raw
        (d/f'{mode}.neo').write_bytes(cart)
    return dict(scene=len(reduced),original=len(tower),candidates=all_tiles,reachable=len(reach),driver=len(driver),direct=len(direct),quad=len(quad),table=len(table),model=len(data),slots=len(slots),used=len(picked),left=len(slots)-len(picked))
