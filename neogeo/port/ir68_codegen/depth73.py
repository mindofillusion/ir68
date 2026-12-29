"""Conserver les trois listes du premier plan puis les placer après le fond."""

def enabled(obj):
    return '.ir68.cover' in obj.names and obj.contents(obj.names.index('.ir68.cover'))[:2]==b'\x73\x01'

def extend(cap,extra,body,selector):
    if not 1<=cap<=76 or not extra:raise ValueError('Profil multicouche hors capacité')
    extra+='    bra.w keep73\n    bra.w merge73\n'
    body=body.replace('enter71:\n','enter71:\n    clr.l $1097c4.l\n')
    selector="""    cmpi.w #$7301,$1097fc.l
    beq.w merge73
    tst.l $1097c4.l
    bne.w reject73
front73:
"""+selector
    body+=f"""keep73:
    cmpi.w #$7002,$1097fc.l
    bne.w bad73
    move usp,a0
    move.l a0,$1097f8.l
    movem.l d2-d7/a2-a6,-(sp)
    bsr.w front73
    movem.l (sp)+,d2-d7/a2-a6
    cmpi.l #4,d0
    bne.w bad73
    movea.l $108000.l,a0
    moveq #0,d0
    move.w 48(a0),d0
    lsr.w #1,d0
    beq.w bad73
    move.w d0,d1
    subq.w #1,d1
    lea 256(a0),a0
    lea 256(a0),a1
    move.l a0,$100000.l
store73:
    move.w 2048(a0),2048(a1)
    move.w 3072(a0),3072(a1)
    move.w (a0)+,(a1)+
    dbra d1,store73
    move.l $1097f8.l,$1097c4.l
    move.w #$7301,$1097fc.l
    neg.w d0
    addi.w #{cap+1},d0
    rts
bad73:
    move.w #$ffff,$1097fc.l
    moveq #0,d0
    rts
reject73:
    clr.l $1097c4.l
    clr.w $1097fc.l
    moveq #-1,d0
    rts
merge73:
    cmpi.w #$7301,$1097fc.l
    bne.s reject73
    move.l $1097c4.l,d0
    beq.s reject73
    cmp.l $1097f8.l,d0
    bne.s reject73
    movea.l $108000.l,a0
    movea.l $100000.l,a1
    move.l a1,d1
    sub.l a0,d1
    subi.l #256,d1
    cmpi.l #{2*cap},d1
    bhi.s reject73
    btst #0,d1
    bne.s reject73
    moveq #0,d0
    move.w 48(a0),d0
    beq.s reject73
    add.l d0,d1
    cmpi.l #{2*cap},d1
    bhi.s reject73
    lsr.w #1,d0
    bcs.s reject73
    cmp.w 56(a0),d0
    blo.s reject73
    tst.w 56(a0)
    beq.s reject73
    move.w d1,48(a0)
    lea 512(a0),a0
    subq.w #1,d0
append73:
    move.w 2048(a0),2048(a1)
    move.w 3072(a0),3072(a1)
    move.w (a0)+,(a1)+
    dbra d0,append73
    move.l a1,$100000.l
    clr.l $1097c4.l
    clr.w $1097fc.l
    moveq #5,d0
    rts
"""
    return extra,body,selector


def verify(raw,base,linked):
    if linked!={'keep':base+32,'merge':base+36}:raise ValueError('Table multicouche')
    targets=set()
    for key,pc in linked.items():
        dest=pc+2+int.from_bytes(raw[pc+2:pc+4],'big',signed=True)
        if raw[pc:pc+2]!=b'\x60\x00' or dest%2 or not base+40<=dest<len(raw) or dest in targets:
            raise ValueError('Branchement multicouche')
        signature=bytes.fromhex('0c797002001097fc' if key=='keep' else '0c797301001097fc')
        if raw[dest:dest+8]!=signature:raise ValueError('Branchement vers une autre routine')
        if key=='merge':
            select=base+6+int.from_bytes(raw[base+6:base+8],'big',signed=True)
            branch=select+10
            if (raw[base+4:base+6]!=bytes.fromhex('6000') or raw[select:branch]!=signature+bytes.fromhex('6700')
                or branch+int.from_bytes(raw[branch:branch+2],'big',signed=True)!=dest):
                raise ValueError('Routage de la fusion')
        targets.add(dest)
    op=b'\x23\xfc'+linked['keep'].to_bytes(4,'big')+b'\x00\x10\x97\xc0'
    if raw[:4096].count(op)!=1:raise ValueError('Initialisation multicouche')

