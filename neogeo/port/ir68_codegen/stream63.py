"""Backend MC68000 des listes de bandes. Contrat ELF émis par ir68_3d::stream."""
import struct,subprocess,os,json
import anchor62 as a
import schedule61
def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n=='.ir68.stream']
    if not indices:return None
    if len(indices)!=1:raise ValueError("Plusieurs sections .ir68.stream")
    i=indices[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[i]
    if (ty,size,align)!=(1,8,2) or flags&5 or not flags&2 or any(s[1]in(4,9)and s[7]==i for s in obj.sh):
        raise ValueError("Section .ir68.stream invalide")
    magic,cap,sky,buffers=struct.unpack('>4H',obj.contents(i))
    if magic!=0x6301 or not 1<=cap<=361 or sky!=20 or buffers not in (1,2):
        raise ValueError("Profil vidéo IR68 63 invalide")
    return cap,buffers

def spatial(cap):
    # L'octet haut de SCB3, masqué par FE, indexe des mots par groupes de quatre lignes.
    # Une fenêtre de 16 lignes touche au plus cinq groupes. Si le test échoue,
    # une seconde passe à la ligne près évite les faux refus.
    def hist(fine):
        tag='fine' if fine else 'coarse'
        width=16 if fine else 5
        # top physique 9..223, code Y = 512-top soit 289..503.
        lo,hi=(289,503)if fine else(72,125)
        routine=f"""    lea $108100.l,a1
    lea {lo*2}(a1),a2
    moveq #0,d2
"""
        routine+=('    move.l d2,(a2)+\n'*((hi-lo+2)//2))
        routine+=f"""    lea 2304(a6),a0
    move.w 48(a6),d1
    move.w d1,d5
    lsl.w #2,d1
    add.w d5,d1
    neg.w d1
    move.w #254,d3
    lea filled{tag}(pc),a2
    jmp (a2,d1.w)
"""
        if fine:
            body="""    move.w (a0)+,d2
    lsr.w #6,d2
    addq.w #1,(a1,d2.w)
    nop
"""
        else:
            body="""    move.b (a0),d2
    addq.l #2,a0
    and.w d3,d2
    addq.w #1,(a1,d2.w)
"""
        routine+=body*cap
        routine+=f"""filled{tag}:
    lea {lo*2}(a1),a0
    movea.l a0,a1
    moveq #0,d1
    moveq #76,d3
"""
        routine+='    add.w (a0)+,d1\n'*(width-1)
        routine+=f"""    move.w #{hi-lo+1-width},d2
test{tag}:
    add.w (a0)+,d1
    cmp.w d3,d1
    bhi.s excess{tag}
    sub.w (a1)+,d1
    dbra d2,test{tag}
    moveq #{3 if fine else 2},d0
    rts
excess{tag}:
"""
        return routine
    return hist(False)+hist(True)+"    moveq #-1,d0\n    rts\n"

def select(cap):
    s=f"""    movea.l $108000.l,a6
    move.l $100000.l,d1
    sub.l a6,d1
    subi.l #256,d1
    cmpi.l #{2*cap},d1
    bhi.s bad63
    btst #0,d1
    bne.s bad63
    move.w d1,48(a6)
    cmpi.w #152,d1
    bhi.s more63
    moveq #0,d0
    rts
bad63:
    moveq #-1,d0
    rts
more63:
"""
    if cap<=76:return s+'    bra.s bad63\n'
    if cap>152:s+='    cmpi.w #304,d1\n    bhi.w space63\n'
    code=a.decide()
    code=code[code.index('    lea $100100.l,a0'):]
    code=code.replace('    lea $100100.l,a0','    moveq #0,d0\n    move.w $100014.l,d0\n    lea 256(a6),a0')
    code=code.replace('    move.w $100002.l,d1\n    subi.w #256,d1','    move.w 48(a6),d1')
    # SUB positionne X quand la tuile dépasse 64. ADDX additionne cette
    # retenue sans branchement. Le pas de six octets reste identique.
    start=code.index('    cmp.w (a0)+,d4')
    end=code.index('countend62:')
    code=code[:start].replace('moveq #64,d4','moveq #0,d3')+('    moveq #64,d4\n    sub.w (a0)+,d4\n    addx.w d3,d2\n'*152)+code[end:]
    code=code.replace('lea $100900.l,a0','lea 2304(a6),a0')
    code=code.replace('    rts\nreduce62:', '    bra.w good62\nreduce62:').replace('good62:\n    rts','good62:\n    moveq #1,d0\n    rts')
    return s+code+('space63:\n'+spatial(cap) if cap>152 else '')

def writer(cap):
    src=schedule61.writer().replace('#76,d4',f'#{cap},d4')
    for op in ('    move.w (a0)+,(a1)\n','    move.w d1,(a1)\n    nop\n'):
        src=src.replace(op*381,op*cap)
    src=src.replace('    move.w $100002.l,d0\n    subi.w #256,d0','    move.w 48(a6),d0')
    src=src.replace('    move.l #$100100,$100000.l\n','')
    for offset in (256,2304,3328):
        src=src.replace(f'lea {0x100000+offset}.l,a0',f'lea {offset}(a6),a0')
    return src

def generate(cap,buffers,first=None,partial=False,supervisor=False,stacked=False,layers=False):
    # Le verrou de publication couvre le test du tampon en attente et STOP.
    # L'interruption ne lit jamais la liste en construction.
    init="""    move.l #$100000,$108000.l
    clr.l $108004.l
    clr.l $108008.l
    clr.l $100004.l
    move.l #$100100,$100000.l
"""+a.boot()
    publish="""    bsr.w wait63
    move.l $108000.l,d1
    move.l d1,$108004.l
"""
    if buffers==2:publish+='    eori.l #$4000,d1\n    move.l d1,$108000.l\n'
    publish+="""    addi.l #256,d1
    move.l d1,$100000.l
    move.w #$2000,sr
"""+('    bra.w flush63\n'if buffers==1 else'    rts\n')
    publish+="""flush63:
    bsr.w wait63
    move.w #$2000,sr
    rts
wait63:
    move.w #$2700,sr
    tst.l $108004.l
    beq.s free63
    stop #$2000
    bra.s wait63
free63:
    rts
"""
    tail=''
    if stacked:
        if first is None or not partial:raise ValueError('Empilement sans profil')
        from stacked72 import writer as column_writer
        tail=column_writer()
    irq=f"""    move.w #4,$3c000c.l
    tst.l $108004.l
    beq.w exit63
    movem.l d0-d6/a0-a2/a4-a6,-(sp)
    movea.l $108004.l,a6
    bsr.w send63
{tail}    lea $3c0000.l,a2
    lea 2(a2),a1
    lea 4352(a6),a0
    moveq #5,d2
hud63:
    move.w (a0)+,(a2)
    move.w (a0)+,(a1)
    dbra d2,hud63
    move.l 52(a6),$108008.l
    clr.l $108004.l
    movem.l (sp)+,d0-d6/a0-a2/a4-a6
exit63:
    rte
"""
    extra=body=''
    if supervisor:
        if first is None or not partial:raise ValueError('Capture sans profil')
        from driver71 import entries,driver
        extra=entries()
        body=driver()
    selector=select(cap)
    if first is not None:
        from cover69 import choose
        selector=choose(first,cap,partial,supervisor,stacked)+selector
        init='    clr.w $1097fc.l\n'+init
    if layers:
        from depth73 import extend
        if not stacked:raise ValueError('Hauteur manquante')
        extra,body,selector=extend(cap,extra,body,selector)
    return ''.join(f'    bra.w {k}63\n'for k in ('init','choose','publish','flush','irq')) +extra+'init63:\n'+init+'choose63:\n'+selector+'publish63:\n'+publish+'irq63:\n'+irq+'send63:\n'+writer(cap)+body
def compile_stream(obj,dest):
    config=profile(obj)
    if not config:return
    cap,buffers=config
    from cover69 import atlas
    first=atlas(obj)
    from cover70 import partial
    from driver71 import enabled
    from stacked72 import stacked
    import depth73
    asm=generate(cap,buffers,first,partial(obj),enabled(obj),stacked(obj),depth73.enabled(obj))
    import pressure75
    asm=pressure75.extend(asm,cap,pressure75.profile(obj,cap))
    path=dest.with_suffix('.stream.s')
    path.write_text(asm)
    out=dest.with_suffix('.stream.bin')
    subprocess.run([os.environ.get('IR68_VASM','./vasmm68k_mot'),'-quiet','-m68000','-Fbin','-o',out,path],check=True)
    data=out.read_bytes()
    if any(data[i:i+2]!=b'\x60\x00' for i in range(0,40 if depth73.enabled(obj) else 32 if enabled(obj) else 20,4)):raise ValueError('Table des entrées vidéo')
    info=dict(capacity=cap,buffers=buffers,bytes=len(data),routes=['direct']+(['split']if cap>76 else[])+(['buckets','exact']if cap>152 else[]))
    if first is not None:info.update(atlas=first,cover_route=4)
    dest.with_suffix('.stream.json').write_text(json.dumps(info,indent=2)+'\n')

