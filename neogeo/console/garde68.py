"""Repère une erreur d'encodage connue de LLVM m68k avant empaquetage."""
import re,sys,os
from pathlib import Path
bad=re.compile(r'^\s*(?:and|andi|or|ori|eor|eori)\.[bwl]\s+.*?,\s*%a[0-7]\s*$')
def check(p):
    issues=[(i,x.strip())for i,x in enumerate(p.read_text().splitlines(),1) if bad.match(x)]
    for i,x in issues:
        print(f'{p}:{i} opérande adresse interdit sur 68000, vérifier le code produit par LLVM : {x}',file=sys.stderr)
    if issues and os.environ.get('IR68_STRICT_ASM')=='1':
        raise ValueError('assembleur m68k invalide')
    return len(issues)
if __name__=='__main__':
    assert bad.match('and.l #65535, %a2') and not bad.match('and.l #65535, %d2')
    assert not bad.match('and.b #1, (%a2)')
