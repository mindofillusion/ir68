"""Méridiens du globe. La ROM contient des matériaux et aucune phase de rotation."""
import math
from math import sin,cos,pi

def pack(out):
    assert out[0]==bytes(128)
    start=len(out)
    # Seize échantillons sur une bande de 128 / 24 unités angulaires.
    for i in range(256):
        col=[bytearray(128) for _ in range(8)]
        for y in range(128):
            v=(y-63.5)/64
            l=math.asin(v)
            for k in range(16):
                t=(i+(k-7.5)/3)*2*pi/256
                w=t+.18*sin(5*l+2*t)+.06*cos(12*t-7*l)
                z=l+.12*cos(5*w+3*l)+.05*sin(11*t+12*l)
                d=sin(3*w+z)*cos(3*z-1)+.52*cos(5*w+4*z)+.27*sin(11*w-9*z)+.12*sin(21*w+23*z)
                cloud=cos(7*w+13*l+.6*sin(8*t))+sin(19*z-5*w)+.45*sin(42*z+19*t)
                c=(1 if d<-.56 else 2 if d<-.13 else 3 if d<.08 else 4 if d<.16 else 5 if d<.52 else 6 if d<.91 else 7)
                if cloud>1.45:c=9 if cloud<1.8 else 10
                if abs(v)>.91+.036*cos(7*t):c=11
                if y<9:c=min(15,c+4)
                if y>=105 and c<9:c=8 if y<118 else 1
                for x in (k,):
                    for bit,n in enumerate([0,2,1,3]):
                        col[y//16][(64 if x<8 else 0)+4*(y%16)+n]|=((c>>bit)&1)<<(x&7)
        out.extend(map(bytes,col))
    return start

def install(s,base):
    colors=[]
    for ramp in ['124 248 38a 9ba 395 484 875 135 9ce cee eef bde aef cff fff',
                 '421 842 b43 ea5 c74 a52 853 632 e96 fca fdc fb6 fc9 fda fed',
                 '224 346 457 678 79a 99a abb 235 cce dde fff abd cdf eff fff',
                 '215 336 557 867 976 b87 e98 425 dbb fce fff cab ebd fcc fee']:
        for light in range(8):
            colors.append(0)
            for c in ramp.split():
                rgb=[max(1,(int(i,16)*(3+light)+4)//10)for i in c]
                colors.append(rgb[0]*256+rgb[1]*16+rgb[2])
    s=s.replace('init_video:\n','init_video:\n    jsr light48.l\n',1)
    # La peau 16 est virtuelle. Sa carte est émise pendant le retour vertical.
    old='    move.w $102068.l,d0\n    cmp.w $10206a.l,d0'
    assert s.count(old)==1
    s=s.replace(old,"""    move.w $102068.l,d0
    cmpi.w #16,d0
    bne.w .flat48
    cmp.w $10206a.l,d0
    beq.w body_ready
    move.w d0,$10206a.l
    move.w #$8229,(a2)
    moveq #0,d0
    rept 24
    move.w d0,(a1)
    endr
    move.w #64,4(a2)
    move.w #2640,d1
    rept 8
    move.w d1,(a2)
    rept 24
    move.w d0,(a1)
    endr
    addq.w #2,d1
    endr
    move.w #1,4(a2)
    rts
.flat48:
    cmpi.w #16,$10206a.l
    bne.s .normal48
    move.w #-1,$10206a.l
    move.w #$8229,(a2)
    clr.w d0
    move.w d0,(a1)
    moveq #64,d0
    rept 23
    move.w d0,(a1)
    endr
    rts
.normal48:
"""+old)
    a=s.index('    move.w #33321,(a2)',s.index('cockpit:'))
    b=s.index('    move.w #33345,(a2)',a)
    s=s[:a]+"""    cmpi.w #16,$102068.l
    bne.s .ordinary48
    move.l a0,-(sp)
    jsr planet48.l
    movea.l (sp)+,a0
    addq.l #6,a0
    bra.w .others48
.ordinary48:
"""+s[a:b]+'.others48:\n'+s[b:]
    s+="""
    even
light48:
    lea shades48.l,a0
    lea $400460.l,a1
    move.w #511,d0
.loop:
    move.w (a0)+,(a1)+
    dbra d0,.loop
    rts
shades48:
"""
    for i in range(0,512,16):
        s+='    dc.w '+','.join(map(str,colors[i:i+16]))+'\n'
    s+=f"""planet48:
    lea $109600.l,a0
    move.w #$8029,(a2)
    rept 24
    move.w (a0)+,(a1)
    endr
    move.w #$8229,(a2)
    rept 24
    move.w (a0)+,(a1)
    endr
    move.w #$8429,(a2)
    rept 24
    move.w (a0)+,(a1)
    endr
    move.w #{base},d3
"""
    for i in range(24):
        s+=f"""    move.w #{(41+i)*64},(a2)
    move.w (a0)+,d0
    add.w d3,d0
    move.w (a0)+,d1
    rept 8
    move.w d0,(a1)
    move.w d1,(a1)
    addq.w #1,d0
    endr
"""
    return s+'    rts\n'

