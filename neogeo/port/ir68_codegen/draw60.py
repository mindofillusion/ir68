"""Segments opaques. A3 référence la ligne, D4.W = x, D5.W = 2*longueur."""
def sprite(c,shrink):
    # Le numéro d'indice 4 représente le fond opaque, l'indice zéro reste transparent.
    assert 0<=c<4
    idx=c or 4
    sizes=','.join(str((max(1,i)*256-1) if shrink else ((idx-1)*16+max(1,i))) for i in range(17))
    def write(last):
        a=[]
        if shrink:
            a+=['move.w #'+str(idx)+',(a2)','move.w '+('sizes(pc,d5.w)' if last else '#4095')+',1024(a2)']
        else:a+=['move.w '+('sizes(pc,d5.w)' if last else '#'+str(idx*16))+',(a2)']
        a+=['move.w (a3),2048(a2)','move.w d6,3072(a2)','addq.l #2,a2']
        return ''.join('    '+s+'\n'for s in a)
    return """    movea.l $100000.l,a2
    move.w d4,d6
    lsl.w #7,d6
more:
    cmpi.w #32,d5
    bls.s last
"""+write(False)+"""    addi.w #2048,d6
    subi.w #32,d5
    bra.s more
last:
"""+write(True)+"""    move.l a2,$100000.l
    rts
sizes:
    dc.w """+sizes+'\n'

def writer(shrink):
    # Inscrire les quatre séries, puis couper les sprites de la vue précédente.
    code="""    lea $3c0000.l,a2
    lea 2(a2),a1
    move.w $100002.l,d0
    subi.w #256,d0
    lsr.w #1,d0
    move.w $100004.l,d3
    move.w d0,$100004.l
    move.l #$100100,$100000.l
    sub.w d0,d3
    subq.w #1,d0
    bmi.w cleanup
    move.w #64,4(a2)
"""
    for j in ([0,1,3,2]if shrink else [0,3,2]):
        addr=[64,0x8001,0x8201,0x8401][j]
        code+=f"""    move.w #{addr},(a2)
    lea {0x100100+j*1024}.l,a0
    move.w d0,d2
again{j}:
    move.w (a0)+,(a1)
    dbra d2,again{j}
"""
        if j==0:code+='    move.w #1,4(a2)\n'
    # Après la série SCB3 l'adresse pointe déjà sur la première colonne à masquer.
    return code+"""cleanup:
    subq.w #1,d3
    bmi.s finished
    tst.w d0
    bpl.s erase
    move.w #33281,(a2)
erase:
    moveq #0,d1
hide:
    move.w d1,(a1)
    dbra d3,hide
finished:
    rts
"""
def pairs(c):
    # Dans un bloc 16x8, les huit mots du plan 0 précèdent ceux du plan 1.
    assert 0<=c<4
    lines=[]
    def op(*args):lines.extend('    '+x for x in args)
    def edge(off):
        if c!=3:op('move.w d6,d1','not.w d1')
        for p in (0,1):
            addr=off+p*16
            op(('or.w d6,' if c&(1<<p)else'and.w d1,')+(f'{addr}(a3)'if addr else '(a3)'))
    op('movea.l (a3),a3','move.w d4,d6','andi.w #-16,d6','add.w d6,d6','adda.w d6,a3',
       'moveq #15,d6','and.w d4,d6','add.w d6,d6','tst.w d5','beq.s dot60',
       'add.w d6,d5','cmpi.w #32,d5','bhi.s split60','lsl.w #4,d5','add.w d6,d5','move.w 32(a1,d5.w),d6')
    lines+=['write60:'];edge(0);op('rts')
    lines+=['dot60:'];op('move.w -32(a1,d6.w),d6','bra.s write60')
    lines+=['split60:'];op('move.w 32(a1,d6.w),d6');edge(0)
    lines+=['next60:'];op('lea 32(a3),a3','subi.w #32,d5','cmpi.w #32,d5','bls.s final60')
    for p in (0,1):op('move.w #'+('-1' if c&(1<<p)else '0')+f',{16*p}(a3)')
    op('bra.s next60')
    lines+=['final60:'];op('move.w (a1,d5.w),d6','bra.s write60')
    return '\n'.join(lines)+'\n'

def burst(shrink):
    # Le déplacement signé sélectionne la fin d'une suite de 381 écritures.
    src=writer(shrink).replace("    move.w #64,4(a2)","""    lea stop60(pc),a5
    move.w d0,d6
    addq.w #1,d6
    add.w d6,d6
    neg.w d6
    move.w #64,4(a2)""")
    for j in (0,1,2,3):
        src=src.replace(f"""    move.w d0,d2
again{j}:
    move.w (a0)+,(a1)
    dbra d2,again{j}""","    jsr (a5,d6.w)")
    return src+'    move.w (a0)+,(a1)\n'*381+'stop60:\n    rts\n'
def init(shrink):
    # À l'entrée les colonnes appartiennent au moteur et sont masquées.
    src="""    lea $3c0000.l,a2
    lea 2(a2),a1
    move.l #$100100,$100000.l
    clr.w $100004.l
    move.w #64,4(a2)
    move.w #65,(a2)
    move.w #380,d0
    moveq #0,d1
attr60:
    move.w d1,(a1)
    dbra d0,attr60
    move.w #1,4(a2)
"""
    if not shrink:src+="""    move.w #32769,(a2)
    move.w #380,d0
    move.w #4095,d1
scale60:
    move.w d1,(a1)
    dbra d0,scale60
"""
    return src+'    rts\n'

