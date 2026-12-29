"""Spécialisation MC68000 des buffers 80 x 50 de mots profondeur/encre."""
from pathlib import Path
from object51 import Object
from reuse105 import assemble
import struct
PALETTES=(0x14000,0x44000,0x45000)
LUT=0x52000

def native(d):
    obj=Object((d/'fixpack.o').read_bytes())
    def section(name):
        i=obj.names.index('.ir68.'+name)
        if any(s[1] in (4,9) and s[7]==i for s in obj.sh):
            raise ValueError('relocalisation inattendue')
        return bytes(obj.contents(i))
    if section('format')!=struct.pack('>6H',114,5,80,50,0x0f0f,47):
        raise ValueError('format de surface')
    raw=section('pairs')
    if len(raw)!=3856 or raw!=(d/'pairs.raw').read_bytes():raise ValueError('table de paires')
    return raw

def unpack(data):
    if len(data)!=94:return None
    return b''.join(data[:28]+data[28+4*i:32+4*i]for i in reversed(range(16)))+data[92:]

def palette_images(d,p):
    slots=[]
    for base in PALETTES:
        data=(d/f'{base:x}.pal').read_bytes()
        if unpack(data)!=p[base:base+514] or any(p[base+1024:base+1118]):
            return []
        slots.append((base+1024,data))
    return slots

BROADCAST="""    org $9e00
    movem.l d3-d6,-(sp)
    movea.l d0,a0
    lea 1024(a0),a0
    movem.l (a0)+,d0-d6
    lea $400200.l,a1
    rept 16
    move.l (a0)+,-(a1)
    movem.l d0-d6,-(a1)
    endr
    move.w (a0),$401ffe.l
    movem.l (sp)+,d3-d6
    rts"""

def specialize(src,variant):
    """Le moteur secondaire conserve intégralement ses règles de motifs."""
    if variant not in ('flat','pair','shift'):return src
    if src.count('encode111:')!=1 or src.count('upload111:')!=1:
        raise ValueError('points de liaison manquants')
    a=src.index('encode111:');b=src.index('upload111:',a)
    if src[a:b]!="""encode111:
    lea $100000.l,a0
    lea $102000.l,a1
    moveq #39,d6
    moveq #15,d5
pack111:
    movea.l a0,a2
    rept 25
    move.w (a2)+,d0
    lsl.w #4,d0
    move.w (a2),d1
    and.w d5,d1
    or.w d1,d0
    lsl.w #4,d0
    move.w 158(a2),d1
    and.w d5,d1
    or.w d1,d0
    lsl.w #4,d0
    move.w 160(a2),d1
    and.w d5,d1
    or.w d1,d0
    move.w d0,(a1)+
    lea 318(a2),a2
    endr
    addq.l #4,a0
    dbra d6,pack111
    rts
""":
        raise ValueError('mise en page non qualifiée')
    body=['''encode111:
    lea $100000.l,a0
    lea $102000.l,a1
    moveq #39,d6
    move.w #$0f0f,d5
''']
    if variant!='shift':body.append('    lea $52000.l,a3\n')
    body.append('pack111:\n')
    for j in range(25):
        n=320*j
        if variant=='flat':
            body.append(f"""    move.l {n}(a0),d0
    cmp.l {n+160}(a0),d0
    bne.s pair{j}
    cmp.w {n}(a0),d0
    bne.s pair{j}
    andi.w #15,d0
    add.w d0,d0
    move.w (a4,d0.w),(a1)+
    bra.s next{j}
pair{j}:
""")
        for off in [n+1,n+161]:
            body.append(f'    movep.w {off}(a0),d0\n    and.w d5,d0\n')
            if variant=='shift':
                body.append('''    move.w d0,d1
    lsr.w #4,d1
    or.w d1,d0
    move.b d0,(a1)+
''')
            else:
                body.append('    move.b (a3,d0.w),(a1)+\n')
        if variant=='flat':body.append(f'next{j}:\n')
    body.append('    addq.l #4,a0\n    dbra d6,pack111\n    rts\n')
    body=''.join(body)
    if variant=='flat':body=body.replace('pack111:', '    lea $53000.l,a4\npack111:')
    return src[:a]+body+src[b:]

def floor(src):
    """Réduire le nettoyage uniquement après reconnaissance de la boucle totale."""
    mark='    btst #11,d0\n    bne.s odd'
    expected=''.join(f"""    btst #11,d0
    bne.s odd{i}
    move.w d3,(a0)+
    bra.s both{i}
odd{i}:
    move.w d6,(a0)+
both{i}:
    add.w d2,d0
"""for i in range(80))
    header='    moveq #49,d1\nclear111:'
    prefix="""eye_ready111:
    move.w (a5)+,d0
    ori.w #$fff0,d0
    move.w d0,d1
    swap d0
    move.w d1,d0
    lea $100000.l,a0
    moveq #49,d1
clear111:
    rept 40
    move.l d0,(a0)+
    endr
    dbra d1,clear111
    move.w (a5)+,6(a6)
    btst #0,7(a6)
    beq.w objects111
    lea $101040.l,a0
    moveq #40,d5
    sub.w 2(a6),d5
    muls.w #48,d5
    moveq #1,d4
floor111:
    move.l d5,d2
    divu.w d4,d2
    move.w d2,d0
    muls.w #-40,d0
    move.w (a6),d1
    muls.w #48,d1
    add.w d1,d0
    move.w d2,d1
    add.w 4(a6),d1
    muls.w #48,d1
    andi.w #2048,d1
    move.w d2,d3
    lsl.w #4,d3
    addq.w #3,d3
    tst.w d1
    beq.s light111
    addq.w #1,d3
light111:
    move.w d3,d6
    eori.w #7,d6
"""
    suffix="""    addq.w #1,d4
    cmpi.w #25,d4
    bne.w floor111
objects111:"""
    if src.count(prefix+expected+suffix)!=1 or src.count(header)!=1 or src.count(mark)!=80:
        return src
    body='    lsl.w #4,d2\n    lsl.w #4,d0\n'+expected.replace(mark,'    bmi.s odd')
    return src.replace(expected,body).replace(header,'''    moveq #49,d1
    btst #0,1(a5)
    beq.s clear111
    moveq #25,d1
clear111:''')

def build(d,base,k,variant,broadcast=True,terrain=False,urban=True):
    label=k if urban and variant=='pair' and broadcast and terrain else variant+('-pal' if broadcast else '-raw')+('-floor' if terrain else '')
    p=bytearray((base/f'{k}.p1').read_bytes())
    src=(base/'renderer.s').read_text()
    old=(base/'renderer.bin').read_bytes()
    if old!=p[0x5000:0x5000+len(old)]:raise ValueError('programme source')
    table=native(d)
    if variant in ('pair','flat') and any(p[LUT:0x53020]):variant='shift'
    slots=palette_images(d,p) if broadcast else []
    renderer=assemble(d,label,specialize(floor(src) if terrain else src,variant))
    if len(renderer)>0x2000:raise ValueError('capacité P1')
    swap=assemble(d,'broadcast',BROADCAST) if slots else (base/'swap.bin').read_bytes()
    if len(swap)>512:raise ValueError('débordement IRQ')
    # Les six octets après le RTS de D sont la fin du lecteur 113.
    # Vérifier ce reliquat avant toute extension de la région.
    gap=p[0x5000+len(old):0x5000+len(renderer)]
    if any(gap) and gap!=bytes.fromhex('329832984e75').ljust(len(gap),b'\0'):
        raise ValueError('fin de lecteur inconnue')
    p[0x5000:0x5000+len(renderer)]=renderer
    p[0x9e00:0xa000]=swap.ljust(512,b'\0')
    if variant in ('pair','flat'):slots.append((LUT,table))
    if variant=='flat':slots.append((0x53000,struct.pack('>16H',*(v*0x1111 for v in range(16)))))
    for addr,data in slots:
        if any(p[addr:addr+len(data)]):raise ValueError('zone occupée')
        p[addr:addr+len(data)]=data
    city=(base/'pack.bin').read_bytes()
    if label==k and variant=='pair':
        city=details(d,base,p)
        if len(city)>0x7e0:raise ValueError('capacité du lecteur de motifs')
        p[0x9020:0x9800]=city.ljust(0x7e0,b'\0')
    (d/f'{label}.p1').write_bytes(p)
    if label==k:
        cart=bytearray((base/(k+'.neo')).read_bytes())
        cart[4096:1052672:2],cart[4097:1052672:2]=p[1::2],p[0::2]
        (d/f'{label}.neo').write_bytes(cart)
    return dict(name=label,variant=variant,renderer=len(renderer),swap=len(swap),urban=len(city),added_data=sum(len(v)for _,v in slots))

def details(d,base,p):
    """Le moteur de ville fournit des encres 0..15, sans profondeur."""
    old=(base/'pack.bin').read_bytes()
    if old!=p[0x9020:0x9020+len(old)] or any(p[0x9020+len(old):0x9800]):
        raise ValueError('lecteur des motifs')
    src=(base/'pack.s').read_text()
    if assemble(d,'check_city',src)!=old:raise ValueError('source du lecteur')
    begin=src[:src.index('pack111:')]
    end=src[src.index('next20:')+7:]
    if '    lea $48000.l,a3' not in begin or '    lea $46000.l,a4' not in begin or 'console:' not in end:
        raise ValueError('format des motifs')
    main=[begin,'    lea $52000.l,a2\npack111:\n']
    slow=[]
    for j in range(21):
        n=j*320
        main.append(f"""    move.l {n}(a0),d0
    cmp.l {n+160}(a0),d0
    bne.w detail{j}
    cmp.w {n}(a0),d0
    bne.w detail{j}
    add.w d0,d0
    move.w (a4,d0.w),(a1)+
next{j}:
""")
        slow.append(f"""detail{j}:
    movep.w {n+1}(a0),d0
    movep.w {n+161}(a0),d1
    move.b (a2,d0.w),d0
    lsl.w #8,d0
    move.b (a2,d1.w),d0
    move.w d0,d1
    andi.w #4095,d1
    add.w d1,d1
    move.w (a3,d1.w),d2
    beq.s keep{j}
    move.w d0,d1
    rol.w #4,d1
    and.w d5,d1
    add.w d1,d1
    add.w d2,d1
    move.w (a3,d1.w),d0
keep{j}:
    move.w d0,(a1)+
    bra.w next{j}
""")
    return assemble(d,'urban',''.join(main)+end+'\n'+''.join(slow))

