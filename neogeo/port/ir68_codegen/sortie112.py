"""Abaissement du profil de sortie Rust sur 68000, dialecte VASM Motorola.
Les corrections de drapeaux sont limitées aux schémas vérifiés du profil."""
from object51 import Object
from reuse105 import assemble
import re,struct
def compile_step(elf,asm,u):
    obj=Object(elf)
    if obj.names.count('.ir68.sortie')!=1:raise ValueError('Profil absent')
    if bytes(obj.contents(obj.names.index('.ir68.sortie')))!=struct.pack('>6I',112,96,64,20,228,8):
        raise ValueError('Format de mission')
    body=asm.split('\t.section\t.ir68.sortie')[0]
    body=re.sub(r'\.Lswitch\.table\._ZN\w+','rates112',body)
    body=re.sub(r'_ZN\w*9collision5sweep17h\w+','sweep112',body)
    body=re.sub(r'_ZN\w*9collision6cannon17h\w+','cannon112',body)
    body=re.sub(r'_ZN\w*8universe7advance17h\w+','clock112',body)
    body=body.replace('.LBB','bb').replace('%','')
    code=[]
    for line in body.splitlines():
        t=line.strip()
        if not t or t.startswith('.'):continue
        t=re.sub(r'\((\d+),(a[0-6]|sp)\)',r'\1(\2)',t).replace('(0,a1,d0)','0(a1,d0.l)')
        t=t.replace(', ',',').replace('\t',' ')
        if t.startswith('b'):t=t.replace(' ','.w ',1)
        code.append(t if t.endswith(':')else '    '+t)
    src='\n'.join(code)
    # Scc écrit FF. Ce sont deux conversions explicites de bool vers i32.
    if src.count('scs d0')!=1 or src.count('seq d1')!=1:raise ValueError('Conversions booléennes')
    src=src.replace('scs d0','scs d0\n    and.l #1,d0').replace('seq d1','seq d1\n    and.l #1,d1')
    # Un MOVE entre le CMP et le saut conditionnel détruit Z. Dupliquer
    # l'affectation dans les deux branches, même si elle écrase la source.
    n=0
    def branch(m):
        nonlocal n
        n+=1
        cmp,move,label=m.groups()
        return f'{cmp}\n    bne.w alt{n}\n{move}\n    bra.w {label}\nalt{n}:\n{move}'
    src=re.sub(r'(    cmpi.l #0,d\d)\n(    move.l d\d,d\d)\n    beq.w (bb\w+)',branch,src)
    if n!=3:raise ValueError(('Schémas de drapeaux inattendus',n))
    if [int(v)for v in re.findall(r'\.long\s+(\d+)',asm)]!=[0,1,8,64]:
        raise ValueError('Horloge')
    src="""    org $7000
    jmp step112
ir68_mul16:
    move.w 6(sp),d0
    muls.w 10(sp),d0
    rts
ir68_bound3d:
    move.l 4(sp),d0
    cmp.l 8(sp),d0
    bge.s upper112
    move.l 8(sp),d0
    rts
upper112:
    cmp.l 12(sp),d0
    ble.s valid112
    move.l 12(sp),d0
valid112:
    rts
rates112:
    dc.l 0,1,8,64
"""+src+'\n'
    result=assemble(u,'logic',src)
    if len(result)>4096:raise ValueError('Zone réservée')
    return result


def validate_templates(data):
    """Limiter les panneaux et contrôler les extrêmes des déplacements
    avant insertion. Le chemin matériel élimine les panneaux à Z < 32."""
    if len(data)<2:raise ValueError('Table tronquée')
    n=struct.unpack_from('>H',data)[0]
    if not 1<=n<=102 or len(data)!=2+14*n:raise ValueError('Capacité de la liste')
    for left,right,top,bottom,z,ink,kind in struct.iter_unpack('>7h',data[2:]):
        if not (0<=kind<=7 and 0<=ink<15 and -450<=left<=right<=450 and -540<=top<=bottom<=540):
            raise ValueError('Domaine des panneaux')
        if not (-64<=z<=550 if kind==0 else -8<=z<=8):
            raise ValueError('Profondeur hors domaine')
    return n
