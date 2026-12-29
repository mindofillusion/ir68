"""Compile les panneaux en objets FIX et ajuste les intervalles des coupes."""
from pathlib import Path
import struct
from object51 import Object
from reuse105 import assemble
from splice114d import link

def validate(data,cuts):
    if len(data)%12 or not 1<=len(data)//12<=127:raise ValueError('plaques')
    for x,y,z,c,start,width in struct.iter_unpack('>hhhHHH',data):
        if not (-470<=x<=470 and -480<=y<=480 and 48<=z<=2032 and c<15):
            raise ValueError('projection')
        if not 1<=width<=40 or not 4050<=start<=4067-width:raise ValueError('tuile')
    if not cuts or sorted(dict(cuts).items())!=cuts or any(n<2 or n>5 for t,n in cuts):
        raise ValueError('horloge')
    t=0;poses=[]
    while t<498:
        poses.append(t)
        if t//3!=len(poses)-1:raise ValueError('calendrier')
        t+=dict(cuts).get(t,3)
    if t!=498 or len(poses)!=166 or not set(dict(cuts))<=set(poses):raise ValueError('durée')
    return poses

def city(src,cuts):
    a=src.index('    tst.w $43000.l')
    b=src.index('cut:',a)
    src=src[:a]+src[b:]
    a=src.index('    move.l d6,d1',src.index('stopkey:'))
    b=src.index('duration:',a)
    body="""    cmpa.l #$40000,a5
    bne.s center
    move.l d6,d1
    add.l d1,d1
    divu.w #3,d1
    subi.w #64,d1
    move.w d1,22(a6)
    move.l d6,d1
    lsl.l #2,d1
    divu.w #3,d1
    subi.w #128,d1
    bra.s forward
center:
    cmpa.l #$41000,a5
    bne.s plantcam
    move.l d6,d1
    divu.w #5,d1
    subi.w #27,d1
    move.w d1,22(a6)
    move.l d6,d1
    divu.w #3,d1
    subi.w #24,d1
    bra.s forward
plantcam:
    move.l d6,d1
    lsr.w #2,d1
    subi.w #24,d1
    move.w d1,22(a6)
    move.l d6,d1
    divu.w #3,d1
    subi.w #32,d1
forward:
    move.w d1,24(a6)
    move.w $102816.l,d1
    moveq #3,d0
"""
    for t,n in cuts:
        if n!=3:body+=f"""    cmpi.w #{t},d1
    bne.s test{t}
    moveq #{n},d0
    bra.w duration
test{t}:
"""
    src=src[:a]+body+src[b:]
    src=src.replace('duration:\n','''duration:
    tst.w $43000.l
    bne.s framed
    cmpa.l #$41000,a5
    bne.s framed
    move.w #-4,22(a6)
    move.w #16,24(a6)
framed:
''')
    return src.replace('beq.s duration','beq.w duration').replace('    jsr $9800.l','''    move.l a5,-(sp)
    jsr $9800.l
    movea.l (sp)+,a5
    cmpa.l #$41000,a5
    bne.s done
    jsr $7a00.l
done:''')
def build(d):
    obj=Object((d/'wallmarks.o').read_bytes())
    def section(name):
        i=obj.names.index('.ir68.'+name)
        if any(s[1]in(4,9)and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
        return bytes(obj.contents(i))
    panels=section('panels')
    if panels!=(d/'anchors.bin').read_bytes():raise ValueError('panneaux hôte')
    cuts=list(struct.iter_unpack('>HH',section('cuts')))
    steps=validate(panels,cuts)
    if struct.pack('>166H',*steps)!=(d/'fast.ticks').read_bytes():raise ValueError('calendrier cible')
    extra=(d/'extra.fix').read_bytes()
    if len(extra)!=544:raise ValueError('banque')
    old=Path('tmp/bench114d')
    src=city((old/'city.s').read_text(),cuts)
    driver=assemble(d,'city',src)
    asm=Path(__file__).with_suffix('.s').read_text().replace('@COUNT@',str(len(panels)//12-1))
    paint=assemble(d,'paint',asm)
    scene=(d/'scene.bin').read_bytes()
    if len(scene)!=2+22*int.from_bytes(scene[:2],'big'):raise ValueError('géométrie')
    if any((v&4095)>=4050 for w,(v,) in enumerate(struct.iter_unpack('>H',(old/'rules.bin').read_bytes())) if 15 not in ((w>>12),(w>>8)&15,(w>>4)&15,w&15)):
        raise ValueError('collision de la banque')
    base=Path('tmp/bench114f')
    for mode in ('fast','slow'):
        p=bytearray((base/f'{mode}.p1').read_bytes())
        if p[0x9c00:0x9e00]!=(old/'city.bin').read_bytes().ljust(512,b'\0'):raise ValueError('version')
        link(p,[(0x9c00,driver,0x9e00,True),(0x7a00,paint,0x8000,False),(0x56000,panels,0x57000,False),(0x41000,scene,0x42000,True)])
        cart=bytearray((base/f'{mode}.neo').read_bytes())
        at=1052672+4050*32
        cart[at:at+len(extra)]=extra
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        (d/f'{mode}.neo').write_bytes(cart)
        (d/f'{mode}.p1').write_bytes(p)
    return dict(driver=len(driver),paint=len(paint),anchors=len(panels),scene=len(scene),patterns=len(extra),cuts=cuts)

