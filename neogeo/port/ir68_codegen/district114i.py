"""Volumes statiques Rust et remplissage de rectangles après projection."""
from pathlib import Path
import struct
from object51 import Object
from reuse105 import assemble
from splice114d import link

def district(src,changes):
    """Réécrire les faces sans déplacer les effets, les identifiants ni les couches."""
    n=int.from_bytes(src[:2],'big')
    if not n or len(src)!=2+n*22 or len(changes)%22:raise ValueError('dimensions')
    result=bytearray(src)
    seen=set()
    for row in struct.iter_unpack('>H8hHH',changes):
        idx=row[0]
        if idx>=n or idx in seen:raise ValueError('indice de face')
        seen.add(idx)
        ink,axis=row[9:]
        if ink>14 or axis>1:raise ValueError('encre ou axe')
        for j in (1,5):
            a,l,r,z=row[j:j+4]
            if l>r or not 48<=z<=2032 or max(abs(a),abs(l),abs(r))>470:
                raise ValueError('coordonnées')
        off=2+idx*22
        if src[off+16] and src[off+17]!=ink:raise ValueError('encre de la surface porteuse')
        struct.pack_into('>8h',result,off,*row[1:9])
        struct.pack_into('>BH',result,off+17,ink,axis)
    return bytes(result)

def specialize(src,option):
    """Le profil inconnu conserve le balayage antérieur."""
    if option!='rect42':return src
    mark='forward:\n    move.w (a0),d7'
    if src.count(mark)!=1 or 'cmpi.w #42,d7' not in src or 'cmpi.w #79,d6' not in src:
        raise ValueError('balayage incompatible')
    test="""forward:
    tst.w 14(a6)
    bne.s generic
    move.l 2(a0),d0
    cmp.l 2(a1),d0
    bne.s generic
    jsr $7d00.l
    bra.w skip
generic:
    move.w (a0),d7"""
    return src.replace(mark,test)

def clip_panels(src):
    """Les enseignes à quatre phases gardent leur portée stricte."""
    mark='    divs.w d2,d0\nposition:'
    if src.count(mark)!=1:raise ValueError('panneaux incompatibles')
    return src.replace(mark,"""    divs.w d2,d0
    addi.w #40,d0
    asr.w #1,d0
    move.w 10(a0),d3
    tst.w d0
    bpl.s clipright
    add.w d0,d3
    ble.w reject
    sub.w d0,d6
    moveq #0,d0
clipright:
    moveq #40,d4
    sub.w d0,d4
    ble.w reject
    cmp.w d4,d3
    ble.s fit
    move.w d4,d3
fit:
    movea.w d6,a4
    bra.s height
position:""").replace('    move.w 2(a0),d1','height:\n    move.w 2(a0),d1')

def build(d):
    old=Path('tmp/bench114h')
    obj=Object((d/'district.o').read_bytes())
    i=obj.names.index('.ir68.district')
    if any(s[1] in (4,9) and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
    changes=bytes(obj.contents(i))
    (d/'district.bin').write_bytes(changes)
    original=(old/'scene1.bin').read_bytes()
    tower=district(original,changes)
    if tower!=(d/'scene1.bin').read_bytes():raise ValueError('désaccord du modèle')
    for file in ('anchors.bin','scene2.bin','tiles.idx','extra.fix','fast.ticks','slow.ticks','manual.ticks'):
        if (d/file).read_bytes()!=(old/file).read_bytes():raise ValueError(file)
    prev=(old/'paint.bin').read_bytes()
    paint=assemble(d,'paint',clip_panels((old/'paint.s').read_text()))
    src=(old/'draw.s').read_text()
    direct=assemble(d,'direct',specialize(src,'direct'))
    if direct!=(old/'draw.bin').read_bytes():raise ValueError('noyau de référence')
    draw=assemble(d,'draw',specialize(src,'rect42'))
    rect=assemble(d,'rect',Path(__file__).with_suffix('.s').read_text())
    for mode in ('fast','slow','direct'):
        base='fast' if mode=='direct' else mode
        p=bytearray((old/f'{base}.p1').read_bytes())
        if p[0x41000:0x41000+len(original)]!=original or p[0x9800:0x9b00]!=direct.ljust(768,b'\0'):
            raise ValueError('version des scènes ou collision')
        link(p,[(0x9800,direct if mode=='direct' else draw,0x9b00,True),(0x41000,tower,0x42000,True)])
        if p[0x7a00:0x7c00]!=prev.ljust(512,b'\0'):raise ValueError('peinture')
        link(p,[(0x7a00,paint,0x7c00,True)])
        if mode!='direct':link(p,[(0x7d00,rect,0x8000,False)])
        (d/f'{mode}.p1').write_bytes(p)
        if mode=='direct':continue
        cart=bytearray((old/f'{mode}.neo').read_bytes())
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        (d/f'{mode}.neo').write_bytes(cart)
    return dict(patches=len(changes)//22,elf_payload=len(changes),scene=len(tower),direct=len(direct),draw=len(draw),rect=len(rect),paint=len(paint),extra_fix=0)
