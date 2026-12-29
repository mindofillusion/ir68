"""Paquets de palettes déroulées. Les réglages de l'encodeur et du noyau
doivent rester identiques. Ne jamais appeler avec un flux non validé."""
import upload98 as base
from upload98 import profile,need

def header(length,width):
    need(1<=width<=20 and 0<=length<256*width)
    blocks,tail=divmod(length,width)
    return bytes((blocks,6*(width-tail)))

def pack(plan,kind,p,v,width):
    need(kind=='unroll')
    original=base.pack(plan,kind,p,v)
    return header(len(p),width)+original[2:]

def emit(plan,kind,width):
    need(kind=='unroll' and 1<=width<=20)
    s=base.emit(plan,kind)
    a=s.index('    move.w (a0)+,d0')
    b=s.index('nextp:')
    return s[:a]+"""    moveq #0,d0
    moveq #0,d1
    move.b (a0)+,d0
    move.b (a0)+,d1
    move.w (a0)+,d2
    lea $400000.l,a1
    jmp pal(pc,d1.w)
pal:
"""+"""    move.w (a0)+,d1
    move.w (a0)+,(a1,d1.w)
"""*width+s[b:]

