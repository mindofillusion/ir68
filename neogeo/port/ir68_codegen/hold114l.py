"""Plan à fond stable. Le pilote a la propriété exclusive de la carte FIX."""
from pathlib import Path
import struct
from object51 import Object
from reuse105 import assemble
from splice114d import link

def validate(data,vents,scene):
    # Le noyau spécialisé adresse les vingt dernières tuiles de la banque.
    if data!=struct.pack('>4H',4076,4,5,1) or len(vents)!=24:
        raise ValueError('bande de motifs incompatible')
    if len(scene)<24 or len(scene)!=2+22*int.from_bytes(scene[:2],'big'):
        raise ValueError('longueur de scène')
    for s in struct.iter_unpack('>8h3H',scene[2:]):
        if s[8]>14 or s[9]>1 or s[10] not in (0,1):
            raise ValueError('fond variable ou encre réservée')
        for k in (0,4):
            if s[k+1]>s[k+2] or max(map(abs,s[k:k+3]))>474 or not 32<=s[k+3]<=2032:
                raise ValueError('surface non bornée')
    # Hauteur et orientation de caméra constantes. Le déplacement manuel
    # en X ne doit jamais superposer deux plages d’animation.
    for x in range(-64,97):
        taken=set()
        for a,b,z,h in struct.iter_unpack('>hhhH',vents):
            if not (32<=z<=2032 and 1<=h<=4 and abs(a)<=474 and abs(b)<=474):
                raise ValueError('colonne')
            u=(40+int((a*16-x)*64/(16*z)))//2
            v=(22+int(b*64/z))//2
            if 0<=u<40 and h<=v<21:
                for i in range(v-h,v):
                    if (u,i) in taken:raise ValueError('chevauchement')
                    taken.add((u,i))

def specialize(src,option):
    if src.count('plantcam:')!=1 or src.count('forward:')!=1:
        raise ValueError('pilote absent')
    # La caméra conserve la position neutre pendant ce plan. Le code
    # commun applique ensuite les commandes, même lorsque le cache est chaud.
    s=src[:src.index('plantcam:')]+'plantcam:\n    moveq #0,d1\n'+src[src.index('forward:'):]
    if option!='reuse':return s
    if s.count('stable:\n    move.l a5,-(sp)')!=1 or s.count('    jsr $7c00.l')!=1:
        raise ValueError('point de raccord')
    return s.replace('stable:\n    move.l a5,-(sp)','''stable:
    cmpa.l #$42000,a5
    bne.s reset_hold
    cmpi.w #307,$102816.l
    beq.s cold
    move.l 22(a6),d1
    cmp.l $1027d0.l,d1
    beq.s plumes
    bra.s cold
reset_hold:
    move.b #$ff,$1027d3.l
cold:
    move.l a5,-(sp)''').replace('    jsr $7c00.l','''    move.l 22(a6),$1027d0.l
plumes:
    jsr $7c00.l''')

def clock(src,period,raw):
    if period!=3 or len(raw)%2 or src.count('subi.w #307,d6')!=1:
        raise ValueError('horloge incompatible')
    u=[v-307 for v, in struct.iter_unpack('>H',raw) if v>=307]
    if not u or u[0]!=0 or u[-1]>=191 or any((t+period//2)//period!=i for i,t in enumerate(u)):
        raise ValueError('phase manquée ou répétée')
    return src.replace('subi.w #307,d6',f'subi.w #{307-period//2},d6')

def build(d):
    old=Path('tmp/bench114k')
    obj=Object((d/'hold.o').read_bytes())
    def section(name):
        i=obj.names.index('.ir68.'+name)
        if any(s[1]in(4,9)and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
        return bytes(obj.contents(i))
    data=section('band')
    vents=section('vents')
    scene=(d/'scene2.bin').read_bytes()
    validate(data,vents,scene)
    for name in ('anchors.bin','scene1.bin','tiles.idx','fast.ticks','slow.ticks','manual.ticks'):
        if (d/name).read_bytes()!=(old/name).read_bytes():raise ValueError(name)
    src=(old/'city.s').read_text()
    direct=assemble(d,'direct',specialize(src,'direct'))
    city=assemble(d,'city',specialize(src,'reuse'))
    period,=struct.unpack('>H',section('hold_tick'))
    ticks=(d/'fast.ticks').read_bytes()
    burner=assemble(d,'burner',clock(Path(__file__).with_suffix('.s').read_text(),period,ticks))
    strict=assemble(d,'strict',clock(Path('tmp/bench114h/burner.s').read_text(),period,ticks))
    previous=(old/'scene2.bin').read_bytes()
    if len(scene)>len(previous):raise ValueError('taille scène')
    for mode in ('fast','slow','direct','drift'):
        base='slow' if mode=='slow' else 'fast'
        p=bytearray((old/f'{base}.p1').read_bytes())
        if p[0x9c00:0x9e00]!=(old/'city.bin').read_bytes().ljust(512,b'\0') or p[0x42000:0x42000+len(previous)]!=previous:
            raise ValueError('version de départ')
        if p[0x7c00:0x7d00]!=Path('tmp/bench114h/burner.bin').read_bytes().ljust(256,b'\0'):
            raise ValueError('noyau de départ')
        # drift sert uniquement à isoler la modification de géométrie à caméra inchangée.
        driver=(old/'city.bin').read_bytes() if mode=='drift' else direct if mode=='direct' else city
        link(p,[(0x9c00,driver.ljust(512,b'\0'),0x9e00,True),(0x7c00,burner if mode in ('fast','slow') else strict if mode=='direct' else Path('tmp/bench114h/burner.bin').read_bytes(),0x7d00,True),
                (0x42000,scene.ljust(len(previous),bytes(1)),0x43000,True),(0x57200,vents,0x57218,True)])
        (d/f'{mode}.p1').write_bytes(p)
        if mode not in ('fast','slow'):continue
        cart=bytearray((old/f'{base}.neo').read_bytes())
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        (d/f'{mode}.neo').write_bytes(cart)
    return dict(scene=len(scene),original=len(previous),driver=len(city),direct=len(direct),prior=len((old/'city.bin').read_bytes()),burner=len(burner),key=4,table=len(vents))
