"""Abaissement volontaire du profil .ir68.upload et de son flux associé.
Les commandes spécialisées ne sont pas interchangeables avec les paires Rust.
"""
import struct,subprocess
from pathlib import Path

def need(ok):
    if not ok: raise ValueError('Profil ou flux de transfert invalide')

def profile(obj):
    indices=[i for i,n in enumerate(obj.names)if n=='.ir68.upload']
    if not indices:return None
    need(len(indices)==1)
    i=indices[0]
    raw=bytes(obj.contents(i))
    need(len(raw)==8 and not any(t[1] in (4,9) and t[7]==i for t in obj.sh))
    version,cap,address=struct.unpack('>HHI',raw)
    need(version==1 and cap>=2 and 4096<=address<=1048576-2*cap and address%2==0)
    return (cap,address)

def runs(v):
    groups=[]
    for a,w in v:
        if not groups or len(groups[-1][1])==26 or a!=groups[-1][0]+len(groups[-1][1]):
            groups.append((a,[]))
        groups[-1][1].append(w)
    return groups

def pack(plan,kind,p,v):
    cap,address=plan
    need(len(p)<=65535 and len(v)<=65535)
    need(all(0<=a<4096 and 0<=w<=65535 for a,w in p))
    need(all(0<=a<0x8800 and 0<=w<=65535 for a,w in v))
    need(kind in ('rust','pairs','runs','unroll'))
    ordinary=kind=='rust'
    payload=[len(p),len(v)]
    for a,w in p:payload.extend((a if ordinary else 2*a,w))
    if kind in ('runs','unroll'):
        chunks=runs(v)
        payload[1]=len(chunks)
        for a,items in chunks:
            need(a//0x8000==(a+len(items)-1)//0x8000)
            payload.extend((a,len(items)-1 if kind=='runs' else 2*(26-len(items))))
            payload.extend(items)
    else:
        for a,w in v:payload.extend((a,w))
    need(len(payload)<=cap)
    return struct.pack('>'+str(len(payload))+'H',*payload)

def emit(plan,kind):
    cap,address=plan
    need(kind in ('pairs','runs','unroll'))
    text=f"""    movem.l d2/a2,-(sp)
    lea ${address:x}.l,a0
    move.w (a0)+,d0
    move.w (a0)+,d2
    lea $400000.l,a1
    bra.s nextp
pal:
    move.w (a0)+,d1
    move.w (a0)+,(a1,d1.w)
nextp:
    dbra d0,pal
    lea $3c0000.l,a1
    lea 2(a1),a2
    move.w #1,4(a1)
    bra.s nextv
video:
    move.w (a0)+,(a1)
"""
    if kind=='pairs':text+="    move.w (a0)+,(a2)\n"
    if kind=='runs':
        text+="""    move.w (a0)+,d1
inner:
    move.w (a0)+,(a2)
    dbra d1,inner
"""
    if kind=='unroll':
        text+="""    move.w (a0)+,d1
    jmp copies(pc,d1.w)
copies:
"""+"    move.w (a0)+,(a2)\n"*26
    return text+"""nextv:
    dbra d2,video
    movem.l (sp)+,d2/a2
    rts
"""

def assemble(plan,kind,folder):
    p=Path(folder)/(kind+'.s')
    p.write_text(emit(plan,kind))
    out=p.with_suffix('.bin')
    subprocess.run(['./vasmm68k_mot','-quiet','-m68000','-Fbin','-o',out,p],check=True)
    return out.read_bytes()

def choose(results,limit):
    # Le pire appel passe avant la somme des cycles puis la taille.
    return min((k for k in results if results[k]['code']<=limit),
               key=lambda k:(results[k]['max'],results[k]['cycles'],results[k]['bytes'],results[k]['code'],k))

