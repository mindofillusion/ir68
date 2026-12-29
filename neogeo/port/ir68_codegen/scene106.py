"""Préparation de maillages triangulés et édition de liens pour le SDK scène."""
from object51 import Object
from reuse105 import assemble
import struct
from collections import defaultdict

def camera106(elf,folder,fast=True):
    from pathlib import Path
    obj=Object(elf)
    if obj.names.count('.ir68.scene')!=1: raise ValueError('Profil de scène absent')
    index=obj.names.index('.ir68.scene')
    if any(t[1] in (4,9) and t[7]==index for t in obj.sh):raise ValueError('Profil relogeable')
    if bytes(obj.contents(index))!=struct.pack('>8H',106,14,64,160,100,256,512,8):
        raise ValueError('Profil de scène incompatible')
    s=Path(__file__).with_suffix('.s').read_text()
    relative=[]
    for i in range(3):
        relative.append(f"""    move.w (a0)+,d{i}
    ext.l d{i}
    move.w {2*i}(a3),d4
    ext.l d4
    sub.l d4,d{i}
    move.l d{i},d4
    addi.l #16383,d4
    cmpi.l #32766,d4
    bhi.w domain106""")
    transform="""    move.w (a2)+,d3
    muls.w d0,d3
    move.w (a2)+,d4
    muls.w d1,d4
    add.l d4,d3
    move.w (a2)+,d4
    muls.w d2,d4
    add.l d4,d3
    asr.l #8,d3
    asr.l #6,d3
    move.l d3,d4
    addi.l #16383,d4
    cmpi.l #32766,d4
    bhi.w domain106
    move.w d3,(a1)+"""
    interp=[]
    for i in (0,2,4):
        interp.append(f"""    move.w {i}(a2),d0
    sub.w {i}(a0),d0
    muls.w d2,d0
    bpl.s pos{i}
    neg.l d0
    divu.w d3,d0
    neg.w d0
    bra.s sum{i}
pos{i}:
    divu.w d3,d0
sum{i}:
    add.w {i}(a0),d0
    move.w d0,{i}(a1)""")
    s=s.replace('@relative','\n'.join(relative)).replace('@transform','\n'.join([transform]*3)).replace('@interpolate','\n'.join(interp))
    if fast:
        # Six octets par sommet. Pour 256 sommets au plus, la multiplication
        # par six est exacte sur un mot et ne nécessite pas de MULU.
        stride = """    add.w d4,d4
    move.w d4,d0
    add.w d4,d4
    add.w d0,d4"""
        s=s.replace('    lea 6(a3),a2\n    moveq #8,d5',f"""    move.w d7,d4
{stride}
    lea (a1,d4.w),a4
    lea 6(a3),a2
    moveq #8,d5""")
        s=s.replace('    dbra d7,next106',"""    moveq #0,d4
    cmpi.w #64,d3
    bge.s zsafe
    moveq #1,d4
zsafe:
    move.w d3,d5
    neg.w d5
    cmp.w -6(a1),d5
    ble.s leftok
    ori.b #2,d4
leftok:
    cmp.w -6(a1),d3
    bge.s rightok
    ori.b #4,d4
rightok:
    cmp.w -4(a1),d5
    ble.s topok
    ori.b #8,d4
topok:
    cmp.w -4(a1),d3
    bge.s bottomok
    ori.b #16,d4
bottomok:
    move.b d4,(a4)+
    dbra d7,next106""")
        s=s.replace('    move.w d5,96(sp)',f"""    move.w d5,d4
{stride}
    move.w d4,100(sp)
    move.w d5,96(sp)""")
        # Lire la base des masques une fois par triangle. L'intersection
        # des cinq bits est nulle sur tous les triangles non rejetés.
        s=s.replace('    moveq #2,d6',"""    moveq #31,d7
    moveq #0,d5
    move.w 100(sp),d4
    moveq #2,d6""")
        s=s.replace('    bhs.w index106',"""    bhs.w index106
    add.w d0,d4
    move.b (a5,d4.w),d3
    sub.w d0,d4
    or.b d3,d5""")
        # Sauter uniquement les plans entièrement intérieurs avant la première
        # coupe. Les sommets obtenus par interpolation seront classés à nouveau.
        # DBRA conserve les indicateurs du dernier AND. Remplacer le bloc
        # entier pour garder le branchement solidaire du calcul du masque.
        gather = '    dbra d6,gather\n    moveq #3,d5\n    moveq #0,d7'
        if s.count(gather) != 1:
            raise ValueError('fin de collecte 106 introuvable')
        s=s.replace(gather,"""    and.b d3,d7
    dbra d6,gather
    bne.w nextface
    move.w d5,d3
    moveq #3,d5
    tst.b d3
    beq.w projectall
first_plane106:
    lsr.b #1,d3
    bcs.s plane106
    addq.w #1,d7
    bra.s first_plane106""")
        s=s.replace('    move.w d5,(a6)','projectall:\n    move.w d5,(a6)')
    return assemble(folder,'kernel106' if fast else 'naive106',s)

def groups(vertices,faces,limit):
    """Prendre les faces dans l'ordre. Relocaliser les indices par groupe."""
    if not 3<=limit<=256:raise ValueError('Capacité')
    local={}
    batch=[]
    for f in faces:
        if len(f)!=3 or len(set(f))!=3 or min(f)<0 or max(f)>=len(vertices):
            raise ValueError('Face invalide')
        if len(set(f).union(local))>limit or len(batch)==512:
            yield [vertices[k]for k in local],batch
            local={};batch=[]
        batch.append(tuple(local.setdefault(v,len(local))for v in f))
    if batch:yield [vertices[k]for k in local],batch

def topology(vertices,faces):
    """Un voisin par arête et un masque des jonctions coplanaires."""
    if len(faces)>65535:raise ValueError('Index de face')
    pairs=defaultdict(list)
    normals=[]
    neighbors=[[65535]*3 for _ in faces]
    flat=[0]*len(faces)
    for i,f in enumerate(faces):
        a,b,c=[vertices[v]for v in f]
        r=[x-y for x,y in zip(b,a)]
        s=[x-y for x,y in zip(c,a)]
        n=tuple(r[j]*s[k]-r[k]*s[j] for j,k in [(1,2),(2,0),(0,1)])
        if not any(n):raise ValueError('Aire nulle')
        normals.append(n)
        for k,x in enumerate(f):
            y=f[(k+1)%3]
            pairs[tuple(sorted((x,y)))].append((i,k,x))
    for edge,items in pairs.items():
        if len(items)>2:raise ValueError('Arête non-manifold')
        if len(items)==2:
            (i,k,a),(j,l,b)=items
            if a==b:raise ValueError('Orientation incohérente')
            neighbors[i][k]=j;neighbors[j][l]=i
            p=vertices[faces[j][(l+2)%3]]
            if sum((x-y)*t for x,y,t in zip(p,vertices[a],normals[i]))==0:
                flat[i]|=1<<k;flat[j]|=1<<l
    return b''.join(struct.pack('>4H',*n,m) for n,m in zip(neighbors,flat))

def model(vertices,faces,limit):
    blocks=list(groups(vertices,faces,limit))
    links=topology(vertices,faces)
    rom=bytearray(struct.pack('>4H',106,len(faces),len(blocks),limit)+links)
    for pts,ids in blocks:
        rom+=struct.pack('>HH',len(pts),len(ids))
        for p in pts:rom+=struct.pack('>3h',*p)
        for t in ids:rom+=bytes(t)
        if len(rom)%2:rom+=b'\0'
    return bytes(rom)

