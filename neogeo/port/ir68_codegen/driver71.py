"""Option de capture réservée aux applications entièrement en mode superviseur."""

def entries():
    # Table relogeable. Les cinq premières entrées du flux restent intactes.
    return ''.join(f'    bra.w {label}71\n'for label in ('push','enter','leave'))

def driver():
    # ABI C. Deux mots longs passés sur la pile du superviseur.
    # Les mots du segment ont déjà été contrôlés par Segment::new.
    return """push71:
    move usp,a0
    cmpa.l #$10a000,a0
    bhs.s overflow71
    move.l 4(sp),(a0)+
    move.l 8(sp),(a0)+
    move a0,usp
    moveq #1,d0
    rts
overflow71:
    move.w #$ffff,$1097fc.l
    moveq #0,d0
    rts
enter71:
    move usp,a0
    move.l a0,$1097ec.l
    lea $109800.l,a0
    move a0,usp
    move.w #$7002,$1097fc.l
    rts
leave71:
    move usp,a0
    move.l a0,$1097f8.l
    movea.l $1097ec.l,a0
    move a0,usp
    rts
"""

def capture(color):
    # Émission directe pour les producteurs spécialisés du backend.
    # Le curseur est toujours dans [0x109800,0x10a000], aligné sur 8.
    if color not in range(4):raise ValueError('Couleur de capture')
    return f"""    move usp,a2
    move.w a2,d6
    cmpi.w #$a000,d6
    bhs.s full
    move.w #{color},(a2)+
    move.w d4,(a2)+
    move.w d5,(a2)+
    move.w a3,(a2)+
    move a2,usp
    rts
full:
    move.w #$ffff,$1097fc.l
    rts"""

def enabled(obj):
    if '.ir68.cover' not in obj.names:return False
    return obj.contents(obj.names.index('.ir68.cover'))[:2] in (b'\x71\x01',b'\x72\x02',b'\x73\x01')


def scan():
    # 167 lignes après la ligne initiale, par blocs de quatre.
    step="""    cmp.l (a0)+,d2
    bne.s miss70
    cmp.l (a0)+,d3
    bne.s miss70
    sub.l d7,d3
"""
    return """    lea -1344(a0),a0
    movea.l a0,a1
    addi.w #6680,d3
    moveq #40,d7
    moveq #40,d6
scan70:
"""+step*4+"""    dbra d6,scan70
"""+step*3+"""    bra.s valid70
miss70:
    bra.w done
valid70:
    movea.l a1,a0
"""



def addresses(base):
    return {key:base+20+4*i for i,key in enumerate(('push','enter','leave'))}


def verify(raw,base,linked):
    """Recouper la table, la constante de démarrage et les deux appels."""
    table=addresses(base)
    if linked!=table:raise ValueError('Table USP invalide')
    startup=raw[:4096]
    for key,pc in table.items():
        delta=int.from_bytes(raw[pc+2:pc+4],'big',signed=True)
        dst=pc+2+delta
        if raw[pc:pc+2]!=b'\x60\x00' or dst%2 or not base+32<=dst<len(raw):
            raise ValueError('Saut USP invalide')
        addr=pc.to_bytes(4,'big')
        op=(b'\x23\xfc'+addr+b'\x00\x10\x97\xd0' if key=='push' else b'\x4e\xb9'+addr)
        if startup.count(op)!=1:raise ValueError('Liaison USP absente '+key)
    enter=startup.index(b'\x4e\xb9'+table['enter'].to_bytes(4,'big'))
    leave=startup.index(b'\x4e\xb9'+table['leave'].to_bytes(4,'big'))
    if leave-enter!=12 or startup[enter+6:enter+8]!=b'\x4e\xb9':
        raise ValueError('Encadrement USP invalide')

