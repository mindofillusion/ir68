"""Spécialisations expérimentales du profil wide. A0 réservé au contexte."""
from wide102 import lower,emit
from pathlib import Path
import subprocess

def assemble(u,name,s):
    p=Path(u)/name
    p.with_suffix('.s').write_text(s)
    subprocess.run(['./vasmm68k_mot','-quiet','-m68000','-Fbin','-o',p.with_suffix('.bin'),p.with_suffix('.s')],check=True)
    return p.with_suffix('.bin').read_bytes()

def cached(elf,lut,kind,u,policy):
    lower(elf,lut,kind,u,False)
    s=emit(kind)
    if policy=='vertex':
        # Validité explicite. Ni -1 ni 0 n'est réservé dans les coordonnées.
        init='    clr.w 16(a0)\n'
        s="""    cmp.l 8(a0),d2
    bne.s miss105
    cmp.l (a0),d0
    bne.s miss105
    cmp.l 4(a0),d1
    bne.s miss105
    tst.w 16(a0)
    beq.s miss105
    move.w 12(a0),d0
    move.w 14(a0),d1
    rts
miss105:
    movem.l d0-d2,(a0)
"""+s.replace('done99:\n','done99:\n    movem.w d0-d1,12(a0)\n    st 16(a0)\n')
        size=18
    elif policy=='plane':
        # Après normalisation des axes, seuls les plans profonds sont mémorisés.
        # Les bandes courtes restent indépendantes de la clé.
        init='    move.l #-1,(a0)\n'
        size=8
        s=s.replace('depth:\n','depth:\n    cmp.l (a0),d2\n    beq.w hit105\n')
        if kind!='paired':
            s=s.replace('    move.b widths(pc,d3.w),d3','    addq.w #8,d3\n    move.b widths-8(pc,d3.w),d3',1)
        a=s.index('word102:')
        b=s.index('    moveq #3,d3',a)
        s=s[:a]+"""hit105:
    move.w 4(a0),d3
    asr.l d3,d0
    asr.l d3,d1
    move.w 6(a0),d2
    bra.w products105
word102:
    cmpi.w #16384,d2
    blo.s bands
    moveq #0,d3
    tst.w d2
    bpl.w scale102
    moveq #1,d3
    bra.w scale102
bands:
"""+s[b:]
        s=s.replace('scale102:\n','scale102:\n    move.l d2,(a0)\n    move.w d3,4(a0)\n')
        a=s.rindex('    muls.w d2,d0')
        s=s[:a]+'    move.w d2,6(a0)\nproducts105:\n'+s[a:]
    else: raise ValueError(policy)
    raw=assemble(u,kind+'_'+policy,s)+(lut[512:] if kind=='packed' else lut)
    return raw,assemble(u,'reset_'+policy,init+'    rts\n'),size



def matrix_run(elf,u,hoist=True):
    """Lot non vide. A1 début, A2 fin exclusive Q8, A0 sortie par pas de 64."""
    from mirror100 import emit,contract
    if contract(elf)!=(1,23,8,15):raise ValueError('Matrice incompatible')
    name='hoist' if hoist else 'reload'
    src=emit((0,1,2),False,False)
    shift='    moveq #23,d7\n    sub.w -208(a6),d7\n'
    assert src.startswith(shift)
    loop='loop105:\n    movem.w (a1)+,d1-d3\n'
    code=(loop+shift if name=='reload' else shift+loop)+src[len(shift):]+"""    lea 64(a0),a0
    cmpa.l a2,a1
    bne.w loop105
"""
    raw=assemble(u,name,code)
    return raw
