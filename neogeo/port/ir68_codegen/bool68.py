"""Normalisation des indices booléens zext de LLVM 19 sur MC68000.

Scc produit $ff pour vrai. Un indice Rust converti par zext doit valoir 1.
Le reste des usages (masque signé, sélection, test) conserve sa convention.
"""
import re

VERSION="rustc version 1.85.1 (4eb161250 2025-03-15)"
NAME=r"[%@][\w.$]+"
ENTRY=re.compile(r"^define [^\n@]*@([\w.$]+)\([^\n]*\n([^\n]*:\s*\n)?(.*?)^}",re.M|re.S)
CMP=re.compile(r"^  ("+NAME+r") = icmp (ne|eq) i8 ("+NAME+r"), (-?\d+)\n  ("+NAME+r") = zext i1 \1 to i32$", re.M)
SET=re.compile(r"^[ \t]*sub\.b[ \t]+#(-?\d+),[ \t]*(%d[0-7])\n[ \t]*s(ne|eq)[ \t]+\2\n(?=[ \t]*move\.[bwl][ \t]+%[ad][0-7],[ \t]*%d[0-7]\s*$)",re.M)

def indices(asm,ir):
    if VERSION not in asm or 'zext i1' not in ir:
        return asm,[]
    blocks={}
    for fn in ENTRY.finditer(ir):
        body=fn[3]
        if "getelementptr" not in body or "zext i1" not in body:
            continue
        for match in CMP.finditer(body):
            b,cond,operand,n,index=match.groups()
            # Le booléen ne sert qu'à cette extension. Aucun second test
            # du même littéral ni comparaison sur un autre chemin.
            if len(re.findall(re.escape(b)+r"(?![\w.$])",body))!=2:
                continue
            if len(re.findall(r"icmp \w+ i8 [^\n,]+, "+n+r"$",body,re.M))!=1:
                continue
            if not re.search(r"= getelementptr [^\n]*, i32 "+re.escape(index)+r"$",body,re.M):
                continue
            if ' asm ' in body or 'sext i1 ' in body:
                continue
            blocks.setdefault(fn[1],set()).add((cond,int(n)&255))
    if not blocks:
        return asm,[]
    sites=[]
    def rewrite(m):
        wanted=blocks.get(m[1])
        if not wanted:return m[0]
        body=m[0]
        edits=[]
        for cc,byte in sorted(wanted):
            candidates=[s for s in SET.finditer(body) if s[3]==cc and int(s[1])&255==byte]
            if len(candidates)!=1:continue
            s=candidates[0]
            # Ne jamais ajuster un registre si le même Scc apparaît
            # plusieurs fois avec la même constante dans cette fonction.
            if len(re.findall(r"^\s*sub\.b\s+#"+s[1]+r",\s*%d[0-7]$",body,re.M))!=1:continue
            edits.append((s.end(),s[2]))
            sites.append(dict(function=m[1],line=asm.count('\n',0,m.start()+s.end()),register=s[2]))
        for pos,reg in sorted(edits,reverse=True):
            body=body[:pos]+"    and.b #1, "+reg+"\n"+body[pos:]
        return body
    result=re.sub(r"^([A-Za-z_][\w.$]*):\n.*?(?=^\.Lfunc_end)",rewrite,asm,flags=re.S|re.M)
    return result,sites

# Scc renvoie 0xff. LLVM peut le convertir en 255 puis décaler ce mot,
# même si le select ne permet que zéro et une puissance de deux.
WORD_LOAD = re.compile(
    r"^  (?P<val>"+NAME+r") = load i16, ptr inttoptr \(i32 (?P<addr>\d+) to ptr\), align \d+[^\n]*\n"
    r"  (?P<test>"+NAME+r") = icmp (?P<cc>eq|ne) i16 (?P=val), 0$",re.M)
WORD_SCALE = re.compile(
    r"^[ \t]*move\.l[ \t]+#(?P<addr>\d+),[ \t]*(?P<ptr>%a[0-6])\n"
    r"[ \t]*cmpi\.w[ \t]+#0,[ \t]*\((?P=ptr)\)\n"
    r"[ \t]*s(?P<cc>eq|ne)[ \t]+(?P<reg>%d[0-7])\n"
    r"[ \t]*and\.l[ \t]+#(?P<mask>255),[ \t]*(?P=reg)\n"
    r"[ \t]*lsl\.w[ \t]+#(?P<shift>[1-8]),[ \t]*(?P=reg)$", re.M)


# Deux lectures volatiles du même mot, puis une sélection de 0 ou 2.
# S'assurer que la seconde comparaison produit un booléen non signé
# avant de réduire le masque. Les autres séquences conservent leur ABI.
THRESHOLD_IR = re.compile(
    r"^  (?P<a>"+NAME+r") = load volatile i16, ptr inttoptr \(i32 (?P<ptr>\d+) to ptr\), align 2\n"
    r"  (?P<c>"+NAME+r") = icmp ugt i16 (?P=a), 3\n"
    r"  br i1 (?P=c), label %(?P<end>\w+), label %(?P<next>\w+)\n\n"
    r"(?P=next):[^\n]*\n"
    r"  (?P<b>"+NAME+r") = load volatile i16, ptr inttoptr \(i32 (?P=ptr) to ptr\), align 2\n"
    r"  (?P<d>"+NAME+r") = icmp ugt i16 (?P=b), 1\n"
    r"  (?P<v>"+NAME+r") = select i1 (?P=d), i32 2, i32 0\n"
    r"  br label %(?P=end)\n\n(?P=end):[^\n]*\n"
    r"  "+NAME+r" = phi i32 \[ (?P=v), %(?P=next) \], \[ 1, %\w+ \]$",re.M)

THRESHOLD_ASM = re.compile(
    r"^ move\.l #(?P<ptr>\d+), (?P<a>%a[0-6])\n"
    r" move\.w \((?P=a)\), (?P<r>%d[0-7])\n"
    r" and\.l #65535, (?P=r)\n sub\.l #3, (?P=r)\n"
    r" bls (?P<next>\.LBB\d+_\d+)\n moveq #1, (?P=r)\n bra (?P<end>\.LBB\d+_\d+)\n"
    r"(?P=next):\n move\.w \((?P=a)\), (?P=r)\n and\.l #65535, (?P=r)\n"
    r" sub\.l #1, (?P=r)\n shi (?P=r)\n and\.l #(?P<mask>255), (?P=r)\n"
    r" lsl\.l #1, (?P=r)\n(?P=end):$".replace(" ",r"[ \t]+"),re.M)


def threshold_site(body, block):
    matches=list(THRESHOLD_IR.finditer(body))
    sites=list(THRESHOLD_ASM.finditer(block))
    if len(matches)!=1 or len(sites)!=1:return None
    ir,asm=matches[0],sites[0]
    addr=ir["ptr"]
    if addr!=asm["ptr"] or body.count("inttoptr (i32 "+addr+" to ptr)")!=2:return None
    if len(re.findall(r"#"+addr+r"(?!\d)",block))!=1:return None
    if any(len(re.findall(re.escape(ir[k])+r"(?![\w.$])",body))!=2
           for k in ("a","b","c","d","v")):return None
    if len(re.findall(re.escape(asm["next"])+r"(?!\d)",block))!=2:return None
    return asm

def scaled_selects(asm,ir):
    """Normaliser les sélections prouvées issues de mots i16. Une adresse ambiguë est exclue."""
    if VERSION not in asm or not (WORD_SCALE.search(asm) or THRESHOLD_ASM.search(asm)):
        return asm,[]
    source={f[1]:f[3] for f in ENTRY.finditer(ir)}
    edits=[]
    sites=[]
    for f in re.finditer(r"^([A-Za-z_][\w.$]*):\n.*?(?=^\.Lfunc_end)",asm,re.S|re.M):
        body=source.get(f[1],"")
        if not body or " asm " in body:continue
        threshold=threshold_site(body,f[0])
        if threshold is not None:
            at=f.start()+threshold.start("mask")
            edits.append(at)
            sites.append(dict(function=f[1],line=asm.count('\n',0,at)+1,register=threshold['r'],address=int(threshold['ptr']),value=2))
        for seq in WORD_SCALE.finditer(f[0]):
            addr=seq['addr']
            if body.count("inttoptr (i32 "+addr+" to ptr)")!=1:continue
            if len(re.findall(r"#"+addr+r"(?!\d)",f[0]))!=1:continue
            hit=next((m for m in WORD_LOAD.finditer(body) if m['addr']==addr and m['cc']==seq['cc']),None)
            if hit is None:continue
            if any(len(re.findall(re.escape(hit[k])+r"(?![\w.$])",body))!=2 for k in ('val','test')):continue
            amount=1<<int(seq['shift'])
            if not re.search(r"= select i1 "+re.escape(hit['test'])+r", i16 "+str(amount)+r", i16 0$",body,re.M):continue
            at=f.start()+seq.start('mask')
            edits.append(at)
            sites.append(dict(function=f[1],line=asm.count('\n',0,at)+1,register=seq['reg'],address=int(addr),value=amount))
    for pos in sorted(edits,reverse=True):
        asm=asm[:pos]+"1"+asm[pos+3:]
    return asm,sites
