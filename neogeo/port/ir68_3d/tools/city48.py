"""Matériaux des murs et du relief. Les coordonnées restent calculées par la cartouche."""
from pathlib import Path
import struct

def pack(out):
    start=len(out)
    def tile(f):
        p=bytearray(128)
        for y in range(16):
            for x in range(16):
                c=f(x,y)
                for b,k in enumerate([0,2,1,3]):
                    p[(64 if x<8 else 0)+4*y+k]|=((c>>b)&1)<<(x&7)
        out.append(bytes(p))
    def wall(x,y):
        # Sur la gauche, le bord proche de la face latérale est à gauche.
        side=col>=2
        if side and j&1:x=31-x
        kind=[0,1,2,0,1,2,0,2,2,1,0,2][j]
        sky=5 if side else 9
        trim=7 if side else 11
        if y>=91:return 2 if y>92 else 6
        if y<9 and kind!=2:
            if side or abs(x-15)>1:return 0
            return 13 if y<4 else 3
        if kind==2:
            if y<6:return 0
            if y<14:return trim if y<9 else 4
            if y>=48 and 4<=x<28:
                if y<53:return 14 if (x+y)//4&1 else 2
                if x<6 or x>=26:return 5
                return 1 if y>=71 else (6 if y%6<2 else 4)
        if kind==1:
            if y<15:return trim
            if 15<=y<=28:return 12 if x%8<6 and 17<=y<=24 else 2
            if y<37:return 4 if y>33 else trim
        if y<13:return trim
        if x<3 or x>28:return 3 if side else 7
        if y>=81:return 3 if x%10<=5 else 6
        if 41<=y<47:return 14 if not side else 13
        if y%12<=3:
            return 15 if ((x//5)*3+y//12+j)%7==0 else (1 if side else 2)
        if y%12==4:return 6 if side else 10
        return sky if x%12>2 else sky-1
    for j in range(12):
        for col in range(4):
            for row in range(6):
                tile(lambda x,y:wall(x+16*(col%2),y+16*row))
    for a in range(16):
        for b in range(16):
            def rock(x,y):
                h=15-y
                top=a+((x*(b-a)+8)>>4)
                if h>top:return 0
                if h==top and top>10:return 11
                if h==0:return 6
                if h<top//3:return 5
                return (8 if x<(top-h) else 7) if a>=b else (6 if x>16-(top-h) else 4)
            tile(rock)
    return start

def install(s,base):
    for name,count,first in [('maps44.bin',16,0),('ground44.bin',32,16)]:
        path=Path(name)
        buf=bytearray(path.read_bytes())
        for c in range(count):
            off=128*(113+c) if not first else 1040+24*c
            for t in range(6):
                struct.pack_into('>HH',buf,off+4*t,base+6*(first+c)+t,0x2200)
        path.write_bytes(buf)
    s=s.replace('init_video:\n','init_video:\n    jsr palette48.l\n',1)
    s+="""
    even
palette48:
    lea colors48.l,a0
    lea $400440.l,a1
    rept 16
    move.w (a0)+,(a1)+
    endr
    rts
colors48:
    dc.w $000,$112,$124,$235,$457,$568,$78a,$99b,$abc,$bcd,$dde,$fff,$3df,$f53,$fa3,$ff9
"""
    cleanup="""    move.w #1,4(a2)
    move.w #$8271,(a2)
    rept 16
    move.w d0,(a1)
    endr
    move.w #$8241,(a2)
    move.w d0,(a1)
    rept 23
    move.w #$40,(a1)
    endr
    lea cartes+8320.l,a0
"""
    for k in range(20):
        cleanup+=f"""    move.w #{(65+k)*64},(a2)
    move.w (a0)+,(a1)
    move.w (a0)+,(a1)
    lea 124(a0),a0
"""
    tag='cleanup34:\n    bsr.w hide_flight\n'
    assert tag in s
    s=s.replace(tag,tag+cleanup)
    init="""    move.w #64,4(a2)
    move.w #4161,(a2)
    move.w #$2200,d0
    rept 20
    move.w d0,(a1)
    endr
    move.w #1,4(a2)
    move.w #$8041,(a2)
    move.w #$fff,d0
    rept 20
    move.w d0,(a1)
    endr
    move.w #$8441,(a2)
    moveq #0,d0
    rept 20
    move.w d0,(a1)
    addi.w #2048,d0
    endr
    move.w #$8255,(a2)
    moveq #0,d0
    rept 4
    move.w d0,(a1)
    endr
"""
    s=s.replace('extras34:\n','extras34:\n'+init)
    a=s.index('    lea $106000.l,a0',s.index('mobile34:'))
    b=s.index('    move.w #32953,(a2)',a)
    driver=f"""    lea $109540.l,a0
    move.w #64,4(a2)
    move.w #4160,(a2)
    move.w #{base+288},d1
    rept 20
    move.w (a0)+,d0
    lsl.w #4,d0
    add.w (a0),d0
    add.w d1,d0
    move.w d0,(a1)
    endr
    move.w #1,4(a2)
    move.w #$8241,(a2)
    move.w #$dc01,d0
    rept 20
    move.w d0,(a1)
    endr
    lea $109420.l,a0
"""
    for page in [0x8000,0x8200,0x8400]:
        for first,count in [(113,16),(153,32)]:
            driver+=f"""    move.w #{page+first},(a2)
    rept {count}
    move.w (a0)+,(a1)
    endr
"""
    return s[:a]+driver+'    lea $106040.l,a0\n'+s[b:]

