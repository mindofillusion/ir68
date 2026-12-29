"""Profil pour panneaux perspective FIX, image produite par le 68000."""
from pathlib import Path
from object51 import Object
from reuse105 import assemble
import struct
def lower(elf,u,*,depth=True,fast=True):
    obj=Object(elf)
    name='.ir68.panels'
    if obj.names.count(name)!=1:raise ValueError('Profil de panneaux absent')
    i=obj.names.index(name)
    if any(t[1] in (4,9) and t[7]==i for t in obj.sh):raise ValueError('Profil relogeable')
    if bytes(obj.contents(i))!=struct.pack('>8I',111,80,50,48,32,3,608256,17634):
        raise ValueError('Profil incompatible')
    s=Path(__file__).with_suffix('.s').read_text()
    floor=[]
    for j in range(80):
        floor.append(f"""    btst #11,d0
    bne.s odd{j}
    move.w d3,(a0)+
    bra.s both{j}
odd{j}:
    move.w d6,(a0)+
both{j}:
    add.w d2,d0""")
    # Les huit repères du viseur et les deux jauges ont une profondeur nulle.
    hud=[]
    for x in range(80):
        for y in range(50):
            color=0
            if (x==40 and abs(y-25) in (2,3))or(y==25 and abs(x-40)in(2,3)):color=12
            if y==47 and 4<=x<25:color=6 if x<20 else 2
            if y==47 and 55<=x<76:color=10 if x<65 else 2
            if color:hud.append(f'    move.w #{color},${0x100000+160*y+2*x:x}.l')
    upload=[]
    for x in range(40):
        upload.append(f'    move.w #${0x7002+32*x:x},$3c0000.l')
        upload+=['    move.w (a0)+,(a1)']*25
    s=s.replace("ROW_SETUP",SETUP if fast else "").replace("ROW_LOOKUP",LOOKUP if fast else "")
    if fast:
        a=s.index("    muls.w #48,d2\n    move.l d2,20(a6)")
        b=s.index("project111:",a)
        s=s[:a]+"""    lea $100000.l,a2
    add.w d3,d3
    adda.w d3,a2
    move.w 10(a6),d5
    tst.w d6
    beq.s limits111
    muls.w #48,d2
    move.l d2,20(a6)
"""+s[b:]
        (u/'rows.bin').write_bytes(table())
    if fast and depth:
        # Une entrée par hauteur. Les cellules ont huit octets de code.
        # D1 vaut hauteur moins un, une valeur signée de 0 à 49.
        cells=[]
        for j in range(49,-1,-1):
            cells.append(f"""cell{j}:
    cmp.w (a1),d2
    bhs.s pass{j}
    move.w d2,(a1)
pass{j}:
    adda.w d0,a1""")
        a=s.index("pixels111:")
        b=s.index("advance111:",a)
        s=s[:a]+"""    lea cell0(pc),a0
    neg.w d1
    lsl.w #3,d1
    move.w #160,d0
    jmp (a0,d1.w)
"""+'\n'.join(cells)+'\n'+s[b:]
        for op in ('beq.s skip111','bra.s advance111','bra.s column111'):
            s=s.replace(op,op.replace('.s','.w'))
    code=assemble(u,('depth' if depth else 'flat') if fast else 'divisions',s.replace('FLOOR_BLOCK','\n'.join(floor))
        .replace('HUD_BLOCK','\n'.join(hud)).replace('UPLOAD_BLOCK','\n'.join(upload))
        .replace('DEPTH_TEST','    cmp.w (a1),d2\n    bhs.s behind111' if depth else ''))
    if len(code)>0x4000:raise ValueError('Capacité de code')
    return code


def table():
    """Décalage vertical saturé, troncature signée identique à DIVS."""
    return bytes(max(-1,min(50,25+int(48*y/max(1,z))))&255
        for y in range(-64,64) for z in range(256))

# Si une borne verticale sort du domaine, on conserve le double DIVS.
SETUP="""    move.w d3,d4
    addi.w #64,d4
    cmpi.w #127,d4
    bhi.s outside111
    lsl.w #8,d4
    lea $20000.l,a3
    adda.w d4,a3
    move.w d1,d4
    addi.w #64,d4
    cmpi.w #127,d4
    bhi.s outside111
    lsl.w #8,d4
    lea $20000.l,a4
    adda.w d4,a4
    move.w #256,26(a6)
    bra.s table111
outside111:
    clr.w 26(a6)
table111:"""
LOOKUP="""    cmp.w 26(a6),d2
    bhs.s divide111
    moveq #0,d0
    move.b (a3,d2.w),d0
    bpl.s valid111
    moveq #0,d0
valid111:
    move.b (a4,d2.w),d1
    ext.w d1
    cmpi.w #49,d1
    ble.w bottom111
    moveq #49,d1
    bra.w bottom111
divide111:"""

def validate_world(data,box=((-16,16),(-8,15),(-20,20))):
    """Certificat de domaine avant édition de liens. Les bornes de caméra
    sont inclusives. Les expressions testées sont affines sur chaque boîte."""
    from itertools import product
    if len(data)!=6*2048 or len(box)!=3 or any(len(b)!=2 or b[0]>b[1] for b in box):
        raise ValueError('Format des scènes')
    for slot in range(6):
        offset=slot*2048
        a=struct.unpack_from('>9h',data,offset)
        if not (0<=a[6]<=14 and 0<=a[7]<=3 and 0<=a[8]<=101):
            raise ValueError(('En-tête de scène',slot))
        for t in (-8,7):
            origin=tuple(a[i]+a[i+3]*t for i in range(3))
            for eye in [origin,*product(*box),*product((-16,15),(-5,10),(-16,15))]:
                if not -32<=eye[1]<=24 or max(map(abs,eye))>1024:
                    raise ValueError(('Caméra',slot,eye))
                for j in range(a[8]):
                    l,r,top,bot,z,k,c,vx,vy,vz=struct.unpack_from('>10h',data,offset+18+j*20)
                    dx,dy,dz=[v*t-e for v,e in zip((vx,vy,vz),eye)]
                    base=z+dz-k*dx
                    if not (-1<=k<=1 and 0<=c<=14 and l<=r and top<=bot
                        and max(abs(l+dx),abs(r+dx),abs(top+dy),abs(bot+dy))<=640
                        and 8<=base<=640 and min(z+dz+k*l,z+dz+k*r)>=32):
                        raise ValueError(('Domaine des panneaux',slot,j,eye,t))
    return True
