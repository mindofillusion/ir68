"""Profil fixe 114N, 160 × 84 octets. Grille à $103000, carte à $102000."""
from pathlib import Path
import struct,json
from reuse105 import assemble
from object51 import Object
from solid114n import section
def raster(n):
    s=(n/'solid_fast.s').read_text()
    for a,b in [('-196','-364'),('#7,d4\n    asr.w #4,d4','#3,d4\n    asr.w #3,d4'),
        ('#7,d5\n    asr.w #4,d5','#3,d5\n    asr.w #3,d5'),
        ('#7,d6\n    asr.w #4,d6','#3,d6\n    asr.w #3,d6'),
        ('#7,d0\n    asr.w #4,d0','#3,d0\n    asr.w #3,d0'),
        ('#42,','#84,'),('#80,d0','#160,d0'),('$00500000','$00a00000'),
        ('oblique:\n    lsl.w #2,d0\n    addq.w #8,d0','oblique:\n    lsl.w #1,d0\n    addq.w #4,d0'),
        ('addq.w #8,d2','addq.w #4,d2'),('asl.l #4,d4','asl.l #3,d4'),('asl.w #4,d5','asl.w #3,d5'),
        ('    add.w d0,d0\n    lea (a1','    lea (a1'),('    move.w d5,(a2)+','    move.b d5,(a2)+'),
        ('    cmpi.b #14,1(a1)','    tst.w (a1)\n    beq.w reject\n    cmpi.w #14,(a1)')]:
        assert a in s,a
        s=s.replace(a,b)
    edge=Path(__file__).with_name('edge114p.s').read_text()
    s=s.replace('    asl.w #3,d5\nwalk:',edge+'walk:')
    s=s.replace('spans:\n','spans:\n    lea tail(pc),a3\n').replace('    ble.s nofill','    ble.w nofill')
    s=s[:s.index('    subq.w #1,d1\n    lea (a1')]+"""    lea (a1,d0.w),a2
    neg.w d1
    add.w d1,d1
    jmp (a3,d1.w)
    rept 160
    move.b d5,(a2)+
    endr
tail:
"""+s[s.index('nofill:'):]
    return s.replace('moveq #160,d0','move.w #160,d0')
def encode():
    rows=[]
    for i in range(21):
        rows.append(f"""    move.l (a2),d0
    cmp.l 160(a2),d0
    bne.s multi{i}
    cmp.l 320(a2),d0
    bne.s multi{i}
    cmp.l 480(a2),d0
    bne.s multi{i}
    move.l d0,d1
    ror.l #8,d1
    cmp.l d1,d0
    bne.s multi{i}
    ror.w #4,d0
    andi.w #$f000,d0
    addq.w #1,d0
    bra.s end{i}
multi{i}:
    bsr.w mixed
end{i}:
    move.w d0,(a1)+
    lea 640(a2),a2""")
    bits=[]
    for i in range(1,16):
        ix=i//4*160+i%4
        bits.append(f"""    move.b {ix}(a2),d3
    cmp.b d0,d3
    beq.s ok{i}
    bset #{i-1},d2
    cmp.b d1,d3
    beq.s ok{i}
    tst.b d1
    bne.w complex
    move.b d3,d1
ok{i}:""")
    return """    lea $103000.l,a0
    lea $102000.l,a1
    lea $40000.l,a3
    moveq #39,d6
column:
    movea.l a0,a2
"""+'\n'.join(rows)+"""
    clr.l (a1)+
    clr.l (a1)+
    addq.l #4,a0
    dbra d6,column
    rts
mixed:
    moveq #0,d0
    move.b (a2),d0
    moveq #0,d1
    moveq #0,d2
"""+'\n'.join(bits)+"""
    ror.w #4,d0
    subq.w #1,d1
    mulu.w #96,d1
    moveq #0,d3
    move.b 0(a3,d2.w),d3
    add.w d3,d1
    addq.w #1,d1
    or.w d1,d0
    rts
complex:
    ror.w #4,d0
    moveq #0,d1
    move.b 3(a2),d1
    mulu.w #14,d1
    moveq #0,d2
    move.b 480(a2),d2
    add.w d2,d1
    mulu.w #14,d1
    move.b 483(a2),d2
    add.w d2,d1
    addi.w #1134,d1
    or.w d1,d0
    rts
"""
def build(d):
    n=Path('tmp/bench114n')
    obj=Object((d/'solid.o').read_bytes())
    original=(n/'spin.p1').read_bytes()
    assert section(obj,'instances')==original[0x11200:0x11200+72]
    assert section(obj,'faces')==(n/'solid_fast.bin').read_bytes()[-60:]
    kernel=assemble(d,'grid160',raster(n))
    lookup=(d/'lookup.bin').read_bytes()
    assert len(lookup)==32768 and max(lookup)<96
    sizes={}
    for mode,old in [('micro','spin'),('pan','after')]:
        base=(n/(old+'.s')).read_text()
        head=base.split('encode111:')[0].replace('$100000','$103000').replace('moveq #21,d1','moveq #43,d1').replace('moveq #19,d1','moveq #39,d1')
        head=head.replace('$00010001','$01010101').replace('$00020002','$02020202')
        driver=assemble(d,mode,head+'encode111:\n'+encode()+'upload111:'+base.split('upload111:')[1])
        assert len(driver)<=0x2800 and len(kernel)<=0x800
        p=bytearray((n/(old+'.p1')).read_bytes())
        p[0x5000:0x7800]=driver.ljust(0x2800,b'\0')
        p[0x7800:0x8000]=kernel.ljust(0x800,b'\0')
        p[0x40000:0x48000]=lookup
        (d/(mode+'.p1')).write_bytes(p)
        sizes[mode]=len(driver)
    r=dict(kernel=len(kernel),lookup=len(lookup),driver=sizes)
    print(r)
    Path('tmp/results114p/link114p.json').write_text(json.dumps(r,indent=2)+'\n')
if __name__=='__main__':build(Path('tmp/bench114p'))
