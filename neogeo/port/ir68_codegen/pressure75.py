"""Réduction vérifiée de listes directes par paires candidates."""
import hashlib,struct
NAME='.ir68.pressure'
SYMBOL='IR68_PAIRS'
def need(ok,msg):
    if not ok:raise ValueError('Paires '+msg)
def profile(obj,cap):
    ix=[i for i,n in enumerate(obj.names)if n==NAME]
    named=[v for syms in obj.syms.values()for v in syms if v[0]==SYMBOL]
    if not ix:
        need(not named,'symbole sans section')
        return
    import depth73
    need(depth73.enabled(obj),'profil multicouche requis')
    need(len(ix)==1,'section répétée')
    idx=ix[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[idx]
    need((ty,flags,align)==(1,2,2) and size>=42,'attributs')
    need(len(named)==1 and named[0][1:5]==(idx,0,size,1),'symbole')
    need(not any(s[1]in(4,9)and s[7]==idx for s in obj.sh),'relocation de données')
    data=bytes(obj.contents(idx))
    need(len(data)==size,'longueur')
    magic,work,n,check=struct.unpack_from('>4H',data)
    need(magic==0x7501 and 1<=cap<=work<=76,'en-tête')
    need(n<=255 and size==42+2*n,'dimensions')
    offsets=data[8:41]
    need(offsets[0]==data[41]==0 and offsets[-1]==n,'index')
    pairs=list(struct.iter_unpack('BB',data[42:]))
    for a,b in zip(offsets,offsets[1:]):
        need(a<=b,'index')
        need(all(i<j<work for i,j in pairs[a:b]),'ordre')
        need(pairs[a:b]==sorted(set(pairs[a:b])),'doublon ou tri')
    need((work+n+sum(i*x for i,x in enumerate(data[8:],1)))&65535==check,'somme')
    from elf68 import link
    image,layout=link(bytes(obj.raw))
    address=layout['symboles'][SYMBOL]
    need(4096<=address and address%2==0 and address+size<=layout['initial'],'placement')
    need(image[address-4096:address-4096+size]==data,'contenu')
    return address,work,n,data

def verify(obj,cap,raw,cart,base):
    cfg=profile(obj,cap)
    if not cfg:return None
    addr,work,n,data=cfg
    end=addr+len(data)
    need(raw[addr:end]==data,'contenu P1')
    stream=raw[base:]
    op=bytes.fromhex('43f9')+(addr+8).to_bytes(4,'big')
    need(stream.count(op)==1,'adresse MC68000')
    pos=base+stream.index(op)
    for a,b in ((addr,end),(pos,pos+6)):
        pair=cart[4096+a:4096+b]
        need(pair[::2]==raw[a+1:b:2] and pair[1::2]==raw[a:b:2],'entrelacement')
    return dict(address=addr,bytes=len(data),pairs=n,work=work,limit=cap,load=pos,sha256=hashlib.sha256(data).hexdigest())

def extend(asm,cap,config):
    if config is None:return asm
    address,work,count,_=config
    need(asm.count('front73:')==1,'profil')
    asm=asm.replace('front73:',"""    cmpi.w #$7501,$1097fc.l
    beq.w direct75
front73:""")
    return asm+f"""direct75:
    clr.w $1097fc.l
    cmpi.l #$109800,$1097f8.l
    bne.w invalid75
    movea.l $108000.l,a0
    lea 256(a0),a0
    move.l $100000.l,d0
    sub.l a0,d0
    cmpi.l #{2*work},d0
    bhi.w invalid75
    btst #0,d0
    bne.w invalid75
    move.l $1097e8.l,d1
    cmpi.l #255,d1
    bhi.w invalid75
    cmpi.w #{2*cap},d0
    bls.s success75
    movem.l d2-d7/a2-a6,-(sp)
    lsr.w #3,d1
    lea ${address+8:x}.l,a1
    moveq #0,d2
    move.b (a1,d1.w),d2
    move.b 1(a1,d1.w),d1
    sub.w d2,d1
    bcs.s invalidpop75
    add.w d2,d2
    lea 34(a1,d2.w),a1
    bsr.w reduce75
    movem.l (sp)+,d2-d7/a2-a6
    tst.l d0
    bmi.s invalid75
success75:
    movea.l $108000.l,a0
    move.w d0,48(a0)
    clr.w 56(a0)
    lea 256(a0),a0
    adda.w d0,a0
    move.l a0,$100000.l
    moveq #0,d0
    rts
invalidpop75:
    movem.l (sp)+,d2-d7/a2-a6
invalid75:
    moveq #-1,d0
    rts
reduce75:
    movea.l a0,a2
    lea (a0,d0.w),a5
    move.w d0,d7
    subi.w #{2*cap},d7
    ble.w good75
    subq.w #1,d1
    bcs.w bad75
    movea.l a0,a6
hint75:
    moveq #0,d2
    move.b (a1)+,d2
    moveq #0,d3
    move.b (a1)+,d3
    add.w d2,d2
    add.w d3,d3
    cmp.w d0,d3
    bhs.w next75
    cmp.w d2,d3
    bls.w next75
    lea (a6,d2.w),a3
    cmpa.l a0,a3
    blo.w next75
    lea (a6,d3.w),a4
    move.w 2048(a3),d4
    cmp.w 2048(a4),d4
    bne.w next75
    move.w d4,d5
    andi.w #127,d5
    cmpi.w #1,d5
    bne.w next75
    move.w (a3),d5
    move.w (a4),d6
    cmpi.w #53889,d4
    blo.s lower75
    subi.w #226,d5
    subi.w #226,d6
lower75:
    subq.w #1,d5
    cmpi.w #64,d5
    bhs.w next75
    subq.w #1,d6
    cmpi.w #64,d6
    bhs.w next75
    move.w 3072(a3),d4
    move.w 3072(a4),d3
    move.w d4,d2
    or.w d3,d2
    andi.w #127,d2
    bne.w next75
    sub.w d3,d4
    bcs.w next75
    andi.w #15,d5
    andi.w #15,d6
    move.w d6,d2
    lsl.w #7,d2
    add.w d3,d2
    bcs.w next75
    cmpi.w #40832,d2
    bhi.w next75
    sub.w d5,d6
    bcs.w next75
    lsl.w #7,d6
    cmp.w d4,d6
    blo.w next75
    cmpa.l a0,a2
    bne.s span75
    movea.l a3,a0
    movea.l a3,a2
    bra.s skip75
span75:
    cmpa.l a3,a0
    beq.s skip75
    move.w 2048(a0),2048(a2)
    move.w 3072(a0),3072(a2)
    move.w (a0)+,(a2)+
    bra.s span75
skip75:
    addq.l #2,a0
    subq.w #2,d7
    beq.s tail75
next75:
    dbra d1,hint75
bad75:
    moveq #-1,d0
    rts
tail75:
    cmpa.l a5,a0
    beq.s done75
    move.w 2048(a0),2048(a2)
    move.w 3072(a0),3072(a2)
    move.w (a0)+,(a2)+
    bra.s tail75
done75:
    move.w #{2*cap},d0
good75:
    rts
"""


def guard(assembly):
    """Limiter le diagnostic aux motifs de rechargement relevés sur MC68000."""
    import re
    count=None
    for line in assembly.splitlines():
        op=line.strip().split(None,1)
        if not op:continue
        code=op[0].lower()
        if code=='movem.l':continue
        if count and (code in ('bcs','bcc','bhi','bls','blo','bhs') or
                      (count>=1 and code in ('beq','bne') and reload)):
            raise ValueError('Paires indicateurs écrasés avant '+code)
        if count is not None and code in ('move.b','move.w','move.l') and re.search(r',\s*%d[0-7]$',line):
            count+=1
        else:
            reload=code in ('cmpi.l','cmpi.w','cmpi.b','sub.l','sub.w','sub.b')
            count=0 if reload else None

