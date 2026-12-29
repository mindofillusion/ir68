"""Alternative sans perte. Les tuiles non codables passent en C."""
from pathlib import Path
from reuse105 import assemble
import json
d=Path('tmp/bench114p')
def kernel(s):
    s=s.replace('    move.w (a0),$401ffe.l','    move.w (a0),$401ffe.l\n    bsr.w initpatch')
    s=s.replace('    lea $40000.l,a3','''    lea $107000.l,a5
    movea.l a5,a4
    moveq #0,d0
    rept 192
    move.l d0,(a4)+
    endr
    lea $40000.l,a3''')
    s=s.replace('    add.w d3,d1\n    addq.w #1,d1','    tst.b d3\n    bmi.w complex\n    add.w d3,d1\n    addq.w #1,d1')
    s=s.replace("    moveq #0,d3\n    move.b 0(a3,d2.w),d3", """    move.w d2,d3
    lsr.w #8,d3
    add.w d3,d3
    move.w 0(a3,d3.w),d3
    andi.w #255,d2
    add.w d3,d2
    moveq #0,d3
    move.b 0(a3,d2.w),d3""")
    # Ne jamais envoyer une image partielle si le contrat de scène est dépassé.
    s=s.replace("    bsr.w draw111\n","    bsr.w draw111\n    tst.w $10280c.l\n    bne.w wait111\n")
    s=s.split('complex:\n')[0]+'''complex:
    cmpa.l #$1070c0,a5
    blo.s space
    addq.w #1,$10280c.l
    moveq #0,d0
    rts
space:
    moveq #39,d5
    sub.w d6,d5
    lsl.w #8,d5
    lsl.w #2,d5
    move.l a2,d4
    sub.l a0,d4
    divu.w #640,d4
    lsl.w #8,d4
    lsl.w #2,d4
    neg.w d4
    addi.w #$f801,d4
'''
    for n in [0,2,320,322]:
        if n==2 or n==322:s+='    addi.w #512,d5\n'
        if n==320:s+='    subi.w #512,d5\n    subi.w #512,d4\n'
        s+=f'''    move.w d4,384(a5)
    move.w d5,576(a5)
    move.w {n}(a2),d0
    andi.w #$ff00,d0
    move.w d0,192(a5)
    moveq #0,d1
    move.b {n+1}(a2),d1
    mulu.w #14,d1
    moveq #0,d2
    move.b {n+160}(a2),d2
    add.w d2,d1
    mulu.w #14,d1
    move.b {n+161}(a2),d2
    add.w d2,d1
    subi.w #210,d1
    move.w d1,(a5)+
'''
    s+='''    moveq #0,d0
    rts
initpatch:
    lea $3c0002.l,a1
    move.w #$8001,$3c0000.l
    move.w #$0fff,d0
    rept 96
    move.w d0,(a1)
    endr
    moveq #0,d0
'''
    for x in range(40):
        s+=f'    move.w #{0x7002+x*32+21},$3c0000.l\n    rept 4\n    move.w d0,(a1)\n    endr\n'
    s+='    rts\nupload111:\n'
    for x in range(40):
        s+=f'    move.w #{0x7002+x*32},$3c0000.l\n    rept 21\n    move.w (a0)+,(a1)\n    endr\n    addq.l #8,a0\n'
    s+='    lea $107000.l,a0\n    move.w #64,$3c0004.l\n'
    for addr in [64,65,0x8201,0x8401]:
        if addr==0x8201:s+='    move.w #1,$3c0004.l\n'
        s+=f'    move.w #{addr},$3c0000.l\n    rept 96\n    move.w (a0)+,(a1)\n    endr\n'
    return s+'    rts\n'
raw=(d/'strict.bin').read_bytes()
pages=[];index=bytearray()
for n in range(128):
    page=raw[256*n:256*(n+1)]
    if not page in pages:pages.append(page)
    index.extend((256+256*pages.index(page)).to_bytes(2,'big'))
lookup=bytes(index)+b''.join(pages)
assert len(lookup)<32768
for i in range(32768):
    off=2*(i>>8)
    assert lookup[int.from_bytes(index[off:off+2],'big')+(i&255)]==raw[i]
(d/'pages.bin').write_bytes(lookup)
sizes={'pages':len(lookup)}
for name,base in [('strict','micro'),('stable','pan')]:
    code=assemble(d,name+'_driver',kernel((d/(base+'.s')).read_text()))
    assert len(code)<=0x2800,len(code)
    p=bytearray((d/(base+'.p1')).read_bytes())
    p[0x5000:0x7800]=code.ljust(0x2800,b'\0')
    p[0x40000:0x48000]=lookup.ljust(32768,bytes(1))
    (d/(name+'.p1')).write_bytes(p)
    sizes[name]=len(code)
Path('tmp/results114p/strict114p.json').write_text(json.dumps(sizes,indent=2)+'\n')
