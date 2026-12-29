"""Lier l'opérateur convexe et sa table de faces au profil 68000."""
from pathlib import Path
import struct
from object51 import Object
from reuse105 import assemble
from splice114d import link

def _area(fast):
    # (p0-p2) × (p1-p3). Quatre lectures de sommets, deux MULS.
    # Les différences de coordonnées tiennent sur 14 bits signés.
    lines = ["    move.w #672,d4", "    moveq #0,d5"] if fast else []
    for k in range(4):
        x, y = (0, 1) if k % 2 == 0 else (2, 3)
        lines.append("    move.w (a4)+,d7")
        if k < 2:
            lines += [f"    move.w 0(a3,d7.w),d{x}", f"    move.w 2(a3,d7.w),d{y}"]
            source = f"d{y}"
        else:
            lines += [f"    sub.w 0(a3,d7.w),d{x}", "    move.w 2(a3,d7.w),d6",
                      f"    sub.w d6,d{y}"]
            source = "d6"
        if fast:
            lines += [f"    cmp.w d4,{source}", f"    bge.s min{k}",
                      f"    move.w {source},d4", f"min{k}:",
                      f"    cmp.w d5,{source}", f"    ble.s max{k}",
                      f"    move.w {source},d5", f"max{k}:"]
    lines += ["    muls.w d3,d0", "    muls.w d2,d1", "    sub.l d1,d0"]
    return "\n".join(lines)


def source(faces, fast, *, fine=False):
    """Générer les deux densités à partir de la table complète des faces."""
    if len(faces) != 60:
        raise ValueError('taille faces')
    for row in struct.iter_unpack('>5H', faces):
        if row[-1] != row[0] or len(set(row)) != 4 or any(x>28 or x%4 for x in row):
            raise ValueError('indices')
    text = Path(__file__).with_suffix('.s').read_text()
    table = '    dc.w ' + ','.join(map(str, struct.unpack('>30H', faces)))
    shift = 3 if fine else 4
    half = 1 << (shift - 1)
    width, height = 1280 >> shift, 672 >> shift
    stack = 28 + height * 4
    vertical = """    tst.w d4
    bne.s oblique
    move.w d2,d0
    addq.w #@BIAS@,d0
    asr.w #@SHIFT@,d0
vertical:
    bsr.w bound
    dbra d6,vertical
    bra.w nextedge
oblique:"""
    clear = """    addq.w #@BIAS@,d4
    asr.w #@SHIFT@,d4
    bpl.s start_ok
    moveq #0,d4
start_ok:
    addq.w #@BIAS@,d5
    asr.w #@SHIFT@,d5
    cmpi.w #@HEIGHT@,d5
    ble.s end_ok
    move.w #@HEIGHT@,d5
end_ok:
    sub.w d4,d5
    ble.w advance
    subq.w #1,d5
    move.w d5,d7
    move.w d5,-18(a6)
    move.w d4,-20(a6)
    lsl.w #2,d4
    lea -@STACK@(a6),a0
    adda.w d4,a0"""
    start = """    move.w -20(a6),d0
    lea -@STACK@(a6),a0
    lsl.w #2,d0
    adda.w d0,a0
    mulu.w #40,d0
    movea.l -8(a6),a1
    adda.w d0,a1
    move.w -18(a6),d7"""
    if not fast:
        clear = f"    lea -@STACK@(a6),a0\n    moveq #{height-1},d7"
        start = f"    lea -@STACK@(a6),a0\n    movea.l -8(a6),a1\n    moveq #{height-1},d7"
    if fine:
        start += "\n    lea tail(pc),a3"
    fill = """    lea (a1,d0.w),a2
    neg.w d1
    add.w d1,d1
    jmp (a3,d1.w)
    rept 160
    move.b d5,(a2)+
    endr
tail:""" if fine else """    subq.w #1,d1
    add.w d0,d0
    lea (a1,d0.w),a2
fill:
    move.w d5,(a2)+
    dbra d1,fill"""
    edge = Path(__file__).with_name('edge114p.s').read_text()
    if not fast:
        edge = edge[:edge.index('    cmpi.w #4,d6')] + '    bra.s walk\n' + edge[edge.index('wide:'):]
    ink = "    tst.w (a1)\n    beq.w reject\n    cmpi.w #14,(a1)" if fine else "    cmpi.b #14,1(a1)"
    for key, block in dict(AREA=_area(fast), INK=ink, CLEAR=clear, START=start, FILL=fill,
                           FACES=table, VERTICAL=vertical if fast else '', EDGE=edge).items():
        if text.count('@'+key+'@') != 1:
            raise ValueError(key)
        text = text.replace('@'+key+'@', block)
    for key, value in dict(STACK=stack, HEIGHT=height, WIDTH=width, SHIFT=shift,
                           HALF=half, BIAS=half-1, SCALE=shift-2, MAX_DY=32767 >> shift,
                           EMPTY=f'${width:04x}0000').items():
        text = text.replace('@'+key+'@', str(value))
    if '@' in text:
        raise ValueError('paramètre de grille manquant')
    return text


def lower(d, faces, fast):
    return assemble(d, 'solid_fast' if fast else 'solid_base', source(faces, fast))

def section(obj,name):
    i=obj.names.index('.ir68.'+name)
    if any(s[1] in (4,9)and s[7]==i for s in obj.sh):raise ValueError('relocalisation')
    return bytes(obj.contents(i))

def body(mode):
    dx="""    move.w $102808.l,d4
    cmpi.w #48,d4
    blo.s up
    neg.w d4
    addi.w #96,d4
up:
    subi.w #24,d4
    muls.w #6,d4
"""
    if mode=='before':
        return dx+"""    lea $102840.l,a6
    move.w d4,22(a6)
    clr.w 24(a6)
    lea $12000.l,a5
    jmp $7000.l
"""
    s="""    lea $100000.l,a0
    moveq #21,d1
    move.l #$00010001,d0
    bsr.w clear
    moveq #19,d1
    move.l #$00020002,d0
    bsr.w clear
    lea -128(sp),sp
    movea.l sp,a6
"""
    spin=mode in ('spin','plain')
    for i in range(3):
        if spin:
            s+=f"""    lea {0x10000+48*i}.l,a0
    movea.l a6,a1
    lea {0x11200+i*24}.l,a5
    move.w $102808.l,d7
    add.w d7,d7
    addi.w #{10+i*8},d7
    bsr.w pose
    movea.l a6,a0
    lea 12(a5),a1
    moveq #0,d4
"""
        else:
            s+=dx.replace('up','up'+str(i))+f"""    lea {0x11400+108*i}.l,a0
    lea 96(a0),a1
"""
        s+="""    moveq #0,d5
    moveq #0,d6
    lea $100000.l,a2
    lea 96(a6),a3
    jsr $7800.l
    tst.l d0
    bne.w invalid
"""
    s+="""    lea 128(sp),sp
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
"""
    if spin:s+='pose:\n'+Path(__file__).with_name('pose114n.s').read_text()
    return s

def build(d):
    obj=Object((d/'solid.o').read_bytes())
    faces=section(obj,'faces')
    fast=lower(d,faces,True)
    base=lower(d,faces,False)
    params=section(obj,'instances')
    if len(params)!=72:raise ValueError('instances')
    # Un rayon conservateur borne toute rotation Q14 et les arrondis.
    last=32768
    for h,x,y,z,amp,phase,*inks in struct.iter_unpack('>12h',params):
        reach=(h*1733+999)//1000+4
        if not (1<=h<8192 and 0<=phase<96 and max(inks)<15 and min(inks)>=0 and
                64<=z-reach and z+reach<last and abs(x)+abs(amp)+reach<=32767 and abs(y)+reach<=32767):
            raise ValueError('volumes ou ordre de profondeur')
        last=z-reach
    old=Path('tmp/bench114i/draw.s').read_text().replace('org $9800','org $7000').replace('jmp $9020.l','jmp $5800.l')
    legacy=assemble(d,'strips',old)
    system=Path('tmp/bench111/depth.s').read_text()
    head=system.split('draw111:')[0]+'draw111:\n'
    end='    dcb.b $5800-*,0\nencode111:'+system.split('encode111:')[1]
    result={}
    for mode in ('before','after','spin','plain'):
        code=assemble(d,mode,head+body(mode)+end)
        items=[(0x5000,code,0x7000,False),(0x14000,(d/'pal.bin').read_bytes(),0x14210,False)]
        if mode=='before':
            items.extend([(0x7d00,Path("tmp/bench114i/rect.bin").read_bytes(),0x8000,False),(0x7000,legacy,0x7800,False),(0x12000,(d/'legacy.bin').read_bytes(),0x14000,False)])
        else:
            items.extend([(0x7800,base if mode=='plain' else fast,0x8000,False)])
            if mode=='after':items.append((0x11400,(d/'fixed.bin').read_bytes(),0x12000,False))
            else:items.extend([(0x10000,(d/'local.bin').read_bytes(),0x11000,False),(0x11000,(d/'wave.bin').read_bytes(),0x11200,False),(0x11200,params,0x11400,False)])
        p=bytearray(Path('tmp/bench95/program.bin').read_bytes()[:4096]).ljust(1048576,bytes(1))
        p[0x4a6:0x4ac]=bytes.fromhex('4ef900005000')
        p[0x26c:0x272]=bytes.fromhex('4ef900005010')
        link(p,items)
        (d/(mode+'.p1')).write_bytes(p)
        result[mode]=sum(len(a[1]) for a in items)
    return dict(kernel=len(fast),base=len(base),projection_embedded=True,legacy=len(legacy),linked=result)
