"""Paramètres et sélection du compactage des rectangles opaques en cartouche."""
import struct,hashlib


def atlas(obj):
    indices=[i for i,n in enumerate(obj.names) if n=='.ir68.cover']
    if not indices:return None
    if len(indices)!=1:raise ValueError('Plusieurs atlas')
    i=indices[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[i]
    if (ty,size,align)!=(1,4,2) or flags&5 or not flags&2 or any(s[1]in(4,9)and s[7]==i for s in obj.sh):
        raise ValueError('Section .ir68.cover invalide')
    magic,first=struct.unpack('>HH',obj.contents(i))
    if magic not in (0x6901,0x7001,0x7101,0x7201,0x7202,0x7301) or not (291 if magic!=0x6901 else 1)<=first<=8064:raise ValueError('Profil atlas invalide')
    return first


def bank():
    data=bytearray()
    for color in (4,1,2,3):
        for width in range(1,17):
            for height in (16,8):
                tile=bytearray(128)
                for x in range(width):
                    for plane,offset in enumerate((0,2,1,3)):
                        if color&(1<<plane):
                            for y in range(height):
                                tile[64*(x<8)+4*y+offset]|=1<<(x%8)
                data.extend(tile)
    return bytes(data)


def insert(raw,first):
    if not 1<=first<=8064 or len(raw)!=1048576:raise ValueError('Dimensions C1')
    start=first*128
    data=bank()
    end=start+len(data)
    if any(raw[start:end]) and raw[start:end]!=data:raise ValueError('Atlas C1 occupé')
    return raw[:start]+data+raw[end:],dict(first=first,tiles=128,bytes=len(data),
        sha256=hashlib.sha256(data).hexdigest(),source_sha256=hashlib.sha256(raw).hexdigest())


def choose(base,cap,partial=False,supervisor=False,stacked=False):
    wall="""    move.w #166,d6
    subq.l #8,a0
checkwall:
    addi.l #40,d3
    cmp.l -(a0),d3
    bne.w done
    cmp.l -(a0),d2
    bne.w done
    dbra d6,checkwall
"""
    line="""    divu.w #40,d1
    swap d1
    tst.w d1
    bne.w done
"""
    extension=entry=fallback=check=metadata=reset=''
    if partial:
        from cover70 import prefix,scan,decode_line
        if supervisor:
            from driver71 import scan
        wall=scan()
        line=decode_line()
        extension=prefix(cap,stacked)
        entry="""    cmpi.w #$7002,d1
    bne.s legacy70
    moveq #-3,d0
    bra.s strict69
legacy70:
"""
        fallback="""    cmpi.l #-3,d0
    beq.s build69
"""
    if stacked:
        import stacked72
        reset=stacked72.reset()
        metadata=stacked72.count()
        if not supervisor:
            entry=stacked72.header()+entry
            check=stacked72.bounds()
            wall=stacked72.scan()
            fallback="""    cmpi.l #-4,d0
    bne.s other72
    moveq #-1,d0
    rts
other72:
"""+fallback
    # A0 fin des segments, A1 sortie vidéo. Liste provisoire à $109800.
    # Le test porte sur un rectangle final couvrant tous les segments précédents.
    asm=f"""    tst.w $1097fc.l
    beq.w ordinary69
    movem.l d2-d7/a2,-(sp)
    moveq #-1,d0
    move.w $1097fc.l,d1
    clr.w $1097fc.l
{entry}    cmpi.w #$6901,d1
    beq.s strict69
    cmpi.w #$6902,d1
    bne.w done
    moveq #-2,d0
strict69:
    movea.l $1097f8.l,a0
{check}    cmpa.l #$10a000,a0
    bhi.w done
    cmpa.l #$109d40,a0
    blo.w done
alignment72:
    move.l a0,d1
    andi.w #7,d1
    bne.w done
    move.l -8(a0),d2
    move.l -4(a0),d3
    cmpi.w #$2000,d3
    bne.w done
    cmpi.l #$40000,d2
    bhs.w done
    cmpi.w #319,d2
    bhi.w done
    move.l d3,d4
    swap d4
    lsr.w #1,d4
    bcs.w done
    beq.w done
    cmpi.w #{min(320,(cap if stacked else cap//11)*16)},d4
    bhi.w done
    move.w d4,d5
    add.w d2,d5
    cmpi.w #320,d5
    bhi.w done
{wall}{extension}prefix:
    cmpa.l #$109800,a0
    beq.w emit
    subq.l #8,a0
    cmpi.w #3,(a0)
    bhi.w done
    moveq #0,d1
    move.w 6(a0),d1
    subi.w #$2000,d1
    cmpi.w #6680,d1
    bhi.w done
{line}    move.w 2(a0),d6
    cmp.w d2,d6
    blo.w done
    cmpi.w #319,d6
    bhi.w done
    move.w 4(a0),d7
    lsr.w #1,d7
    bcs.w done
    bne.s nonzero
    moveq #1,d7
nonzero:
    add.w d7,d6
    cmp.w d5,d6
    bhi.w done
    bra.w prefix
emit:
    movea.l $108000.l,a2
    lea 256(a2),a1
panel70:
{metadata}    move.w d2,d6
    lsl.w #7,d6
    swap d2
    lsl.w #5,d2
    addi.w #{base-2},d2
column:
    moveq #16,d7
    cmp.w d7,d4
    bhs.s wide
    move.w d4,d7
wide:
    move.w d7,d3
    add.w d3,d3
    add.w d2,d3
"""
    for y in ([0] if stacked else range(0,168,16)):
        if y==160:asm+='    addq.w #1,d3\n'
        asm+=f"""    move.w #{((488-y)<<7)|(11 if stacked else 1)},2048(a1)
    move.w d6,3072(a1)
    move.w d3,(a1)+
"""
    return asm+f"""    addi.w #2048,d6
    sub.w d7,d4
    bne.w column
    move.l a1,$100000.l
    move.l a1,d0
    sub.l a2,d0
    subi.w #256,d0
    move.w d0,48(a2)
    moveq #4,d0
done:
    movem.l (sp)+,d2-d7/a2
{fallback}    cmpi.l #-2,d0
    beq.s build69
    rts
build69:
"""+ordinary(cap)+reset

def ordinary(cap):
    # Émission bornée dans la seule banque libre. Une liste partielle
    # n'est jamais publiée. La voie standard conserve le contrôle par ligne.
    return f"""    movem.l d2-d7/a2-a3,-(sp)
    moveq #-1,d0
    movea.l $1097f8.l,a3
    cmpa.l #$109800,a3
    blo.w stop69
    cmpa.l #$10a000,a3
    bhi.w stop69
    move.l a3,d1
    andi.w #7,d1
    bne.w stop69
    movea.l $108000.l,a2
    lea 256(a2),a1
    lea $109800.l,a0
    move.w #{cap},d7
row69:
    cmpa.l a3,a0
    beq.w accept69
    move.w (a0)+,d2
    cmpi.w #3,d2
    bhi.w stop69
    subq.w #1,d2
    andi.w #3,d2
    lsl.w #4,d2
    move.w (a0)+,d3
    cmpi.w #319,d3
    bhi.w stop69
    move.w (a0)+,d4
    lsr.w #1,d4
    bcs.w stop69
    bne.s size69
    moveq #1,d4
size69:
    move.w d3,d6
    add.w d4,d6
    cmpi.w #320,d6
    bhi.w stop69
    lsl.w #7,d3
    moveq #0,d5
    move.w (a0)+,d5
    subi.w #$2000,d5
    cmpi.w #6680,d5
    bhi.w stop69
    divu.w #40,d5
    swap d5
    tst.w d5
    bne.w stop69
    swap d5
    cmp.w $100014.l,d5
    bhs.s below69
    subi.w #15,d5
    addi.w #226,d2
below69:
    neg.w d5
    addi.w #488,d5
    lsl.w #7,d5
    addq.w #1,d5
fragment69:
    subq.w #1,d7
    bcs.s stop69
    moveq #16,d6
    cmp.w d6,d4
    bhs.s width69
    move.w d4,d6
width69:
    sub.w d6,d4
    add.w d2,d6
    move.w d5,2048(a1)
    move.w d3,3072(a1)
    move.w d6,(a1)+
    addi.w #2048,d3
    tst.w d4
    bne.s fragment69
    bra.w row69
stop69:
    movem.l (sp)+,d2-d7/a2-a3
    rts
accept69:
    move.l a1,$100000.l
    movem.l (sp)+,d2-d7/a2-a3
ordinary69:
"""

