"""Bandes de terrain pour 60 colonnes de sprites. Un sommet tous les 16 pixels."""
import struct
from pathlib import Path
def pack(out):
    def tile(f):
        p=bytearray(128)
        for y in range(16):
            for x in range(16):
                c=f(x,y)
                for b,k in enumerate([0,2,1,3]):
                    p[(64 if x<8 else 0)+4*y+k]|=((c>>b)&1)<<(x&7)
        out.append(bytes(p))
    base=len(out)
    # Trois plans de profondeur. Les deux premiers rangs de tuiles
    # portent la ligne de crête et la pente des facettes.
    for layer in range(3):
        for slope in range(-15,16):
            def shade(x,y):
                edge=max(0,-slope)+((x*slope+8)//16)
                if y<edge:return 0
                face=1+4*layer+(2 if slope>=1 else 1)
                if y==edge and slope>2:return face+1
                w=((y-edge)*3)>>2
                if x<w:return face-1
                if x>16-w and slope>3:return face+1
                return face
            tile(shade)
            tile(lambda x,y:shade(x,y+16))
    for j in range(3):tile(lambda x,y:1+4*j)
    return base

def driver(base):
    src=Path('../port/ir68_3d/tools/relief47.s').read_text()
    ramps=[[0x669,0x77a,0x9bd,0xcef,0x345,0x457,0x689,0x8ab,0x123,0x245,0x357,0x68a],
           [0xa76,0xb87,0xd98,0xfcb,0x633,0x844,0xb65,0xe97,0x321,0x533,0x854,0xb75],
           [0x878,0xa89,0xcab,0xedd,0x635,0x856,0xb86,0xda9,0x324,0x535,0x755,0xb86],
           [0x667,0x889,0xaab,0xddd,0x446,0x557,0x779,0xaab,0x223,0x334,0x556,0x778]]
    src+='\nmount47:\n'
    for ramp in ramps:src+='    dc.w 0,'+','.join(str(v)for v in ramp)+',0,0,0\n'
    return f'\nROCK47 equ {base}\n'+src

