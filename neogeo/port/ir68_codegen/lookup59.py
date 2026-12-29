"""Compiler une zone FIX de tuiles connues. A6 écran planaire, A5 index,
A4 descripteurs, A3 carte destination, D4 adresse du tampon temporaire (32 octets).
Le contrôle d'égalité des 32 octets est obligatoire même en cas d'index unique.
"""
from fix59 import words
def slot(raw):
    a=0
    for v in raw:a=(((a<<1)|(a>>15))&65535)^v
    return a&1023
def compile_map(maps):
    # La région est l'ensemble des cellules pouvant varier. Le reste est réservé au fond.
    active=sorted({i for m in maps for i,v in enumerate(m)if v})
    if not active or not all(3<=i%32<=27 for i in active):raise ValueError('Zone')
    layout=b''.join(words(i//32+(i%32-3)*320,2*i)for i in active)
    return active,layout
def tile(frame,cell):
    start=cell//32+(cell%32-3)*320
    return bytes(frame[start+k*8000+40*y]for k in range(4)for y in range(8))
def dictionary(maps,frames,active):
    groups=[{}for _ in range(1024)]
    for m,f in zip(maps,frames,strict=True):
        for i in active:
            v=tile(f,i)
            assert bool(m[i])==any(v)
            if m[i]:assert groups[slot(v)].setdefault(v,m[i])==m[i]
    offsets=[]
    data=bytearray()
    for g in groups:
        offsets.append(2048+len(data))
        for raw,idx in sorted(g.items()):data+=words(idx)+raw
        data+=words(65535)
    if 2048+len(data)>65536:raise OverflowError('Dictionnaire local')
    return words(*offsets)+data
def source():
    code="""loop:
    movea.w (a4)+,a0
    adda.l a6,a0
    movea.l d4,a2
    moveq #0,d1
    moveq #0,d6
"""
    for k in range(4):
        for y in range(8):
            code+=f"""    move.b {k*8000+y*40}(a0),d0
    move.b d0,(a2)+
    rol.w #1,d1
    eor.b d0,d1
    or.b d0,d6
"""
    return code+"""    moveq #0,d5
    tst.b d6
    beq.s commit59
    andi.w #1023,d1
    add.w d1,d1
    moveq #0,d2
    move.w (a5,d1.w),d2
    movea.l a5,a1
    adda.l d2,a1
try:
    move.w (a1)+,d5
    bmi.s miss
    movea.l d4,a2
    lea 32(a1),a0
    moveq #7,d2
same:
    cmpm.l (a2)+,(a1)+
    dbne d2,same
    beq.s commit59
    movea.l a0,a1
    bra.s try
commit59:
    move.w (a4)+,d3
    move.w d5,(a3,d3.w)
    dbra d7,loop
    moveq #0,d0
    rts
miss:
    moveq #-1,d0
    rts
"""

def doubles(maps,frames,active,fold=False):
    """Deux tuiles adjacentes par lecture alignée, maximum 4 indices couleur.
    Toute valeur non nulle sur les deux plans hauts provoque un refus en cours d'exécution."""
    cells=sorted({i-32*((i//32)&1) for i in active})
    desc=b''.join(words(i//32+(i%32-3)*320,2*i)for i in cells)
    groups=[{}for _ in range(1024)]
    for m,f in zip(maps,frames,strict=True):
        for i in cells:
            left,right=tile(f,i),tile(f,i+32)
            if any(left[16:]+right[16:]):raise ValueError('Plus de quatre couleurs')
            raw=bytes(b for pair in zip(left[:16],right[:16]) for b in pair)
            key=slot(int.from_bytes(raw[j:j+2],'big')for j in range(0,32,2))
            if fold:
                h=0
                for j in range(0,32,2):h=(((h<<1)|(h>>15))&65535)^int.from_bytes(raw[j:j+2],'big')
                key=(h^(h>>6))&1023
            v=(m[i],m[i+32])
            if any(raw):assert groups[key].setdefault(raw,v)==v
            else:assert v==(0,0)
    offs=[]
    data=bytearray()
    for g in groups:
        offs.append(2048+len(data))
        for raw,(a,b)in sorted(g.items()):data+=words(a,b)+raw
        data+=words(65535)
    if 2048+len(data)>65536:raise OverflowError('Dictionnaire de paires')
    return cells,desc,words(*offs)+data
def double_code(early=False,fold=False):
    # Deux plans hauts vérifiés, deux plans bas lus en mots. Les deux identifiants
    # de la paire restent séparés de 32 mots dans la carte FIX.
    code="""loop:
    movea.w (a4)+,a0
    adda.l a6,a0
    movea.l d4,a2
    moveq #0,d1
    moveq #0,d6
"""
    for k in (2,3):
        for y in range(8):
            code+=f"    or.w {k*8000+y*40}(a0),d6\n"
    code+="    bne.w miss\n"
    if early:
        code+="    moveq #0,d5\n"
        for k in range(2):
            for y in range(8):code+=f"    or.w {k*8000+y*40}(a0),d6\n"
        code+="    beq.w commit59\n"
    for k in range(2):
        for y in range(8):
            code+=f"""    move.w {k*8000+y*40}(a0),d0
    move.w d0,(a2)+
    rol.w #1,d1
    eor.w d0,d1
"""
            if not early:code+="    or.w d0,d6\n"
    if not early:
        code+="    moveq #0,d5\n    tst.w d6\n    beq.s commit59\n"
    if fold:code+="    move.w d1,d0\n    lsr.w #6,d0\n    eor.w d0,d1\n"
    return code+"""    andi.w #1023,d1
    add.w d1,d1
    moveq #0,d2
    move.w (a5,d1.w),d2
    movea.l a5,a1
    adda.l d2,a1
try:
    move.w (a1)+,d5
    bmi.s miss
    move.w (a1)+,d6
    movea.l d4,a2
    lea 32(a1),a0
    moveq #7,d2
same:
    cmpm.l (a2)+,(a1)+
    dbne d2,same
    beq.s commit59
    movea.l a0,a1
    bra.s try
commit59:
    move.w (a4)+,d3
    move.w d5,(a3,d3.w)
    move.w d6,64(a3,d3.w)
    dbra d7,loop
    moveq #0,d0
    rts
miss:
    moveq #-1,d0
    rts
"""

