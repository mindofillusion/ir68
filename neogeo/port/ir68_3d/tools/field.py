"""Plan de piste et objets 3D."""
from pathlib import Path
import struct
def install(s,d):
    groups=[]
    for i in range(8):groups.append((4,6,4128+24*(i%3)))
    for i in range(12):groups.extend([(1,1,4200+j)for j in range(3)])
    groups.extend([(8,4,4096),(6,2,4203),(6,4,4215)])
    ids=[];j=153
    for w,h,base in groups:ids.append(j);j+=w
    assert len(ids)==47 and j<344
    sky=(d/'field.map').read_bytes()
    mapping=bytearray()
    for x in range(20):
        mapping+=sky[20*x:20*x+20]
        for y in range(8):mapping+=struct.pack('>HH',0,0x1d30+(x<10))
    for w,h,base in groups:
        for i in range(w*h):mapping+=struct.pack('>HH',base+i,0x1d30)
    (d/'ground.bin').write_bytes(mapping)
    s=s.replace('    beq.w flight','''    beq.w flight
    cmp.w #5,d0
    beq.w field34''').replace('flight:\n    cmp.w #4,','''flight:
    cmp.w #5,$102062.l
    beq.w cleanup34
    cmp.w #4,''')
    s+="""
    even
tiles34:
    incbin "ground.bin"
field34:
    cmp.w #5,$102062.l
    beq.w stages34
    move.w #5,$102062.l
    move.w #1,$10207c.l
    move.l #-1,$102080.l
    bsr.w hide_flight
    move.w #$8215,(a2)
    move.w d0,(a1)
    move.w #$8358,(a2)
    move.w d0,(a1)
    move.w #$836c,(a2)
    rept 13
    move.w d0,(a1)
    endr
    lea blank33.l,a0
    bra.w draw
stages34:
    move.w $10207c.l,d0
    beq.w live34
    subq.w #1,d0
    bne.w objects34
    move.w #2,$10207c.l
    lea tiles34.l,a0
"""
    def upload(first,count,n):
        return ''.join(f"""    move.w #{64*i},(a2)
    rept {n}
    move.w (a0)+,(a1)
    endr
"""for i in range(first,first+count))
    s+=upload(1,20,26)
    s+="""
    rts
objects34:
    cmp.w #1,d0
    bne.w extras34
    move.w #3,$10207c.l
    lea tiles34+1040.l,a0
"""
    for idx,(w,h,_)in zip(ids[:8],groups[:8]):s+=upload(idx,w,h*2)
    s+="""
    rts
extras34:
    clr.w $10207c.l
    lea tiles34+1808.l,a0
"""
    for idx,(w,h,_)in zip(ids[8:],groups[8:]):s+=upload(idx,w,h*2)
    s+='    move.w #$8299,(a2)\n'
    for w,h,_ in groups:s+='    move.w #0,(a1)\n'+'    move.w #$40,(a1)\n'*(w-1)
    s+="""
    rts
live34:
    move.w #2,4(a2)
    move.l $1061b8.l,d0
    cmp.l $102080.l,d0
    beq.w mobile34
    move.l d0,$102080.l
    swap d0
    add.w #72,d0
"""
    for col in range(20):
        if col==10:s+='    move.w $1061ba.l,d0\n'
        s+=f"""    move.w #{64*(1+col)+10},(a2)
    rept 8
    move.w d0,(a1)
    addq.w #1,d0
    endr
"""
        if col<9:s+='    sub.w #16,d0\n'
    s+="""
    move.w #$8201,(a2)
    move.w #$fc0d,(a1)
    move.w #$8401,(a2)
    move.w #0,(a1)
mobile34:
    move.w $1061bc.l,d0
"""
    for i in range(ids[-1],j):
        s+=f"""    move.w #{64*i},(a2)
    rept 4
    move.w d0,(a1)
    addq.w #1,d0
    endr
"""
    s+="""
    move.w #1,4(a2)
    lea $106000.l,a0
"""
    for i,(w,h,_) in zip(ids,groups):
        s+=f"""    move.w #{0x8000+i},(a2)
    move.w (a0)+,d0
    rept {w}
    move.w d0,(a1)
    endr
    move.w #{0x8200+i},(a2)
    move.w (a0)+,(a1)
    move.w #{0x8400+i},(a2)
    move.w (a0)+,(a1)
    addq.l #2,a0
"""
    s+="""
    move.w #32,4(a2)
    lea $102280.l,a0
    move.w #$701c,(a2)
    rept 40
    move.w (a0)+,(a1)
    endr
    move.w #$7002,(a2)
    rept 40
    move.w (a0)+,(a1)
    endr
    move.w #1,4(a2)
    rts
cleanup34:
    bsr.w hide_flight
    move.w #4,$102062.l
    move.w #$8299,(a2)
"""
    s+=f"""    rept {j-153}
    move.w d0,(a1)
    endr
    move.w #$8099,(a2)
    move.w #$fff,d0
    rept {j-153}
    move.w d0,(a1)
    endr
    lea cartes+19584.l,a0
"""
    for i in range(153,j):
        s+=f"""    move.w #{i*64},(a2)
    move.w (a0)+,(a1)
    move.w (a0)+,(a1)
    lea 124(a0),a0
"""
    return s+'    rts\n'


