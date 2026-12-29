"""Profil IR68 114O. Même pilote vidéo et mêmes interruptions que 114N."""
from pathlib import Path
import struct,json
from object51 import Object
from reuse105 import assemble
from solid114n import section
from splice114d import link
def scene(mode):
    text="""    lea $100000.l,a0
    moveq #21,d1
    move.l #$00010001,d0
    bsr.w clear
    moveq #19,d1
    move.l #$00020002,d0
    bsr.w clear
"""
    if mode!='legacy':
        text+="""    lea $103000.l,a0
    moveq #41,d1
    moveq #0,d0
    bsr.w clear
"""
    text+="    lea -128(sp),sp\n    movea.l sp,a6\n"
    for i in ([2,1,0]if mode=='reverse'else [0,1,2]):
        text+=f"""    lea {0x10000+48*i}.l,a0
    lea {0x11200+24*i}.l,a5
    bsr.w place
    movea.l a6,a0
    lea 12(a5),a1
    lea $100000.l,a2
"""
        if mode=='legacy':
            text+="""    lea 96(a6),a3
    moveq #0,d4
    moveq #0,d5
    moveq #0,d6
    jsr $7800.l
"""
        else:
            text+="""    lea $103000.l,a3
    move.w 10(a5),d0
    jsr $8000.l
    tst.l d0
    bne.w invalid
"""
    return text+"""    lea 128(sp),sp
    jmp $5800.l
invalid:
    addq.w #1,$10280c.l
    lea 128(sp),sp
    rts
clear:
    rept 40
    move.l d0,(a0)+
    endr
    dbra d1,clear
    rts
place:
    lea $11000.l,a2
    move.w $102808.l,d0
    add.w d0,d0
    move.w 0(a2,d0.w),d4
    muls.w 8(a5),d4
    asl.l #2,d4
    swap d4
    add.w 6(a5),d4
    movea.l a6,a1
    moveq #7,d7
vertex:
    move.w (a0)+,d1
    add.w 2(a5),d1
    ext.l d1
    move.l d1,(a1)+
    move.w (a0)+,d2
    add.w 4(a5),d2
    ext.l d2
    move.l d2,(a1)+
    move.w (a0)+,d3
    add.w d4,d3
    ext.l d3
    move.l d3,(a1)+
    dbra d7,vertex
    rts
"""
def compact(code,filter):
    block=Path(__file__).with_name('compact114o.s').read_text()
    guard=Path(__file__).with_name('corner114o.s').read_text() if filter else ''
    rows=[]
    for i in range(21):
        rows.append(f"""    move.l (a2),d0
    cmp.l 160(a2),d0
    bne.s multi{i}
    move.l d0,d1
    swap d1
    cmp.w d0,d1
    bne.s multi{i}
    add.w d0,d0
    move.w 0(a3,d0.w),(a1)+
    bra.s end{i}
multi{i}:
    bsr.w mixed
    move.w d0,(a1)+
end{i}:
    lea 320(a2),a2""")
    return code.split('encode111:')[0]+block.replace('@ROWS@','\n'.join(rows)).replace('@FILTER@',guard)+'\nupload111:'+code.split('upload111:')[1]

def face_table(order):
    """Distances de sommets puis emplacements partagés des coupes du plan proche.

    La traversée des faces est fixe. Toute occurrence d'une même arête
    rencontre la même classification, même dans le sens opposé. Une arête
    traversante a donc toujours écrit sa première intersection avant la lecture.
    """
    if len(order) != 30 or any(x % 4 or not 0 <= x <= 28 for x in order):
        raise ValueError('indices de face')
    slots = {}
    refs = []
    for i in range(0, 30, 5):
        row = order[i:i+5]
        if row[0] != row[4] or len(set(row)) != 4:
            raise ValueError('quadrilatère')
        for a, b in zip(row, row[1:]):
            edge = (min(a,b), max(a,b))
            if edge in slots:
                refs.append(-slots[edge])
            else:
                # Réutiliser la zone des lignes avant son premier effacement.
                slots[edge] = -736 + len(slots)*4
                refs.append(slots[edge])
        refs.append(0)
    return '    dc.w ' + ','.join(str(v*3//2) for v in order) + '\n    dc.w ' + ','.join(map(str, refs))

def build(d):
    n=Path('tmp/bench114n')
    obj=Object((d/'solid.o').read_bytes())
    order=struct.unpack('>30H',section(obj,'faces'))
    assert all(v%4==0 and v<=28 for v in order)
    params=section(obj,'beams')
    assert len(params)==72
    for axis,x,y,z,amp,cap,*inks in struct.iter_unpack('>12h',params):
        if not (abs(x)<=500 and abs(y)<=500 and abs(z)+abs(amp)<3000 and
                0<=min(cap,*inks) and max(cap,*inks)<=14):raise ValueError('domaine')
    template=Path(__file__).with_suffix('.s').read_text()
    table=face_table(order)
    kernel=assemble(d,'section',template.replace('@FACES@',table))
    spin=(n/'spin.s').read_text()
    head=spin.split('draw111:\n')[0]+'draw111:\n'
    end='    dcb.b $5800-*,0\nencode111:'+spin.split('encode111:')[1]
    result={}
    for mode in ('legacy','cut','raw','reverse','fine','table'):
        code=spin if mode=='fine' else head+scene(mode)+end
        if mode=='table':
            code=code.replace('encode111:\n','encode111:\n    lea $40000.l,a3\n    moveq #0,d0\n').replace('    move.w d0,(a1)+\n    lea 318','''    movea.l a3,a4
    adda.l d0,a4
    adda.l d0,a4
    cmp.w (a4),d0
    beq.s *+6
    bsr.w guard
    move.w d0,(a1)+
    lea 318''')
            code+='\n'+Path(__file__).with_name('diagonal114o.s').read_text()
        if mode=='table':
            # Contrat du banc. 21 lignes actives, aucun attribut dans les encres.
            code=code.replace('    rept 25\n','    rept 21\n').replace('    and.w d5,d1\n','')
            code=code.replace('    addq.l #4,a0\n    dbra d6,pack111','    clr.l (a1)+\n    clr.l (a1)+\n    addq.l #4,a0\n    dbra d6,pack111')
            for offset in ['','158','160']:
                code=code.replace('    move.w '+offset+'(a2),d1\n    or.w d1,d0','    or.w '+offset+'(a2),d0')
        if mode in ('cut','raw','reverse','fine'):
            code=compact(code,mode!='raw')
        driver=assemble(d,mode,code)
        p=bytearray((n/'spin.p1').read_bytes()[:4096]).ljust(1048576,bytes(1))
        items=[(0x5000,driver,0x7000,False),(0x14000,(d/'pal.bin').read_bytes(),0x14210,False),
               (0x11000,(d/'wave.bin').read_bytes(),0x11200,False)]
        if mode=='table':items.append((0x40000,(d/'lut.bin').read_bytes(),0x60000,False))
        if mode in ('legacy','fine'):items.append((0x7800,(d/'solid_fast.bin').read_bytes(),0x8000,False))
        else:items.append((0x8000,kernel,0xa000,False))
        if mode=='fine':
            params0=(n/'spin.p1').read_bytes()[0x11200:0x11200+72]
            items.extend([(0x11200,params0,0x11400,False),(0x10000,(d/'local.bin').read_bytes(),0x11000,False)])
        else:items.extend([(0x11200,params,0x11400,False),(0x10000,(d/'beams.bin').read_bytes(),0x11000,False)])
        link(p,items)
        (d/(mode+'.p1')).write_bytes(p)
        result[mode]=sum(len(a[1]) for a in items)
    return dict(kernel=len(kernel),linked=result)
if __name__=='__main__':
    r=build(Path('tmp/bench114o'))
    print(r)
    Path('tmp/results114o/link114o.json').write_text(json.dumps(r,indent=2)+'\n')
