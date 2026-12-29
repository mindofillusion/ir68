"""Blocs MC68000 pour entrer et sortir du plan FIX. La décision dépend
du nombre courant de sprites et de la comparaison exacte des trois listes SCB."""
import struct
import lazy60code as lazy
from fix59 import words
BASE61=0xb0000
def key(raw):
    return (((len(raw)*16)^(raw[0][2]>>7))+raw[0][0])&2047
def pack(raw):
    return words(*(q[k]for k in range(3)for q in raw))
def catalog(records):
    directory=[0]*2048
    data=bytearray()
    for raw,(merged,tiles)in sorted(records.items()):
        bucket=key(raw)
        addr=BASE61+8192+len(data)
        # 12 octets d'en-tête, trois séries de mots, puis solution(s).
        src=pack(raw)
        rep=pack(merged)if merged is not None else b''
        pointer=addr+12+len(src)+len(rep)if tiles else 0
        data+=struct.pack('>IIHH',directory[bucket],pointer,len(src)//3,len(rep)//3 if rep else 65535)
        data+=src+rep
        if tiles:
            data+=words(len(tiles)-1,*(v for t in tiles for v in t))
        directory[bucket]=addr
    if len(data)>0x40000:raise ValueError('Capacité du banc')
    return struct.pack('>2048I',*directory)+data
def dispatch(compact=False):
    code="""    move.w $100002.l,d0
    subi.w #256,d0
    move.w $100008.l,d1
    move.w $10000a.l,d3
    cmp.w d3,d0
    bhi.s overload61
    clr.l $100010.l
    moveq #0,d0
    rts
overload61:
    cmp.w d3,d1
    bhi.w reject61
    sub.w d1,d3
    move.w d0,d2
    sub.w d1,d2
    ble.w reject61
    lea $100100.l,a2
    adda.w d1,a2
    move.w d2,d6
    lsl.w #3,d6
    move.w 3072(a2),d7
    lsr.w #7,d7
    eor.w d7,d6
    add.w (a2),d6
    andi.w #2047,d6
    lsl.w #2,d6
    lea $b0000.l,a3
    movea.l (a3,d6.w),a3
    move.w d2,d5
    lsr.w #2,d5
    subq.w #1,d5
probe61:
    move.l a3,d7
    beq.w reject61
    cmp.w 8(a3),d2
    bne.w collision61
    lea 12(a3),a0
"""
    for j,off in enumerate((0,2048,3072)):
        code+=f"""    lea {off}(a2),a1
    btst #1,d2
    beq.s pairs{j}
    cmpm.w (a1)+,(a0)+
    bne.w collision61
pairs{j}:
    move.w d5,d6
    bmi.s endpairs{j}
again{j}:
    cmpm.l (a1)+,(a0)+
    dbne d6,again{j}
    bne.w collision61
endpairs{j}:
"""
    if compact:
        return code+fix_tail()
    code+="""    move.w 10(a3),d4
    cmp.w d3,d4
    bhi.s tofix61
    add.w d4,d1
    lsr.w #1,d4
    subq.w #1,d4
"""
    for j,off in enumerate((0,2048,3072)):
        code+=f"""    lea {off}(a2),a1
    move.w d4,d6
copy{j}:
    move.w (a0)+,(a1)+
    dbra d6,copy{j}
"""
    return code+"""    clr.l $100010.l
    moveq #1,d0
    bra.s commit61
tofix61:
"""+fix_tail()
def fix_tail():
    return """    move.l 4(a3),d7
    beq.s reject61
    move.l d7,$100010.l
    moveq #2,d0
commit61:
    addi.w #256,d1
    move.w d1,$100002.l
    rts
collision61:
    movea.l (a3),a3
    bra.w probe61
reject61:
    moveq #-1,d0
    rts
"""
def writer():
    # 1 à 20 sont occupés par les étoiles. Les objets commencent à la colonne 21.
    src=lazy.emit(False)
    for old,new in [(65,1345),(32769,32789),(64,1344),(33793,33813),(33281,33301)]:
        src=src.replace(f'#{old},(a2)',f'#{new},(a2)').replace(f'#{old},d5',f'#{new},d5').replace(f'#{old},d2',f'#{new},d2')
    assert all(v in src for v in ['#1345,d5','#32789,d2','#1344,(a2)','#33813,(a2)','#33301,(a2)'])
    return src.replace('#381,d4','#76,d4')
def overlay():
    return """    lea $3c0000.l,a2
    lea 2(a2),a1
    move.l $10000c.l,d1
    beq.s fresh61
    movea.l d1,a0
    move.w (a0)+,d2
    moveq #0,d3
erase61:
    move.w (a0)+,(a2)
    addq.l #2,a0
    move.w d3,(a1)
    dbra d2,erase61
fresh61:
    move.l $100010.l,d1
    move.l d1,$10000c.l
    beq.s hud61
    movea.l d1,a0
    move.w (a0)+,d2
paint61:
    move.w (a0)+,(a2)
    move.w (a0)+,(a1)
    dbra d2,paint61
hud61:
    lea $101100.l,a0
    moveq #5,d2
gauge61:
    move.w (a0)+,(a2)
    move.w (a0)+,(a1)
    dbra d2,gauge61
    rts
"""
def startup(static):
    code=lazy.start().replace('    rts','    clr.l $10000c.l\n    lea $3c0000.l,a2\n    lea 2(a2),a1')
    for addr,seq in static:
        code+=f'    move.w #{addr},(a2)\n'
        code+=''.join(f'    move.w #{v},(a1)\n'for v in seq)
        code+='    nop\n'
    return code+'    rts\n'
def amihud(panels):
    code='    lea $90000.l,a0\n    lea $101100.l,a1\n'
    for x,y in panels:
        for p in range(4):
            for j in range(8):code+=f'    move.w (a1)+,{p*8000+40*(y+j)+x//8}(a0)\n'
    return code+'    rts\n'

