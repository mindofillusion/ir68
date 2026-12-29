"""Effets de combat sur les 24 premières colonnes de traînées, restituées en sortie."""
from PIL import Image,ImageDraw
from pathlib import Path
import math
def sprites(d):
    data=bytearray((d/'c1.idx').read_bytes())
    # Réservé par l'atlas d'IR68 entre les aiguilles et les coins de visée.
    def tile(i,im):
        o=(1724+i)*256
        data[o:o+256]=im.tobytes()
    for i in range(2):
        im=Image.new('P',(16,16))
        p=ImageDraw.Draw(im)
        for t in range(16):
            y=(t if i else 15-t)
            for w,c in [(4,4),(2,6),(1,7),(0,10)]:
                p.line((t,y-w,t,y+w),fill=c)
        tile(i,im)
    for i in range(2,15):
        im=Image.new('P',(16,16))
        p=ImageDraw.Draw(im)
        radius=[0,0,2,4,6,7,3,5,7,6,4,2,1,7,4][i]
        if i==13: # Silhouette du missile
            p.polygon([(7,0),(10,4),(10,9),(14,14),(9,12),(7,15),(5,12),(1,14),(5,9),(5,4)],fill=8)
            p.line((7,2,7,10),fill=10,width=2)
            p.line((7,11,7,15),fill=12,width=2)
        else:
            for y in range(16):
                for x in range(16):
                    r=math.hypot(x-7.5,y-7.5)
                    if r<radius:
                        k=r/radius
                        p.point((x,y),fill=10 if k<.35 else 11 if k<.6 else 12 if k<.85 else 3)
            if i in (4,5,8,14):
                p.line((0,8,15,8),fill=11);p.line((8,0,8,15),fill=11)
                p.rectangle((7,7,9,9),fill=10)
        tile(i,im)
    for i in range(8):
        im=Image.new('P',(16,16));p=ImageDraw.Draw(im)
        a=i*math.pi/4
        def v(dx,dy):
            return round(7.5+dx*math.cos(a)-dy*math.sin(a)),round(7.5+dx*math.sin(a)+dy*math.cos(a))
        p.polygon([v(-5,-5),v(6,0),v(-5,5),v(-2,0)],fill=11,outline=10)
        tile(15+i,im)
    (d/'c1.idx').write_bytes(data)

def install(s,d):
    sprites(d)
    s=s.replace('init_video:\n','init_video:\n    clr.w $102090.l\n')
    assert s.count('.hulls:\n')==1
    s=s.replace('.hulls:\n','''.hulls:
    tst.w $102090.l
    beq.w .regular37
    addq.l #2,a0
    bra.w .single37
.regular37:
''').replace('    move.w #7744,(a2)','    move.w #7744,(a2)')
    at=s.index('    move.w (a0)+,d0\n    move.w #$700,d1',s.index('.regular37:')+50)
    s=s[:at]+'.single37:\n'+s[at:]
    block="""
    tst.w $102090.l
    beq.w .done37
    ; Charger les positions et les références de tuiles en trois blocs.
    lea $106400.l,a0
    move.w #$82d8,(a2)
    rept 24
    move.w (a0)+,(a1)
    endr
    move.w #$84d8,(a2)
    rept 24
    move.w (a0)+,(a1)
    endr
"""
    for i in range(216,240):
        block+=f"""    move.w #{64*i},(a2)
    move.w (a0)+,(a1)
    move.w (a0)+,(a1)
"""
    block+="""
    cmp.w #2,$102090.l
    bne.s .done37
    clr.w $102090.l
.done37:
"""
    pos=s.index('    rts',s.index('.radar:\n'))
    return s[:pos]+block+s[pos:]

