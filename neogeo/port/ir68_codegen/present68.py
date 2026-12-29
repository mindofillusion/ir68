"""Abaissement facultatif d'un double tampon SCB3 sur MC68000.
L'appel Rust déclare le symbole ir68_scb3_<ram>_<largeur>_<ram>_<largeur>.
Chaque indice reste relatif à la première des deux pages actives.
"""
import re
def transfer(name):
 m=re.fullmatch(r'ir68_scb3_([a-f0-9]{6})_([0-9]{1,3})_([a-f0-9]{6})_([0-9]{1,3})',name)
 if not m:raise ValueError(name)
 p,n,q,k=[int(t,r) for t,r in zip(m.groups(),(16,10,16,10))]
 if not (0<n<=127 and 0<k<=127 and 2*(n+k)<=380):raise ValueError('SCB3 capacité')
 if any(a&1 or a<0x100000 or a+2*b>0x10f300 for a,b in [(p,n+1),(q,k)]):raise ValueError('SCB3 RAM')
 if not (p+2*(n+1)<=q or q+2*k<=p):raise ValueError('SCB3 chevauchement')
 # MOVE.W Dn,d16(An) prend 12 cycles. Aucun accès VRAM contigu plus court.
 return f"""
 .text
 .global {name}
{name}:
 lea 0x3c0000,%a1
 moveq #0,%d0
 tst.w {p}
 beq.s 1f
 move.w #0,{p}
 move.w #{0x8200+2*n+k},(%a1)
 bra.s 2f
1:
 move.w #{n},{p}
 move.w #{0x8200+2*n},(%a1)
2:
 .rept {k}
 move.w %d0,2(%a1)
 .endr
 move.w #{0x8200+2*n},%d1
 tst.w {p}
 beq.s 3f
 add.w #{k},%d1
3:
 move.w %d1,(%a1)
 lea {q},%a0
 .rept {k}
 move.w (%a0)+,2(%a1)
 .endr
 move.w #{0x8200+n},%d1
 sub.w {p},%d1
 move.w %d1,(%a1)
 .rept {n}
 move.w %d0,2(%a1)
 .endr
 move.w #0x8200,%d1
 add.w {p},%d1
 move.w %d1,(%a1)
 lea {p+2},%a0
 .rept {n}
 move.w (%a0)+,2(%a1)
 .endr
 rts
"""
GENERATED = '| IR68 generated SCB3\n'


def emit(ir, out):
    symbols = sorted(set(re.findall(
        r'(?m)^declare [^\n]*?void @(ir68_scb3_\w+)\(\)', ir)))
    dest = out.with_suffix('.scb3.s')
    code = ''.join(transfer(name) for name in symbols)
    if dest.exists() or dest.is_symlink():
        if dest.is_symlink() or not dest.read_bytes().startswith(GENERATED.encode()):
            if symbols:
                raise FileExistsError(dest)
            return []
        if not symbols:
            dest.unlink()
            return []
    if symbols:
        dest.write_text(GENERATED + code)
    return symbols
