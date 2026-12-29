"""Compilation d'un masque FIX projeté à partir du descripteur Rust."""

from pathlib import Path
import struct
import numpy as np
from object51 import Object
from reuse105 import assemble
from splice114d import link
from ribbon114j import reserve,check as check_lane
from surface114h import records

def check(data):
    """Le pilote impose Y nul, X dans [-64,96], Z dans [-24,56].
    Extrema aux coins du domaine tant que la profondeur est positive.
    Rejeter les débordements au lieu de tronquer l'adresse FIX.
    """
    if len(data)!=8:raise ValueError('section sign')
    a,b,c,w=struct.unpack('>hhhH',data)
    if not (56<c<=32743 and w>>12<15 and w==(w>>12)*0x1111):
        raise ValueError('plan ou support')
    for x in (-64,96):
        for z in (-24,56):
            u=160+int((a-x)*256/(c-z))
            v=88+int(b*256/(c-z))
            if not (-32768<=a-x<32768 and 0<=u<296 and 0<=v<144):
                raise ValueError('projection non bornée')
    return w

def specialize(src,expand):
    if src.count('@CELLS@')!=1:raise ValueError('boucle absente')
    def cell(i):
        p=50*(i//4)+2*(i%4)
        q=4*(i//4)+320*(i%4)
        return f"""    move.w (a1)+,d5
    beq.s skip{i}
    cmp.w {p}(a0),d6
    bne.s skip{i}
    cmp.l {q}(a3),d2
    bne.s skip{i}
    cmp.l {q+160}(a3),d2
    bne.s skip{i}
    eor.w d4,d5
    move.w d5,{p}(a0)
skip{i}:
"""
    if expand is True:body=''.join(cell(i)for i in range(12))
    else:body='    moveq #2,d7\ncolumn:\n'+''.join(cell(i)for i in range(4))+'    lea 50(a0),a0\n    addq.l #4,a3\n    dbra d7,column'
    return src.replace('@CELLS@',body)

def allocate(raw,rules,prior):
    slots,tiles=reserve(raw,rules)
    if len(prior)!=4512:raise ValueError('table de sol')
    used={w&4095 for w, in struct.iter_unpack('>H',prior) if w not in (0,0x4444)}
    if not used<=slots or used.intersection(tiles):raise ValueError('motif de sol')
    return slots-used,tiles

def reachable(data):
    """Toutes les phases accessibles, y compris via les entrées manuelles."""
    check(data)
    a,b,c,_=struct.unpack('>hhhH',data)
    phases=set()
    for z in range(-24,57):
        y=88+int(b*256/(c-z))
        for x in range(-64,97):
            u=160+int((a-x)*256/(c-z))
            phases.add((y%8//2)*4+(u%8//2))
    return phases

def trim(table,phases):
    """Conserver les adresses directes, supprimer les phases hautes inutiles."""
    if len(table)!=384 or not phases or not set(phases)<=set(range(16)):
        raise ValueError('table ou phase invalide')
    return b''.join(table[i*24:i*24+24] if i in phases else bytes(24)
                    for i in range(max(phases)+1))

def build(d):
    old=Path('tmp/bench114j')
    obj=Object((d/'billboard.o').read_bytes())
    def section(name):
        i=obj.names.index('.ir68.'+name)
        if any(s[1]in(4,9)and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
        return bytes(obj.contents(i))
    data=section('sign')
    wall=check(data)
    if data!=(d/'anchor.bin').read_bytes():raise ValueError('hôte et cible')
    prior=(old/'used.bin').read_bytes()
    slots,picked=allocate((d/'extra.fix').read_bytes(),Path('tmp/bench114d/rules.bin').read_bytes(),prior)
    for k in ('fast','manual','slow'):
        if set(np.unique(np.fromfile(old/(k+'.video'),'>u2')&4095))&slots:raise ValueError('index explicite')
    table=(d/'sign.bin').read_bytes()
    if len(table)!=384 or any(w and ((w^wall)&0xf000 or w&4095 not in picked) for w, in struct.iter_unpack('>H',table)):
        raise ValueError('motif absent')
    all_tiles=len(picked)
    phases=reachable(data)
    table=trim(table,phases)
    chosen={w&4095 for w, in struct.iter_unpack('>H',table) if w}
    picked={i:picked[i] for i in sorted(chosen)}
    (d/'selected.bin').write_bytes(table)
    tower=(d/'scene1.bin').read_bytes()
    src=(old/'reduced.bin').read_bytes()
    if len(tower)!=len(src)-154 or tower[2:706]!=src[2:706] or tower[2+22*38:]!=src[2+22*45:]:
        raise ValueError('quartier incompatible')
    owner,=struct.unpack('>H',section('sign_owner'))
    token=owner*256+(wall>>12)
    if not 1<=owner<=255 or token not in [r[8] for r in struct.iter_unpack('>11H',tower[2:])]:
        raise ValueError('propriétaire absent')
    shade,=struct.unpack('>H',section('shade'))
    alternate=owner*256+shade
    if shade>14 or any(struct.unpack_from('>H',tower,2+22*i+16)[0]!=alternate for i in [34,35]):
        raise ValueError('teinte absente')
    data+=struct.pack('>6H',token,token,shade*0x1111,alternate,alternate,(shade^(wall>>12))<<12)
    panels=records(section('panels'),section('owners'),tower)
    road=section('lane')+section('lips')
    check_lane(road)
    if road[:24]+road[26:]!=(old/'lane.bin').read_bytes()[:24]+(old/'lane.bin').read_bytes()[26:]:
        raise ValueError('géométrie de route')
    if road[24:26]!=bytes.fromhex('ee66'):raise ValueError('couleurs')
    used=(d/'used.bin').read_bytes()
    if used[:-16]!=prior[:-16] or len(used)!=len(prior):raise ValueError('table de route')
    last=[w for w, in struct.iter_unpack('>H',prior[-16:])]
    if used[-16:]!=struct.pack('>8H',*((w&4095)|0xe000 if w else 0 for w in last)):
        raise ValueError('palette de corniche')
    edit=(d/'trim.fix').read_bytes()
    change={w&4095 for w in last if w}|{4065,4066}
    updates=dict(struct.iter_unpack('>H32s',edit))
    if set(updates)!=change or len(edit)!=34*len(change) or change.intersection(picked):
        raise ValueError('retouche FIX non prévue')
    full=(d/'full.idx').read_bytes()
    atlas=bytearray((old/'tiles.idx').read_bytes())
    if len(full)!=len(atlas) or len(full)!=4096*64:raise ValueError('atlas')
    for idx in chosen|change:atlas[64*idx:64*idx+64]=full[64*idx:64*idx+64]
    (d/'tiles.idx').write_bytes(atlas)
    for k in ('fast','manual','slow'):
        positions=np.loadtxt('tmp/results114j/poses114j_'+k+'.csv',delimiter=',',dtype=int,skiprows=1)
        stream=np.fromfile(old/(k+'.video'),'>u2').reshape(-1,1000)
        outside=positions[(positions[:,2]<4496)|(positions[:,2]>=4737)]
        if np.isin(stream[outside[:,6]-1]&4095,list(change)).any():raise ValueError('réemploi hors scène')
    for name in ('scene2.bin','fast.ticks','slow.ticks','manual.ticks'):
        if (d/name).read_bytes()!=(old/name).read_bytes():raise ValueError(name)
    asm=Path(__file__).with_suffix('.s').read_text()
    direct=assemble(d,'direct',specialize(asm,False))
    expanded=assemble(d,'expanded',specialize(asm,True))
    call='    jsr $7e00.l'
    city=(old/'city.s').read_text()
    if city.count(call)!=1:raise ValueError('pilote')
    driver=assemble(d,'city',city.replace(call,'    jsr $8200.l\n'+call))
    for mode in ('fast','slow','direct'):
        base='fast' if mode=='direct' else mode
        p=bytearray((old/f'{base}.p1').read_bytes())
        if p[0x9c00:0x9e00]!=(old/'city.bin').read_bytes().ljust(512,b'\0') or p[0x41000:0x41000+len(src)]!=src or p[0x58000:0x58000+len(prior)]!=prior:
            raise ValueError('version de départ')
        if p[0x59200:0x59220]!=(old/'lane.bin').read_bytes():raise ValueError('table de route initiale')
        link(p,[(0x57000,panels,0x57140,True),(0x59200,road,0x59220,True),(0x58000,used,0x59200,True),
             (0x9c00,driver,0x9e00,True),(0x8200,direct if mode=='direct' else expanded,0x8400,False),
             (0x41000,tower.ljust(len(src),bytes(1)),0x42000,True),(0x59400,data,0x59600,False),(0x59600,table,0x60000,False)])
        (d/f'{mode}.p1').write_bytes(p)
        if mode=='direct':continue
        cart=bytearray((old/f'{mode}.neo').read_bytes())
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        for idx,raw in (picked|updates).items():
            pos=1052672+idx*32
            cart[pos:pos+32]=raw
        (d/f'{mode}.neo').write_bytes(cart)
    return dict(scene=len(tower),original=len(src),driver=len(driver),direct=len(direct),expanded=len(expanded),table=len(table),phases=sorted(phases),candidates=all_tiles,model=len(data),edited=len(change),slots=len(slots),used=len(picked),left=len(slots)-len(picked))
