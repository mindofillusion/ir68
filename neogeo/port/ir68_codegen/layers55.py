"""Génération différentielle du pilote Neo Geo. Les zones de RAM appartiennent au pilote."""
import re
def update_zoom(s):
    # Le dernier cadre a-t-il exécuté le même pilote de cockpit ?
    # La vue du globe écrit elle-même le premier groupe. Invalider le cache au retour.
    s=s.replace('init_video:\n','init_video:\n    clr.w $10a000.l\n')
    s=s.replace('present:\n','present:\n    move.w $10a000.l,d5\n    clr.w $10a000.l\n')
    s=s.replace('cockpit:\n','cockpit:\n    move.w #2,$10a000.l\n')
    s=s.replace('    jsr planet48.l','    clr.w $10a000.l\n    jsr planet48.l')
    pat=r'    move.w #(\d+),\(a2\)\n    move.w \(a0\)\+,d0\n    rept (\d+)\n    move.w d0,\(a1\)\n    endr'
    i=s.index('.ordinary48:')
    j=s.index('.radar:',i)
    count=0
    def emit(m):
        nonlocal count
        dst,n=map(int,m.groups())
        assert 0x8000<=dst and dst+n<=0x8200 and 8<=n<=24
        addr=0x10a002+count*2
        count+=1
        return f"""    move.w (a0)+,d0
    tst.w d5
    beq.s .write{dst}
    cmp.w ${addr:x}.l,d0
    beq.s .skip{dst}
.write{dst}:
    move.w d0,${addr:x}.l
    move.w #{dst},(a2)
    rept {n}
    move.w d0,(a1)
    endr
.skip{dst}:"""
    s=s[:i]+re.sub(pat,emit,s[i:j])+s[j:]
    assert count==5
    return s

def update_fix(s):
    # $102092=1 uniquement dans landing::orbit. Le seul champ variable
    # à libellé constant est le numéro du modèle sur trois positions.
    i=s.index('    move.w #32,4(a2)',s.index('.radar:',s.index('cockpit:')))
    j=s.index('    tst.w $102090.l',i)
    return s[:i]+"""    tst.w $102092.l
    beq.w .full55
    move.w #1,$10a000.l
    cmpi.w #1,d5
    bne.s .remember55
    move.w $102106.l,d0
    cmp.w $10a00c.l,d0
    bne.s .remember55
    move.l $102138.l,d0
    cmp.l $10a00e.l,d0
    bne.s .number55
    move.w $10213c.l,d0
    cmp.w $10a012.l,d0
    beq.w .done55
.number55:
    lea $102138.l,a0
    move.w #32,4(a2)
    move.w #29571,(a2)
    move.l (a0),$10a00e.l
    move.w 4(a0),$10a012.l
    rept 3
    move.w (a0)+,(a1)
    endr
    move.w #1,4(a2)
    bra.w .done55
.remember55:
    move.w $102106.l,$10a00c.l
    move.l $102138.l,$10a00e.l
    move.w $10213c.l,$10a012.l
.full55:
"""+s[i:j]+'.done55:\n'+s[j:]

def update_sprites(s):
    # Un bit non nul par tableau suffit. La translation XY est partagée
    # par tous les points de la coque, et l'escorte peut changer séparément.
    s=s.replace('render46:\n','render46:\n    clr.l $10a020.l\n    clr.w $10a024.l\n')
    i=s.index('render46:')
    j=s.index('flush46:',i)
    code=s[i:j].replace('.translate:\n','.translate:\n    or.w d0,$10a024.l\n    or.w d1,$10a022.l\n')
    code=code.replace('.rebuild:\n','.rebuild:\n    move.w #-1,$10a020.l\n')
    s=s[:i]+code+s[j:]
    i=s.index('.clear54:',s.index('flush46:'))
    j=s.index('.off:',i)
    block=s[i:j]
    a=block.index('    move.w d0,d2')
    b=block.index('    move.w #1,4(a2)')
    c=block.index('    adda.w d0,a0',b)
    tile=block[a:b]
    y=block[b:c].split('\n',1)[1]
    x=block[c:].split('    rts')[0]
    # Les positions Y doivent aussi être resynchronisées si l'effectif change.
    start=block[:a]+"""    tst.w $10a020.l
    bne.s .tiles55
    cmp.w d3,d0
    bne.s .tiles55
    lea $108100.l,a0
    move.w #1,4(a2)
    tst.w $10a022.l
    bne.w .ywrite55
    lea $108200.l,a0
    tst.w $10a024.l
    bne.w .xwrite55
    rts
.tiles55:
"""
    y=y.replace('    adda.w d1,a0','.ywrite55:\n    adda.w d1,a0')
    tail="""
    tst.w $10a020.l
    bne.s .xwrite55
    cmp.w d3,d0
    bne.s .xwrite55
    tst.w $10a024.l
    beq.w .return55
.xwrite55:
"""
    s=s[:i]+start+tile+'    move.w #1,4(a2)\n'+y+tail+x+'.return55:\n    rts\n'+s[j:]
    s=s.replace('    move.w $108328.l,d1','    move.w $108328.l,d1\n    move.w d1,d3')
    s=s.replace('    clr.w $108328.l','    clr.w $108328.l\n    move.w #-1,$10a020.l')
    return s
def install(s):
    return update_sprites(update_fix(update_zoom(s)))

