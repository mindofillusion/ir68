"""Génération d'écritures FIX. A4 = table de pointeurs, D0.W = index en octets.
Les variantes de séquence consomment un état précédent connu. La variante live
accepte deux cartes quelconques du même dictionnaire (A0 nouvelle, A3 ancienne).
"""
import ctypes as C,struct
U=C.c_uint16
Map=U*1280
def words(*v):return struct.pack('>'+str(len(v))+'H',*v)
ports="""    lea $3c0000.l,a2
    lea 2(a2),a1
"""
table=ports+"""    movea.l (a4,d0.w),a0
"""
stream=table+"""    move.w (a0)+,4(a2)
    move.w (a0)+,d3
    bmi.s done
more:
    move.w (a0)+,(a2)
    move.w (a0)+,d1
copy:
    move.w (a0)+,(a1)
    dbra d1,copy
    dbra d3,more
done:
    move.w #1,4(a2)
    rts
"""
direct=table+"""    jmp (a0)
"""
live=ports+"""    move.w #1,4(a2)
    move.w #$7000,d2
    move.w #1279,d0
next:
    move.w (a0)+,d1
    cmp.w (a3)+,d1
    beq.s skip
    move.w d2,(a2)
    nop
    move.w d1,(a1)
skip:
    addq.w #1,d2
    dbra d0,next
    rts
"""
# Tampon fixe alloué par l'appelant. Au pire, 1280 triplets d'un mot.
def groups(lib,old,new,step,gap):
    if not isinstance(old,Map)or not isinstance(new,Map)or step not in (1,32)or not 0<=gap<=65535:
        raise ValueError('Carte FIX')
    dest=(U*3840)()
    lib.runs59.restype=C.c_size_t
    lib.runs59.argtypes=[C.c_void_p,C.c_void_p,U,U,C.c_void_p]
    n=lib.runs59(old,new,step,gap,dest)
    rows=[]
    i=0
    while i<n:
        a,k=dest[i:i+2]
        if not k or i+2+k>n or not 0x7000<=a<=a+(k-1)*step<0x7500:raise ValueError('Plage FIX')
        rows.append((a,dest[i+2:i+2+k]))
        i+=k+2
    return rows
def encode(step,rows,kind):
    if kind=='stream':
        return words(step,(len(rows)-1)&65535)+b''.join(words(a,len(v)-1,*v)for a,v in rows)
    if kind!='direct':raise ValueError(kind)
    # MOVE.W #pas,4(A2). NOP après chaque série, car DATA -> ADDR exige 16 cycles.
    code=bytearray(words(0x357c,step,4))
    for a,v in rows:
        code+=words(0x34bc,a)
        for k in v:code+=words(0x32bc,k)
        code+=words(0x4e71)
    if step==32:code+=words(0x357c,1,4)
    code+=words(0x4e75)
    return bytes(code)
def select(lib,profiles,caps):
    """Filtrer les ressources puis choisir la séquence complète de coût minimal."""
    if not profiles:return None
    n=len(profiles[0]['timings'])
    if not n or any(len(p['timings'])!=n for p in profiles):raise ValueError('Profils non appariés')
    def array(items,width):
        data=[]
        for row in items:
            if len(row)!=width or any(type(v)!=int or not 0<=v<2**32 for v in row):raise ValueError('Budget vidéo')
            data.extend(row)
        return (C.c_uint32*len(data))(*data)
    frames=array((v for p in profiles for v in p['timings']),3)
    sizes=array(((p['rom'],p['ram'],p['graphics']) for p in profiles),3)
    lib.choose59.argtypes=[C.c_void_p,C.c_size_t,C.c_size_t,C.c_void_p,C.c_void_p]
    lib.choose59.restype=C.c_int
    i=lib.choose59(frames,len(profiles),n,sizes,array([caps],6))
    if i==-2:raise OverflowError('Cumul vidéo')
    return None if i==-1 else profiles[i]['name']

# Deux mots en parallèle. Le compteur DBNE donne directement l'adresse VRAM.
pair=ports+"""    move.w #1,4(a2)
    move.w #639,d0
check:
    cmpm.l (a0)+,(a3)+
    dbne d0,check
    beq.s done
    move.w #$74fe,d2
    sub.w d0,d2
    sub.w d0,d2
    move.w d2,(a2)
    move.w -4(a0),(a1)
    move.w -2(a0),(a1)
    dbra d0,check
done:
    rts
"""

def region(cells):
    """Seules ces cellules FIX peuvent changer. Leurs valeurs restent dynamiques."""
    if sorted(set(cells))!=cells or not cells or cells[0]<0 or cells[-1]>=1280:raise ValueError('Zone FIX')
    s=ports+'    move.w #1,4(a2)\n'
    for i in cells:
        s+=f"""    move.w {2*i}(a0),d1
    cmp.w {2*i}(a3),d1
    beq.s skip{i}
    move.w #{0x7000+i},(a2)
    nop
    move.w d1,(a1)
skip{i}:
"""
    return s+'    rts\n'

