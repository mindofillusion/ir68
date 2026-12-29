"""Liaison de pistes synchrones issues d'une section Rust et de bandes à double ancrage."""
from object51 import Object
from reuse105 import assemble
from fixpack114e import unpack
from pathlib import Path
import struct
def validate(keys,mesh):
    if len(keys)!=720 or len(mesh)<2:raise ValueError('dimensions')
    tracks=list(struct.iter_unpack('>Hhhh',keys))
    times=[q[0]for q in tracks[:10]]
    if times[0]!=0 or times[-1]!=660 or any(b<=a for a,b in zip(times,times[1:])):
        raise ValueError('bornes ou ordre')
    for i in range(0,90,10):
        part=tracks[i:i+10]
        if [q[0]for q in part]!=times:raise ValueError('horloges différentes')
        if any(not -32768<=v-u<=32767 for a,b in zip(part,part[1:]) for u,v in zip(a[1:],b[1:])):
            raise ValueError('delta hors MULS')
    n=int.from_bytes(mesh[:2],'big')
    if not n or len(mesh)!=2+24*n:raise ValueError('taille des bandes')
    for row in struct.iter_unpack('>12h',mesh[2:]):
        if not (0<=row[8]<15 and row[9] in (0,1)):raise ValueError('encre ou axe')
        for side in range(2):
            axis,l,r,z=row[4*side:4*side+4]
            idx=row[10+side]
            if idx not in range(6,54,6) or r<l:raise ValueError('origine')
            for j in range(10):
                eye=tracks[j][1:];p=tracks[j+idx//6*10][1:]
                x,y,w=[a-b for a,b in zip(p,eye)]
                if row[9]:x,y=y,x
                if not (513<=w+z*16<=32766 and max(abs(x+l*16),abs(x+r*16),abs(y+axis*16))<7552):
                    raise ValueError('domaine de projection')
    return n

def build(d):
    old=Path('tmp/bench114d')
    obj=Object((d/'tracks.o').read_bytes())
    i=obj.names.index('.ir68.tracks')
    if any(s[1] in (4,9) and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
    keys=bytes(obj.contents(i))
    mesh=(d/'mesh.bin').read_bytes()
    if keys!=(d/'paths.bin').read_bytes():raise ValueError('hôte et cible')
    count=validate(keys,mesh)
    src=(old/'draw.s').read_text()
    scan=src[src.index('    movea.l a6,a0'):src.index('project:')].replace('lea 22(a5)','lea 24(a5)')
    asm=Path(__file__).with_suffix('.s').read_text().replace('@SCAN@',scan).replace('@DIV@',src[src.index('perspective:'):])
    direct=assemble(d,'direct',asm)
    kernel=assemble(d,'project',specialize(asm,'span42'))
    route=(old/'route.s').read_text()
    route=route.replace('    jsr $9800.l','''    cmpa.l #$47000,a5
    bne.s runway_draw
    jsr $6a00.l
    bra.s prepared
runway_draw:
    jsr $9800.l
prepared:''')
    # Le temps de vol dans d6 est en rafraîchissements.
    route=route[:route.index('    clr.w 20(a6)',route.index('flight:'))]+route[route.index('    moveq #3,d0',route.index('flight:')):]
    route=assemble(d,'route',route)
    pal=(d/'flight.pal').read_bytes()
    stream=(d/'stream.pal').read_bytes()
    if len(pal)!=514 or unpack(stream)!=pal:raise ValueError('palette')
    for mode in ('fast','slow'):
        base=Path('tmp/bench114e')
        p=bytearray((base/f'{mode}.p1').read_bytes())
        for at,blob,size in [(0x6a00,kernel,1536),(0x54000,keys,4096),(0x55000,mesh,4096)]:
            if len(blob)>size or any(p[at:at+size]):raise ValueError('zone programme')
            p[at:at+len(blob)]=blob
        oldroute=(old/'route.bin').read_bytes()
        if p[0x8c00:0x8e00]!=oldroute.ljust(512,b'\0') or len(route)>512:raise ValueError('aiguillage')
        p[0x8c00:0x8e00]=route.ljust(512,b'\0')
        p[0x45000:0x45000+514]=pal
        p[0x45400:0x45400+94]=stream
        cart=bytearray((base/f'{mode}.neo').read_bytes())
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        (d/f'{mode}.p1').write_bytes(p)
        (d/f'{mode}.neo').write_bytes(cart)
        if mode=='fast':
            p[0x6a00:0x7000]=direct.ljust(1536,b'\0')
            (d/'direct.p1').write_bytes(p)
    return dict(direct=len(direct),code=len(kernel),route=len(route),previous_route=len(oldroute),keys=len(keys),mesh=len(mesh),faces=count,workspace=54)

def specialize(src,variant):
    """Le profil direct sert de témoin et de repli."""
    if variant!='span42':return src
    if src.count('horiz:')!=1 or src.count('project:')!=1 or src.count('column:')!=1:
        return src
    # Les huit lignes du bas sont explicitement remplacées par le lecteur FIX.
    src=src.replace('    moveq #0,d0\n    moveq #7,d1\n    bsr.w band\n','')
    src=src.replace('    cmpi.w #50,d7','    cmpi.w #42,d7').replace('#49,d6','#41,d6')
    src=src.replace('    move.w d2,18(a6)','    tst.w d2\n    bmi.w skip\n    move.w d2,18(a6)')
    # Les sauts locaux traversent désormais le corps déroulé.
    src=src.replace('bmi.s advance','bmi.w advance').replace('bne.s vert','bne.w vert').replace('bge.s skip','bge.w skip')
    src=src[:src.index('horiz:')]+"""horiz:
    neg.w d6
    add.w d6,d6
    lea lastword(pc),a1
    jmp (a1,d6.w)
    rept 79
    move.w d5,(a0)+
    endr
lastword:
    move.w d5,(a0)+
    bra.w advance
"""+src[src.index('vert:'):]
    # Les points isolés et les extrémités pincées n'exigent que deux divisions.
    src=src.replace('    ext.l d1\n    asl.l #6,d1','    cmp.w d1,d2\n    beq.s single\n    ext.l d1\n    asl.l #6,d1')
    src=src.replace('origin:\n','''    bra.s origin
single:
    ext.l d1
    asl.l #6,d1
    divs.w d3,d1
    move.w d1,d2
origin:
''')
    return src

