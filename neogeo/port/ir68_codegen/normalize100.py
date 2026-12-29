"""Adaptation bornée de l'assemblage Rust 1.85.1 pour la sonde de priorité.
Refuser tout changement de contexte. Les conditions Scc sont ici des booléens.
"""
import re,hashlib,subprocess
def normalize(u):
    s=(u/'priority.s').read_text()
    s=s[s.index('ir68_frame:'):s.index('.Lfunc_end1:')]+'.Lfunc_end1:\n'
    if hashlib.sha256(s.encode()).hexdigest()!='24b83e2b288771ef374309ca3921f27ead2c6235b1d0195c4466814714747edc':
        raise ValueError("Revalider la fonction de priorité avec cette version du compilateur")
    s=s.replace('%','').replace('.LBB','lab').replace('.Lfunc','labfunc')
    s=re.sub(r'\((\d+),sp\)',r'\1(sp)',s)
    s=re.sub(r'\t(b[a-z]{2})\t',r'\t\1.w\t',s)
    lines=s.splitlines()
    out=[]
    cc=booleans=0
    for i,line in enumerate(lines):
        match=re.fullmatch(r'\tmove.l\t(d\d), (d\d)',line)
        if match and lines[i+1].startswith(('\tbeq.','\tbne.')):
            # Un MOVE ordinaire écrase Z entre le test et la branche.
            # MOVEM ne modifie aucun bit du CCR.
            src,dst=match.groups()
            out.extend(['    movem.l '+src+',-(sp)','    movem.l (sp)+,'+dst])
            cc+=1
            continue
        out.append(line.replace(', ',','))
        match=re.fullmatch(r'\ts(?:cs|ls|ne)\t(d\d)',line)
        if match:
            out.append('    andi.b #1,'+match[1])
            booleans+=1
    assert (cc,booleans)==(4,9),(cc,booleans)
    (u/'priority_fixed.s').write_text('\n'.join(out)+'\n')
    subprocess.run(['./vasmm68k_mot','-quiet','-m68000','-no-opt','-Fbin','-o',u/'priority_fixed.bin',u/'priority_fixed.s'],check=True)
    return (u/'priority_fixed.bin').read_bytes()
