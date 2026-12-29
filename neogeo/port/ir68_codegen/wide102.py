"""Projection 68000, même profil vérifié que wide99, sans état mutable."""
import struct,subprocess
from pathlib import Path
from wide99 import profile,emit as baseline,lower as previous,select
from object51 import Object

def axis(reg,label,resume):
    # Bits significatifs hors signe. Pour les négatifs, ~x gère
    # également INT_MIN et distingue -32768 de +32768.
    step="    neg.l d2\n    asr.l d3,d2\n    neg.l d2" if reg=='d0' else "    lsr.l d3,d2"
    return f"""outside_{label}:
    move.l {reg},d3
    bpl.s abs_{label}
    not.l d3
abs_{label}:
    cmpi.l #32768,d3
    blo.s {resume}
    swap d3
    cmpi.w #128,d3
    blo.s low_{label}
    lsr.w #8,d3
    move.b axes(pc,d3.w),d3
    addq.b #8,d3
    bra.s norm_{label}
low_{label}:
    move.b axes(pc,d3.w),d3
norm_{label}:
    asr.l d3,d0
    asr.l d3,d1
{step}
"""

def table(name,values):
    return name+':\n'+''.join('    dc.b '+','.join(map(str,values[k:k+16]))+'\n'
                                 for k in range(0,len(values),16))

def emit(kind,c_abi=False):
    if kind not in ('direct','paired','short','packed'):raise ValueError(kind)
    old=baseline('deep',c_abi)
    head=old.split('outside_x:')[0]
    tails=old[old.index('bands:'):old.index('deep99:')]
    ret=old.split('done99:\n')[-1].split('inverse99:')[0]
    deep=old.split('deep99:\n')[1].split('    bra.s done99')[0]
    extra=''
    if kind=='direct':
        head+=old[old.index('outside_x:'):old.index('depth:')]
    else:
        head+=axis('d0','x','after_x')+"""after_x:
    move.l d2,d3
    neg.l d3
test_y:
    cmp.l d3,d1
    ble.s outside_y
    cmp.l d2,d1
    ble.w depth
"""+axis('d1','y','leap')+"leap:\n    bra.w depth\n"
        extra=table('axes',[(k.bit_length()+2)&~1 for k in range(128)])
    # Si le mot haut vaut 128..255, sa largeur vaut 8. Son décalage
    # de 8 produit l’indice 0, dont la largeur nulle donne bien 8 + 0.
    # Les petits cas ont leur propre voie. Un décalage d'un bit suffit en 16 bits.
    head+=extra+"""depth:
    move.l d2,d3
    swap d3
    tst.w d3
    beq.w word102
    cmpi.w #128,d3
    bhs.s large102
    move.b widths(pc,d3.w),d3
    bra.w scale102
large102:
    lsr.w #8,d3
    move.b widths(pc,d3.w),d3
    addq.b #8,d3
    bra.w scale102
"""
    if kind in ('short','packed'):
        # L’arrondi au nombre pair suivant remplace la table des axes.
        head=head.replace(extra,'').replace('ble.w depth','ble.s depth').replace('    bra.w depth\n','')
        head=head.replace('move.b axes(pc,d3.w),d3','move.b widths(pc,d3.w),d3')
        for label in ('x','y'):
            head=head.replace('norm_'+label+':','norm_'+label+':\n    addq.b #1,d3\n    andi.b #$fe,d3')
    word="""word102:
    tst.w d2
    bpl.s bands
    asr.l #1,d0
    asr.l #1,d1
    lsr.w #1,d2
    bra.w deep99
"""
    scale="""near99:
    move.w #$8002,d0
    move.w #$8002,d1
    bra.s done99
scale102:
    asr.l d3,d0
    asr.l d3,d1
    lsr.l d3,d2
deep99:
"""
    if kind=='packed':
        # Les 257 premiers facteurs valent 32767. L'indice 256 devient zéro.
        # La voie profonde lit toujours un indice compris entre 256 et 511.
        tails=tails.replace('lookup99:', """lookup99:
    subi.w #256,d2
    bhs.s positive102
    moveq #0,d2
positive102:""")
        deep=deep.replace('    add.w d2,d2','    andi.w #255,d2\n    add.w d2,d2')
    return head+table('widths',[k.bit_length()+1 for k in range(128)])+word+tails+scale+deep+'done99:\n'+ret+'inverse99:\n'

def lower(elf,lut,kind,out,c_abi=False):
    if kind not in ('direct','paired','short','packed'):return previous(elf,lut,kind,out,c_abi)
    if profile(Object(elf)) is None:raise ValueError('Profil absent')
    if lut!=b''.join(struct.pack('>H',min(32767,(1<<23)//max(1,i)))for i in range(1024)):
        raise ValueError('Réciproques incompatibles')
    f=Path(out)/(kind+('_c' if c_abi else '_reg'))
    f.with_suffix('.s').write_text(emit(kind,c_abi))
    subprocess.run(['./vasmm68k_mot','-quiet','-m68000','-Fbin','-o',f.with_suffix('.bin'),f.with_suffix('.s')],check=True)
    return f.with_suffix('.bin').read_bytes()+(lut[512:] if kind=='packed' else lut)
