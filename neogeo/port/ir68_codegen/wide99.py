"""Spécialisation volontaire des projections à profondeur 32 bits."""
from pathlib import Path
import struct,subprocess
from object51 import Object

def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n=='.ir68.wide']
    if not indices:return None
    if len(indices)!=1:raise ValueError('Plusieurs profils')
    k=indices[0]
    if any(t[1] in (4,9) and t[7]==k for t in obj.sh):raise ValueError('Profil relogeable')
    raw=bytes(obj.contents(k))
    if raw!=struct.pack('>4H',1,64,1024,7936):raise ValueError('Contrat de projection inconnu')
    return struct.unpack('>4H',raw)

def emit(kind,c_abi=False):
    if kind not in ('linear','binary','table','deep'):raise ValueError('Stratégie de profondeur inconnue')
    # Le chemin registre reçoit trois longs signés. La valeur de D3
    # est préservée. La convention C reçoit les trois arguments sur pile.
    begin="""    movem.l d2-d3,-(sp)
    move.l 12(sp),d0
    move.l 16(sp),d1
    move.l 20(sp),d2
""" if c_abi else "    move.l d3,-(sp)\n"
    end="""    swap d0
    move.w d1,d0
    movem.l (sp)+,d2-d3
    rts
""" if c_abi else """    move.l (sp)+,d3
    rts
"""
    # Si l'axe est déjà signé sur 16 bits, aucune réduction n'est requise.
    initial="""    cmpi.l #64,d2
    blt.w near99
    move.l d2,d3
    neg.l d3
    cmp.l d3,d0
    ble.s outside_x
    cmp.l d2,d0
    ble.s test_y
outside_x:
    move.l d0,d3
    ext.l d3
    cmp.l d3,d0
    beq.s after_x
    asr.l #2,d0
    asr.l #2,d1
    addq.l #3,d2
    lsr.l #2,d2
    bra.s outside_x
after_x:
    move.l d2,d3
    neg.l d3
test_y:
    cmp.l d3,d1
    ble.s outside_y
    cmp.l d2,d1
    ble.s depth
outside_y:
    move.l d1,d3
    ext.l d3
    cmp.l d3,d1
    beq.s depth
    asr.l #2,d0
    asr.l #2,d1
    lsr.l #2,d2
    bra.s outside_y
depth:
    cmpi.l #32768,d2
    blo.w bands
"""
    table=''
    if kind=='linear':
        initial+="""linear:
    asr.l #1,d0
    asr.l #1,d1
    lsr.l #1,d2
    cmpi.l #32768,d2
    bhs.s linear
"""
    elif kind=='binary':
        initial+="    moveq #1,d3\n"
        for n in (8,4,2,1):
            initial+=f"""    cmpi.l #{32768<<n},d2
    blo.s skip{n}
    addq.w #{n},d3
    lsr.l #{n},d2
skip{n}:
"""
        initial+="""    lsr.l #1,d2
    asr.l d3,d0
    asr.l d3,d1
"""
    else:
        initial+="""    move.l d2,d3
    swap d3
    cmpi.w #256,d3
    blo.s byte99
    lsr.w #8,d3
    move.b bits99(pc,d3.w),d3
    addq.b #8,d3
    bra.w scale99
byte99:
    move.b bits99(pc,d3.w),d3
    bra.w scale99
bits99:
"""
        for k in range(0,256,16):
            initial+='    dc.b '+','.join(str(1+n.bit_length())for n in range(k,k+16))+'\n'
        initial+="""scale99:
    asr.l d3,d0
    asr.l d3,d1
    lsr.l d3,d2
"""
    # Un seul produit par canal et une table partagée pour les quatre plages.
    initial+="""bands:
    moveq #5,d3
    cmpi.w #16384,d2
    bhs.s six99
    moveq #3,d3
    cmpi.w #4096,d2
    bhs.s four99
    moveq #1,d3
    cmpi.w #1024,d2
    bhs.s two99
    moveq #0,d3
    bra.s lookup99
six99:
    lsr.w #2,d2
four99:
    lsr.w #2,d2
two99:
    lsr.w #2,d2
lookup99:
    add.w d2,d2
    move.w inverse99(pc,d2.w),d2
    muls.w d2,d0
    muls.w d2,d1
    tst.b d3
    bne.s right99
    add.l d0,d0
    add.l d1,d1
    swap d0
    swap d1
    bra.s clamp99
right99:
    swap d0
    swap d1
    asr.w d3,d0
    asr.w d3,d1
    cmpi.b #1,d3
    bhi.s done99
clamp99:
    move.w d0,d3
    addi.w #7935,d3
    cmpi.w #15870,d3
    bhi.s again99
    move.w d1,d3
    addi.w #7935,d3
    cmpi.w #15870,d3
    bls.s done99
again99:
    asr.w #1,d0
    asr.w #1,d1
    bra.s clamp99
near99:
    move.w #$8002,d0
    move.w #$8002,d1
done99:
"""
    if kind=="deep":
        initial=initial.replace("bands:\n    moveq #5,d3\n    cmpi.w #16384,d2\n    bhs.s six99","    bra.s deep99\nbands:\n    cmpi.w #16384,d2\n    bhs.s deep99").replace("six99:\n    lsr.w #2,d2\n","").replace("    bra.s clamp99\nnear99:", """    bra.s clamp99
deep99:
    lsr.w #6,d2
    add.w d2,d2
    move.w inverse99(pc,d2.w),d2
    muls.w d2,d0
    muls.w d2,d1
    swap d0
    swap d1
    asr.w #5,d0
    asr.w #5,d1
    bra.s done99
near99:""")
    return begin+initial+end+"inverse99:\n"

def lower(elf,lut,kind,out,c_abi=False):
    if profile(Object(elf)) is None:raise ValueError('Profil absent')
    if lut!=b''.join(struct.pack('>H',min(32767,(1<<23)//max(1,i)))for i in range(1024)):
        raise ValueError('Réciproques incompatibles')
    f=Path(out)/(kind+('_c' if c_abi else '_reg'))
    f.with_suffix('.s').write_text(emit(kind,c_abi))
    subprocess.run(['./vasmm68k_mot','-quiet','-m68000','-Fbin','-o',f.with_suffix('.bin'),f.with_suffix('.s')],check=True)
    return f.with_suffix('.bin').read_bytes()+lut

def select(results,rom):
    return min((name for name,stats in results.items() if stats['rom']<=rom),
               key=lambda k:(results[k]['cycles'],results[k]['worst'],results[k]['rom'],k))

