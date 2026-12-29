"""Sélection de blocs intégrables pour une paire 3D à exposant variable."""
from object51 import Object
from pathlib import Path
import struct,subprocess
def contract(raw):
    obj=Object(raw)
    ids=[i for i,n in enumerate(obj.names)if n=='.ir68.mirror']
    if not ids:return None
    if len(ids)!=1:raise ValueError("Plusieurs profils de paire")
    i=ids[0]
    if any(t[1] in (4,9) and t[7]==i for t in obj.sh):raise ValueError("Profil relogeable")
    desc=bytes(obj.contents(i))
    if desc!=struct.pack('>4H',1,23,8,15):raise ValueError("Format de paire inconnu")
    return struct.unpack('>4H',desc)

def axis(mask,high):
    # Prérequis D1..3 mots Q8, A6 matrice à -36, A0 sortie à 20 et 52.
    # D7 contient 23-e pour les décalages longs et 7-e pour les mots hauts.
    parts=[]
    def op(text):parts.append('    '+text)
    def shift(reg):
        if high:
            op('swap '+reg)
            op('asr.w d7,'+reg)
            op('ext.l '+reg)
        else:op('asr.l d7,'+reg)
    for j in range(3):
        reg='d'+str(4+j)
        if not mask:
            op('moveq #0,'+reg)
            continue
        def product(k,dst):
            op(f'move.w {-36+k*6+j*2}(a6),{dst}')
            op(f'muls.w d{k+1},{dst}')
        axes=[k for k in (2,1,0)if mask>>k&1]
        product(axes[0],reg)
        for k in axes[1:]:
            product(k,'d0')
            op('add.l d0,'+reg)
        shift(reg)
        if mask&1 and mask!=1:
            op(f'move.l {reg},{20+j*4}(a0)')
            shift('d0')
            op('sub.l d0,'+reg)
            op('sub.l d0,'+reg)
    if not mask&1 or mask==1:
        op('movem.l d4-d6,20(a0)')
        if mask==1:
            for j in range(3):op('neg.l d'+str(j+4))
    op('movem.l d4-d6,52(a0)')
    return parts

def emit(probes,split,abi=False):
    if len(set(probes))!=len(probes) or not set(probes)<={0,1,2}:raise ValueError('Axes invalides')
    lines=[]
    add=lines.append
    if abi:
        lines.extend(['    movem.l d2-d7/a6,-(sp)','    lea $51000.l,a0',
                      '    lea $5012c.l,a6','    movem.w $50100.l,d1-d3'])
    # Répartir les chemins rares en dehors du parcours dense.
    def branch(indices,mask,high,label):
        if not indices:
            lines.extend(axis(mask,high))
            add('    bra.w finished')
            return
        k=indices[0]
        add(f'    tst.w d{k+1}')
        add('    beq.w '+label)
        branch(indices[1:],mask,high,label+'a')
        add(label+':')
        branch(indices[1:],mask^(1<<k),high,label+'b')
    add('    moveq #23,d7')
    add('    sub.w '+('-38(a6)' if abi else '-208(a6)')+',d7')
    if split:
        add('    cmpi.w #16,d7')
        add('    bhs.w highword')
    branch(probes,7,False,'zeros')
    if split:
        add('highword:')
        add('    subi.w #16,d7')
        branch(probes,7,True,'upper')
    lines.pop()
    add('finished:')
    if abi:
        lines.extend(['    movem.l (sp)+,d2-d7/a6','    rts'])
    return '\n'.join(lines)+'\n'

def lower(elf,folder,name,probes=(),split=False,abi=False):
    if not contract(elf):raise ValueError('Profil absent')
    f=Path(folder)/name
    f.with_suffix('.s').write_text(emit(probes,split,abi))
    subprocess.run(['./vasmm68k_mot','-quiet','-m68000','-Fbin','-o',f.with_suffix('.bin'),f.with_suffix('.s')],check=True)
    return f.with_suffix('.bin').read_bytes()

def choose(candidates,limit,peak=False):
    def score(key):
        r=candidates[key]
        a,b=r['cycles'],r['worst']
        return ((b,a)if peak else (a,b))+(r['rom'],key)
    return min((k for k,r in candidates.items() if r['rom']<=limit),key=score)

