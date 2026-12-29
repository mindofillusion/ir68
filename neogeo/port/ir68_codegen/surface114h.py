"""Liaison de modèles encrés, de faces identifiées et de colonnes projetées."""
from pathlib import Path
import struct
from object51 import Object
from reuse105 import assemble
from splice114d import link
from tracks114f import specialize
from wallmarks114g import validate

def records(raw,owners,scene):
    tags=set()
    for row in struct.iter_unpack('>11H',scene[2:]):
        if row[8]&255>14:raise ValueError('encre')
        tags.add(row[8])
    if len(owners)!=40 or len(raw)!=240:raise ValueError('nombre de plaques')
    result=bytearray()
    for n,(tag,) in enumerate(struct.iter_unpack('>H',owners)):
        piece=raw[12*n:12*n+12]
        _,_,_,ink,first,width=struct.unpack('>6H',piece)
        token=tag<<8|ink
        if not 1<=tag<=255 or token not in tags:raise ValueError('face absente')
        if first==4050 and width!=3:raise ValueError('largeur des variantes')
        result.extend(piece+struct.pack('>HH',token,token))
    return bytes(result)

def build(d):
    root=Path(__file__).parent
    old=Path('tmp/bench114g')
    obj=Object((d/'surface_id.o').read_bytes())
    def section(name):
        i=obj.names.index('.ir68.'+name)
        if any(s[1]in(4,9)and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
        return bytes(obj.contents(i))
    raw=section('panels')
    tags=section('owners')
    data=(d/'anchors.bin').read_bytes()
    if any(data[i*14:i*14+14]!=raw[i*12:i*12+12]+tags[2*i:2*i+2]for i in range(20)):
        raise ValueError('divergence des compilations')
    cuts=list(struct.iter_unpack('>HH',section('cuts')))
    validate(raw,cuts)
    if raw!=(old/'anchors.bin').read_bytes() or (d/'fast.ticks').read_bytes()!=(old/'fast.ticks').read_bytes():
        raise ValueError('version du quartier')
    tower=(d/'scene1.bin').read_bytes()
    factory=(d/'scene2.bin').read_bytes()
    for scene in [tower,factory]:
        if len(scene)!=2+22*int.from_bytes(scene[:2],'big'):raise ValueError('géométrie')
    panels=records(raw,tags,tower)
    vents=section('vents')
    if len(vents)!=24:raise ValueError('colonnes')
    for x,y,z,height in struct.iter_unpack('>hhhH',vents):
        if not(-470<=x<=470 and -480<=y<=480 and 48<=z<=2032 and 1<=height<=4):
            raise ValueError('portée')
    extra=(d/'extra.fix').read_bytes()
    if len(extra)!=29*32:raise ValueError('motifs')
    paint=assemble(d,'paint',(root/'surface114h.s').read_text())
    burner=assemble(d,'burner',(root/'vent114h.s').read_text())
    s=(old/'city.s').read_text()
    s=s.replace('    bne.s done\n    jsr $7a00.l','''    bne.s factory
    jsr $7a00.l
    bra.s done
factory:
    cmpa.l #$42000,a5
    bne.s done
    jsr $7c00.l''')
    driver=assemble(d,'city',s)
    # La branche des détails lit déjà seulement l'octet bas avec MOVEP.
    s=Path('tmp/bench114e/urban.s').read_text()
    marker='    add.w d0,d0\n    move.w (a4,d0.w),(a1)+'
    if s.count(marker)!=21:raise ValueError('lecteur non reconnu')
    reader=assemble(d,'reader',s.replace(marker,'    and.w d5,d0\n'+marker))
    src=Path('tmp/bench114d/draw.s').read_text()
    direct=Path('tmp/bench114d/draw.bin').read_bytes()
    tuned=assemble(d,'draw',specialize(src,'span42'))
    for mode in ('fast','slow','direct'):
        base='fast' if mode=='direct' else mode
        p=bytearray((old/f'{base}.p1').read_bytes())
        for at,previous,limit in [(0x7a00,old/'paint.bin',0x7c00),(0x9020,Path('tmp/bench114e/urban.bin'),0x9800),
            (0x9800,Path('tmp/bench114d/draw.bin'),0x9b00),(0x9c00,old/'city.bin',0x9e00)]:
            if p[at:limit]!=previous.read_bytes().ljust(limit-at,b'\0'):raise ValueError(hex(at))
        link(p,[(0x9c00,driver,0x9e00,True),(0x7a00,paint,0x7c00,True),(0x7c00,burner,0x8000,False),
           (0x9020,reader,0x9800,True),(0x9800,direct if mode=='direct' else tuned,0x9b00,True),
           (0x57000,panels,0x57200,False),(0x57200,vents,0x58000,False),
           (0x41000,tower,0x42000,True),(0x42000,factory,0x43000,True)])
        (d/f'{mode}.p1').write_bytes(p)
        if mode=='direct':continue
        cart=bytearray((old/f'{mode}.neo').read_bytes())
        cart[1052672+4067*32:1183744]=extra
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        (d/f'{mode}.neo').write_bytes(cart)
    return dict(driver=len(driver),paint=len(paint),anchors=len(panels),tower=len(tower),factory=len(factory),
        vents=len(vents),burner=len(burner),patterns=len(extra),reader=len(reader),direct=len(direct),draw=len(tuned))

