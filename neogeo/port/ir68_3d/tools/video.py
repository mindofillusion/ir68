from pathlib import Path
import math,struct,sys
d=Path('orbite')
def words(fname,items):(d/fname).write_bytes(b''.join(struct.pack('>H',v&65535)for v in items))
maps=[0]*(377*64);fix=[0]*1280
# premier sprite, colonnes, lignes, tuile, palette
groups=[(1,32,16,0,2),(33,4,4,1680,8),(37,4,4,1664,6),(41,24,16,512,3),(65,24,16,896,4),(89,24,16,1280,5),(113,8,6,2048,7),(121,8,6,2048,7)]
for ix,w,h,base,p in groups:
 for x in range(w):
    for y in range(h):
        o=64*(ix+x)+2*y
        maps[o:o+2]=[base+x*h+y,p<<8]
for i in range(4):
 maps[(129+i)*64:(129+i)*64+2]=[1750+i,9<<8]
for x in range(40):
 fix[32*x]=1120
 fix[32*x+29]=1121
 for y in range(4):fix[32*x+25+y]=256+4*x+y
for x in range(4):
 for y in range(4):fix[32*(x+18)+12+y]=1100+4*x+y+0x9000
for x in range(20):
 for y in range(10):
    off=64*(133+x)+2*y
    maps[off:off+2]=[1760+10*x+y,15<<8]
for i in range(63):
 off=64*(153+i)
 maps[off:off+2]=[2024+(5 if i==62 else (i*3)%5),15<<8]
for i in range(128):
 off=64*(216+i)
 maps[off:off+2]=[1960+(i&63),15<<8]
for i in range(364,377):maps[i*64+1]=28<<8
words('discs.bin',[v for k in range(49*200)for v in [32768+k,15<<8]])
words('skins.bin',[v for skin in range(12)for k in range(384)for v in ([46080+384*skin+k,(16+skin)<<8] if skin else [512+k,3<<8])])
jump=fix.copy()
for x in range(4):
 for y in range(4):jump[32*(x+18)+12+y]=0
for i,c in enumerate(b'HYPERSPACE'):jump[32*(i+15)+3]=0xa000+c
words('jump.bin',jump)
words('maps.bin',maps);words('fix.bin',fix)
s=Path('console/startup.s').read_text()
s=s.replace('    dcb.b $1000-*,0','    include "bound.s"\n    dcb.b $1000-*,0')
(d/'bound.s').write_bytes(Path('port/ir68_3d/tools/bound.s').read_bytes())
s=s.replace('    jsr INIT_RUST.l','    jsr init_video.l\n    jsr INIT_RUST.l\n    move.w #$ffff,$100230.l\n    jsr FRAME_RUST.l')
s=s.replace('    stop #$2000','    stop #$2000\n    move.b $300000.l,$100230.l\n    move.b $380000.l,$100231.l\n    jsr present.l')
s+="""
    even
palette:
    incbin "pal.bin"
    incbin "landing.pal"
cartes:
    incbin "maps.bin"
fixmap:
    incbin "fix.bin"
jumpfix:
    incbin "jump.bin"
streak_table:
    incbin "warp.bin"
diagrams:
    incbin "discs.bin"
skins:
    incbin "skins.bin"
init_video:
    clr.l $102068.l
    clr.l $10206c.l
    move.w #-1,$102070.l
    clr.w $102062.l
    clr.w $102064.l
    lea palette.l,a0
    lea $400000.l,a1
    move.w #527,d0
.colors:
    move.w (a0)+,(a1)+
    dbra d0,.colors
    clr.w $401ffe.l
    lea $3c0000.l,a2
    lea 2(a2),a1
    clr.w (a2)
    move.w #1507,d0
.tiles:
    rept 16
    move.w (a0)+,(a1)
    endr
    move.b d0,$300001
    dbra d0,.tiles
    move.w #$7000,(a2)
    move.w #79,d0
.fix:
    rept 16
    move.w (a0)+,(a1)
    endr
    dbra d0,.fix
    move.w #$8201,(a2)
    move.w #$40,d0
    rept 128
    move.w d0,(a1)
    endr
    move.w #$8001,(a2)
    move.w #$0fff,d0
    rept 376
    move.w d0,(a1)
    endr
    move.w #$8286,(a2)
    move.w #$40,d0
    rept 19
    move.w d0,(a1)
    endr
    move.w #$8359,(a2)
    rept 19
    move.w d0,(a1)
    endr
    move.b d0,$300001
    rts
present:
    lea $3c0000.l,a2
    lea 2(a2),a1
    move.w $102060.l,d0
    beq.w flight
    cmp.w #3,d0
    beq.w system32
    cmp.w #2,d0
    beq.w jump
    tst.w $102064.l
    beq.w ready
    clr.w $102064.l
    move.w #1,$102062.l
    bsr.w hide_flight
    move.w #$8285,(a2)
    move.w #$ec0a,(a1)
    move.w #$8485,(a2)
    clr.w (a1)
    move.w #$8299,(a2)
    lea $102400.l,a0
    rept 63
    move.w (a0)+,(a1)
    endr
    move.w #$8499,(a2)
    rept 63
    move.w (a0)+,(a1)
    endr
    lea $104000.l,a0
    bra.w draw
jump:
    cmp.w #2,$102062.l
    beq.w streaks
    move.w #2,$102062.l
    bsr.w hide_chart
    lea jumpfix.l,a0
    bsr.w draw
streaks:
    lea $109200.l,a0
    move.w #$82d8,(a2)
    rept 128
    move.w (a0)+,(a1)
    endr
    move.w #$84d8,(a2)
    rept 128
    move.w (a0)+,(a1)
    endr
ready:
    rts
hide_flight:
    moveq #0,d0
    move.w #33281,(a2)
    move.w d0,(a1)
    move.w #33313,(a2)
    move.w d0,(a1)
    move.w #33317,(a2)
    move.w d0,(a1)
    move.w #33321,(a2)
    move.w d0,(a1)
    move.w #33345,(a2)
    move.w d0,(a1)
    move.w #33369,(a2)
    move.w d0,(a1)
    move.w #33393,(a2)
    move.w d0,(a1)
    move.w #33401,(a2)
    move.w d0,(a1)
    move.w #33409,(a2)
    move.w d0,(a1)
    move.w #33410,(a2)
    move.w d0,(a1)
    move.w #33411,(a2)
    move.w d0,(a1)
    move.w #33412,(a2)
    move.w d0,(a1)
    rts
hide_chart:
    moveq #0,d0
    move.w #$8285,(a2)
    move.w d0,(a1)
    move.w #$8299,(a2)
    rept 63
    move.w d0,(a1)
    endr
    rts
draw:
    ; Transférer uniquement les lignes variables du plan FIX.
    move.w #32,4(a2)
""" 
for row in [2,3,4,12,13,14,15,23,25,26,27,28]:
 s+=f"""    move.w #{0x7000+row+(576 if 12<=row<=15 else 0)},(a2)
"""
 for column in (range(18,22) if 12<=row<=15 else range(40)):
    s+=f"    move.w {2*(32*column+row)}(a0),(a1)\n"
s+="""
    move.w #1,4(a2)
    rts
system32:
    tst.w $10206e.l
    beq.w .points
    moveq #0,d0
    move.w $10206c.l,d0
    cmp.w $102070.l,d0
    beq.w .cached
    move.w d0,$102070.l
    lsl.l #2,d0
    lea diagrams.l,a0
    adda.l d0,a0
"""
for i in range(20):
 s+=f"""    move.w #{(344+i)*64},(a2)
    rept 20
    move.w (a0)+,(a1)
    endr
"""
s+="""
    cmp.w #3,$102062.l
    bne.w ready
.cached:
    clr.w $10206e.l
    lea $102934.l,a0
"""
for i in range(13):
 s+=f"""    move.w #{(364+i)*64},(a2)
    move.w (a0)+,(a1)
"""
s+="""
    lea $104a00.l,a0
    cmp.w #3,$102062.l
    beq.w .labels
    move.w #3,$102062.l
    bsr.w hide_flight
    move.w #$8358,(a2)
    move.w #$ec0a,(a1)
    move.w #$8558,(a2)
    clr.w (a1)
    bsr.w draw
    bra.w .points
.labels:
    move.w #32,4(a2)
"""
for row in [2,4,25]:
 s+=f"""    move.w #{0x7000+row},(a2)
"""
 for column in range(40):
    s+=f"    move.w {2*(32*column+row)}(a0),(a1)\n"
s+="""
    move.w #1,4(a2)
.points:
    lea $102900.l,a0
    move.w #$836c,(a2)
    rept 13
    move.w (a0)+,(a1)
    endr
    move.w #$856c,(a2)
    rept 13
    move.w (a0)+,(a1)
    endr
    rts
flight:
    cmp.w #4,$102062.l
    beq.w restore33
    move.w $102068.l,d0
    cmp.w $10206a.l,d0
    beq.w body_ready
    move.w d0,$10206a.l
    mulu.w #1536,d0
    lea skins.l,a0
    adda.l d0,a0
"""
for i in range(24):
 s+=f"""    move.w #{(41+i)*64},(a2)
    rept 32
    move.w (a0)+,(a1)
    endr
"""
s+="""
    rts
body_ready:
    move.w $102062.l,d4
    beq.w cockpit
    clr.w $102062.l
    cmp.w #1,d4
    bne.s .nosky
    bsr.w hide_chart
    bra.w .clean
.nosky:
    cmp.w #2,d4
    beq.w .nolines
    move.w #$8358,(a2)
    moveq #0,d0
    move.w d0,(a1)
    move.w #$836c,(a2)
    rept 13
    move.w d0,(a1)
    endr
    bra.w .clean
.nolines:
    move.w #$82d8,(a2)
    moveq #0,d0
    rept 128
    move.w d0,(a1)
    endr
.clean:
    lea fixmap.l,a0
    ; Le pilote de vol réécrit lui-même les lignes 3, 4 et 23.
    move.w #32,4(a2)
"""
for row in [2,12,13,14,15,25,26,27,28]:
 s+=f"""    move.w #{0x7000+row+(576 if 12<=row<=15 else 0)},(a2)
"""
 for column in (range(18,22) if 12<=row<=15 else range(40)):
    s+=f"    move.w {2*(32*column+row)}(a0),(a1)\n"
s+="""
    move.w #1,4(a2)
cockpit:
    lea $102000.l,a0
"""
for i,(ix,w,h,base,p) in enumerate(groups):
 s+=f"""    move.w #{0x8200+ix},(a2)
    move.w (a0)+,(a1)
    move.w #{0x8400+ix},(a2)
    move.w (a0)+,(a1)
"""
 if i>=3:
    s+=f"""    move.w #{0x8000+ix},(a2)
    move.w (a0)+,d0
    rept {w}
    move.w d0,(a1)
    endr
"""
 else:s+='    addq.l #2,a0\n'
s+="""
    tst.w d4
    beq.s .hulls
    addq.l #4,a0
    bra.w .radar
.hulls:
"""
for i in [113,121]:
 s+=f"""    move.w (a0)+,d0
    move.w #$700,d1
"""
 for ix in range(i,i+8):
    s+=f"""    move.w #{64*ix},(a2)
    rept 6
    move.w d0,(a1)
    move.w d1,(a1)
    addq.w #1,d0
    endr
"""
s+="""
.radar:
    ; Effacer l'ancien écho du scanner et afficher le nouveau
    move.w (a0)+,(a2)
    move.w (a0)+,(a1)
    move.w (a0)+,(a2)
    move.w (a0)+,(a1)
    move.w #$8281,(a2)
    rept 4
    move.w (a0)+,(a1)
    endr
    move.w #$8481,(a2)
    rept 4
    move.w (a0)+,(a1)
    endr
    move.w #32,4(a2)
    lea $102100.l,a0
"""
for y in [3,4,23]:
 s+=f"""    move.w #{0x7000+y},(a2)
    rept 40
    move.w (a0)+,(a1)
    endr
"""
for x in [0,32]:
 s+=f"""    move.w #{0x7000+25+32*x},(a2)
    rept 8
    move.w (a0)+,(a1)
    endr
"""
s+="""
    move.w #1,4(a2)
    rts
"""
s+="""
restore33:
    bsr.w hide_flight
    move.w #$8215,(a2)
    move.w #$40,(a1)
    lea cartes+128.l,a0
"""
for i in range(1,21):
 s+=f"""    move.w #{64*i},(a2)
    rept 32
    move.w (a0)+,(a1)
    endr
    lea 64(a0),a0
"""
s+="""
    move.w #1,$102062.l
    rts
blank33:
    dcb.w 1280,0

"""
import weapons
s=weapons.install(s,d)
s=s.replace('init_video:\n','init_video:\n    clr.l $102092.l\n')
# Lors du changement de caméra, masquer le cockpit FIX, puis le restituer.
s=s.replace('.clean:\n    lea fixmap.l,a0',""".clean:
    lea fixmap.l,a0
    move.w $102092.l,d0
    move.w d0,$102094.l
    beq.s .normal45
    lea blank33.l,a0
.normal45:""")
s=s.replace('cockpit:\n',"""cockpit:
    move.w $102092.l,d0
    cmp.w $102094.l,d0
    beq.s .ready45
    move.w d0,$102094.l
    lea fixmap.l,a0
    tst.w d0
    beq.s .fix45
    lea blank33.l,a0
.fix45:
    bsr.w draw
.ready45:
""")
from field import install
s=install(s,d)
sys.path.insert(0,"port/pad68/firmware")
import service
s=service.install(s,d)
from fast import setup
(d/'startup.s').write_text(setup(d,s))
# Le banc IR68 29 emploie une ROM C de 1 Mio pour sa police de test.
# Garder le lanceur original intact et contrôler la taille étendue dans cette variante.
s=Path('console/packneo.py').read_text()
s=s.replace("padded('v1.bin',1048576)","padded('v1.bin',2097152)").replace("parts=[p,s,", """c=Path("compact.c").read_bytes()
    need(len(c)==2097152,'banques C')
    parts=[p,s,""")
assert s.count('len(c)==1048576')==1
s=service.pack(s)
(d/'pack.py').write_text(s.replace('len(c)==1048576','len(c)==8388608'))


