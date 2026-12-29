"""Liaison de la transition issue du rendu Rust. Aucun accès aux captures."""
from pathlib import Path
import struct
from object51 import Object
from reuse105 import assemble
from splice114d import link
from hold114l import validate

def verify(data,a,b):
    if len(a)!=2000 or len(b)!=2000 or len(data)<2:raise ValueError('taille')
    n=int.from_bytes(data[:2],'big')
    if n>840 or len(data)!=2+6*n:raise ValueError('nombre de cases')
    nxt=0
    image=bytearray(a)
    for off,u,v in struct.iter_unpack('>HHH',data[2:]):
        if off<nxt or off%2 or off>=2000 or off//2%25>=21 or u==v:raise ValueError('offset')
        if struct.unpack_from('>H',image,off)[0]!=u:raise ValueError('source')
        struct.pack_into('>H',image,off,v)
        nxt=off+2
    if image!=b:raise ValueError('transition incomplète')

def specialize(s,view,cache):
    x,z=struct.unpack('>hh',view)
    if not -64<=x<=96 or not -128<=z<=128:raise ValueError('caméra')
    s=s[:s.index('center:')]+'center:\n'+s[s.index('plantcam:'):]
    s=s[:s.index('duration:')]+f'''duration:
    cmpa.l #$41000,a5
    bne.s framed
    move.w #{x},22(a6)
    move.w #{z},24(a6)
'''+s[s.index('framed:'):]
    if not cache:return s.replace('    jsr $7a00.l','    jsr $7a00.l\n    moveq #0,d0\n    add.w d0,d0')
    s=s[:s.index('    cmpa.l #$41000,a5',s.index('cold:'))]+s[s.index('factory:'):]
    return s.replace('stable:\n','''stable:
    cmpa.l #$41000,a5
    bne.s other
    jsr $6d20.l
    bra.w done
other:
    move.w #$ffff,$1027d4.l
''')

def build(d):
    old=Path('tmp/bench114l')
    obj=Object((d/'relight.o').read_bytes())
    def section(name):
        i=obj.names.index('.ir68.'+name)
        if any(s[1] in (4,9)and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
        return bytes(obj.contents(i))
    view=section('view')
    validate(section('band'),section('vents'),(d/'scene2.bin').read_bytes())
    for name in ('anchors.bin','scene2.bin','tiles.idx','fast.ticks','slow.ticks','manual.ticks'):
        if (d/name).read_bytes()!=(old/name).read_bytes():raise ValueError(name)
    src=(old/'city.s').read_text()
    direct=assemble(d,'direct',specialize(src,view,False))
    city=assemble(d,'city',specialize(src,view,True))
    kernel=assemble(d,'lighting',Path(__file__).with_suffix('.s').read_text().replace('VIEW',view.hex()))
    data=(d/'transition.bin').read_bytes()
    maps=(d/'slow.map').read_bytes()
    verify(data,maps[2000:4000],maps[4000:6000])
    if maps[2000:4000]!=maps[6000:8000]:raise ValueError('retour')
    scene=(d/'scene1.bin').read_bytes()
    previous=(old/'scene1.bin').read_bytes()
    if len(scene)!=2+22*int.from_bytes(scene[:2],'big') or len(scene)<len(previous):raise ValueError('scène')
    for s in struct.iter_unpack('>8h3H',scene[2:]):
        if s[8]&255>14 or s[9]>1 or s[10] not in [0,1,2,5,6,7]:raise ValueError('encre ou couche')
        for k in (0,4):
            if s[k+1]>s[k+2] or max(map(abs,s[k:k+3]))>474 or not 40<=s[k+3]<=2032:raise ValueError('surface')
    for mode in ('fast','slow','direct','drift'):
        base='slow' if mode=='slow' else 'fast'
        p=bytearray((old/f'{base}.p1').read_bytes())
        prior=(old/'city.bin').read_bytes()
        if p[0x9c00:0x9e00]!=prior.ljust(512,b'\0') or p[0x41000:0x41000+len(scene)]!=previous.ljust(len(scene),b'\0'):
            raise ValueError('version de départ')
        driver=prior if mode=='drift' else direct if mode=='direct' else city
        link(p,[(0x9c00,driver.ljust(512,b'\0'),0x9e00,True),(0x6d20,kernel,0x7000,False),
                (0x41000,scene,0x41464,True),(0x59800,data,0x60000,False)])
        (d/f'{mode}.p1').write_bytes(p)
        if mode not in ('fast','slow'):continue
        cart=bytearray((old/f'{base}.neo').read_bytes())
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        (d/f'{mode}.neo').write_bytes(cart)
    return dict(scene=len(scene),original=len(previous),driver=len(city),direct=len(direct),prior=len(prior),kernel=len(kernel),key=6,table=len(data),cells=(len(data)-2)//6)
