"""Choix par profil des transferts de la liste de sprites et du cockpit."""
from layers55 import update_sprites,update_zoom,update_fix
import ctypes as C

def select(rows,library):
    if not rows or any(len(row)!=3 or any(v<0 or v>0xffffffff for v in row)for row in rows):
        raise ValueError('Trois mesures appariées sont nécessaires par trame')
    samples=(C.c_uint32*(3*len(rows)))(*(v for row in rows for v in row))
    library.choose56.argtypes=[C.c_void_p,C.c_size_t]
    library.choose56.restype=C.c_int
    i=library.choose56(samples,len(rows))
    if not 0<=i<=2:raise ValueError('Profil invalide')
    return dict(index=i,totals=[sum(col)for col in zip(*rows)],peak=[max(col)for col in zip(*rows)])

def quiet(s):
    # La traduction nulle conserve les indicateurs des objets précédents.
    # Le test groupé doit suivre la vérification de l'effectif et de la forme.
    a="""    or.w d0,$10a024.l
    or.w d1,$10a022.l
"""
    b="""    move.w d0,d2
    or.w d1,d2
    beq.w .done
"""
    before="""    lea $108100.l,a0
    move.w #1,4(a2)
    tst.w $10a022.l"""
    after="""    move.w #1,4(a2)
    tst.l $10a022.l
    beq.w .return55
    lea $108100.l,a0
    tst.w $10a022.l"""
    if s.count(a+b)!=1 or s.count(before)!=1:raise ValueError('Pilote de sprites incompatible')
    return s.replace(a+b,b+a).replace(before,after)

def generate(s,sprite,cockpit):
    if sprite not in (0,1,2) or cockpit not in (0,1,2):raise ValueError('Plan inconnu')
    if cockpit:s=update_fix(update_zoom(s))
    if sprite:s=update_sprites(s)
    if sprite==2:s=quiet(s)
    return s

