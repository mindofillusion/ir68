"""Spécialisation optionnelle pilotée par .ir68.pairs du SDK."""
import struct

def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n=='.ir68.pairs']
    if not indices:return None
    if len(indices)!=1:raise ValueError('Plusieurs profils')
    raw=bytes(obj.contents(indices[0]))
    if len(raw)!=28:raise ValueError('Taille de profil')
    if any(t[1] in (4,9) and t[7]==indices[0]for t in obj.sh):raise ValueError('Profil relogeable')
    version,slots,address,cam,layout,xy,z,token,offset,stride=struct.unpack('>HHIIIIHHHH',raw)
    if version!=1 or slots!=2048 or address%2 or not 0x1000<=address<=0x100000-13056:
        raise ValueError('ABI ou adresse invalide')
    if not token or max(offset,stride)>255:raise ValueError('Clé de table invalide')
    return address,cam,layout,xy,z,token,offset,stride

def emit(plan,expand=False):
    address,cam,layout,xy,z,token,offset,stride=plan
    checks=''.join(f'    cmpi.l #${value:x},${0x109780+i*4:x}.l\n    bne.w replan94\n'for i,value in enumerate((cam,layout,xy)))
    checks+=f'    cmpi.w #{z},$10978c.l\n    bne.w replan94\n'
    s=f"""    move.l $1097e8.l,d0
    cmpi.l #255,d0
    bhi.w error94
    move.l $108000.l,d1
    cmpi.l #$100000,d1
    beq.s bank94
    cmpi.l #$104000,d1
    bne.w error94
bank94:
    addi.l #256,d1
    cmp.l $100000.l,d1
    bne.w error94
{checks}    cmpi.w #{token},$10978e.l
    bne.w draw94
    movea.l d1,a0
    move.w 6(sp),d1
    lsr.w #8,d1
    not.w d1
    or.w 6(sp),d1
    andi.w #3,d1
    cmpi.w #3,d1
    bne.w error94
    movem.l d2-d6/a2-a6,-(sp)
    move.w 46(sp),d3
    move.w d0,d2
    add.w d0,d2
    add.w d0,d2
    addi.w #{offset},d2
    moveq #0,d4
    moveq #0,d5
    lea ${address:x}.l,a2
    lea 512(a2),a3
    lea 768(a2),a4
    lea 4864(a2),a5
"""
    for i in range(5 if expand else 1):
        bit=i if expand else 0
        s+=f"""layer94_{i}:
    btst #{bit},d3
    bne.w next94_{i}
    moveq #0,d0
    move.b d2,d0
    add.w d0,d0
"""
        if expand:
            if i:s+=f'    addi.w #{512*i},d0\n'
        else:s+='    add.w d5,d0\n'
        if not expand or i>=2:
            s+=f"""    btst #{8+bit},d3
    beq.s high94_{i}
    addi.w #1536,d0
"""
        s+=f"""high94_{i}:
    move.w (a4,d0.w),d1
    move.w d1,d6
    andi.w #15,d6
    beq.s next94_{i}
    add.w d6,d4
    cmpi.w #64,d4
    bhi.w abort94
    adda.w d6,a0
    adda.w d6,a0
    movea.l a0,a6
    lsr.w #4,d1
    add.w d1,d1
    lea 2(a5,d1.w),a1
    subq.w #1,d6
word94_{i}:
    move.w -(a1),d0
    bpl.s copy94_{i}
    add.w d0,d0
    lea (a5,d0.w),a1
    move.w (a1),d0
copy94_{i}:
    moveq #0,d1
    move.b d0,d1
    add.w d1,d1
    move.w (a2,d1.w),-(a6)
    move.w 2(a2,d1.w),2048(a6)
    lsr.w #8,d0
    add.w d0,d0
    move.w (a3,d0.w),3072(a6)
    dbra d6,word94_{i}
next94_{i}:
"""
        if not expand or i<4:s+=f'    addi.b #{stride},d2\n'
    if not expand:
        s+='''    lsr.w #1,d3
    addi.w #512,d5
    cmpi.w #2560,d5
    bne.w layer94_0
'''
    return s+'''    move.l a0,$100000.l
    move.l d4,d0
    movem.l (sp)+,d2-d6/a2-a6
    rts
abort94:
    movem.l (sp)+,d2-d6/a2-a6
error94:
    moveq #-1,d0
    rts
draw94:
    move.l #$10000,d0
    move.w 6(sp),d0
    rts
replan94:
    move.l #$20000,d0
    rts
'''
