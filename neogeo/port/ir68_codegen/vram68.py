"""Contrôle post-édition de liens du port REG_VRAMRW sur 68000.

Suit les adresses absolues et les alias constants An du profil Neo Geo.
Ne prouve pas les adresses calculées par index ou passées en argument.
Analyse locale, sans propagation entre fonctions. Un délai
de 12 ne peut donc être violé que par des écritures adjacentes dans les séquences MOVE.W visées.
"""
import argparse
import json
import re
import subprocess
from collections import Counter

PORT = 0x3c0002
REG = r'%(?:a[0-6]|fp|sp)'
def addr(expr, regs):
    if re.fullmatch('(?:0x)?[0-9a-f]{5,8}', expr):
        return int(expr,16)
    if expr.startswith('#') and expr[1:].isdigit():
        return int(expr[1:])
    m = re.fullmatch('('+REG+r')@(?:\((-?\d+)\))?', expr)
    if m and m[1] in regs:
        return regs[m[1]] + int(m[2] or 0)
    return regs.get(expr)

def audit(lines):
    last = None
    regs, bad, counts = {}, [], Counter()
    name = 'start'
    for line in lines:
        label = re.match(r'^\w+ <([^>]+)>:', line)
        if label:
            name = label[1]
            regs.clear()
            last = None
            continue
        row = re.match(r'^\s*([0-9a-f]+):\s+(\S+)\s*(.*)', line)
        if not row:
            continue
        pc, op, args = row.groups()
        args = re.sub(r' <[^>]*>', '',args)
        src, _, dst = args.rpartition(',')
        prev, last = last, None
        if op in ('lea','moveal','moveaw') and re.fullmatch(REG,dst):
            val=addr(src,regs)
            regs.pop(dst,None)
            if val is not None:
                regs[dst]=val
            continue
        elif op.startswith(('adda','suba','addq','subq')) and dst in regs:
            regs.pop(dst)
        if op == 'jsr' or op.startswith('bsr'):
            regs.clear()
        if op in ('clrb', 'clrw', 'clrl'):
            dst=args
        if re.fullmatch(REG,dst):
            continue
        if not op.startswith(('move','clr')) or addr(dst,regs) not in (PORT-2,PORT):
            continue
        if addr(dst,regs)==PORT-2:
            last=pc
            continue
        counts[name]+=1
        if op!='movew':
            bad.append([pc,op,'largeur ou opération non admise'])
        elif prev and re.fullmatch(REG+'@',dst) and re.fullmatch(r'%(?:d[0-7]|a[0-6]|fp|sp)',src):
            bad.append([prev,pc,'8 cycles entre écritures'])
        last=pc
    return {'sites':sum(counts.values()),'fonctions':dict(counts),'risques':bad}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('elf')
    p.add_argument('--startup')
    args=p.parse_args()
    def check(cmd):
        lines=subprocess.check_output(['m68k-linux-gnu-objdump','--no-show-raw-insn',*cmd],text=True)
        return audit(lines.splitlines())
    reports=[check(['-d',args.elf])]
    if args.startup:
        reports.append(check(['-D','-b','binary','-m','m68k:68000','--start-address=0x400',args.startup]))
    print(json.dumps(reports,ensure_ascii=False,indent=2))
    if any(not x['sites'] or x['risques'] for x in reports):
        raise SystemExit('IR68, vérifier les écritures VRAM et le périmètre du contrôle')
