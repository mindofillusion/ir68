"""Relocalisation physique des tuiles. Les index logiques restent ceux des bibliothèques."""
import struct
from pathlib import Path

T=128
LIMIT=2*1024*1024
def tiles(name):
    data=Path(name).read_bytes()
    assert len(data)%T==0
    return [data[i:i+T] for i in range(0,len(data),T)]

atlas=tiles('c1.bin')
ground=tiles('field.c')
sky=tiles('sky45.c')
blank=bytes(T)
assert len(atlas)==65536 and len(ground)==24576 and all(t==blank for t in ground[:4096])
# Préserver les groupes animés de vol et les icônes pointées directement.
assert not any(map(any,atlas[2048:32768]+atlas[51200:62336]+ground[4215:6375]))
out=[]
seen={tile:i for i,tile in enumerate(out)}
idx=[]
def insert(t):
    if t not in seen:
        seen[t]=len(out)
        out.append(t)
    return seen[t]
def active(i):
    return i<2048 or 32768<=i<51200 or i>=62336
def alias(i):
    return i if active(i) else 0
supported={t for n in ('maps','skins','discs')for t,a in struct.iter_unpack('>HH',Path(n+'.bin').read_bytes())if a&240==0}
for i in range(len(atlas)):
    idx.append(insert(atlas[alias(i)]) if i in supported or i<32768 or i>=51200 else 0)
# Les effets du duel et la restauration des 24 traînées utilisent des indices directs.
effects=idx[1724:1750]+idx[1960:1984]
Path('effects46.rs').write_text(f'static EFFECTS:[u16;50]={effects};\n')
assert all(out[k]==atlas[t]for k,t in zip(effects,[*range(1724,1750),*range(1960,1984)],strict=True))
print('Atlas',len(out))
assert all(out[idx[i]]==atlas[alias(i)] for i in range(len(idx))if i in supported or i<32768 or i>=51200)
gi=[insert(t) for t in ground[:4215]]
road=[]
for p in range(128):
    q=p
    start=8192+128*q
    road.extend(insert(t)for t in ground[start:start+80])
Path('road44.bin').write_bytes(struct.pack('>10240H',*road))
SKY=len(out)
out.extend(sky)
RUN=len(out)
for c in (2,3,5,7,9,12,15):
    for w in range(1,17):
        pix=bytearray(128)
        for x in range(w):
            for y in range(2):
                for b,k in enumerate([0,2,1,3]):
                    pix[(64 if x<8 else 0)+4*y+k]|=((c>>b)&1)<<(x&7)
        out.append(bytes(pix))
import relief47
ROCK=relief47.pack(out)
import city48
CITY=city48.pack(out)
import globe48
GLOBE=globe48.pack(out)
print('C avant icônes',len(out),'piste',len(set(road)),'segments',RUN)
assert len(out)<=16360
out.extend([blank]*(16360-len(out)))
out.extend(atlas[45000:45017])
Path('compact.c').write_bytes(b''.join(out).ljust(LIMIT,b'\0'))
def convert(name,dest):
    buf=bytearray()
    for lo,attr in struct.iter_unpack('>HH',Path(name).read_bytes()):
        bank=(attr>>4)&15
        if bank==0:
            addr=idx[lo]
            ref=atlas[alias(lo)]
        elif bank==3:
            assert lo==0 or lo>=4096
            addr=gi[lo] if lo<4215 else gi[0]
            ref=ground[lo] if lo<4215 else blank
        else:
            i=lo+(bank-1)*65536
            addr=SKY+i
            ref=sky[i]
        assert out[addr]==ref
        buf.extend(struct.pack('>HH',addr&65535,(attr&0xff0f)|((addr>>16)<<4)))
    Path(dest).write_bytes(buf)

s=Path('startup.s').read_text()
def patch(old,new,n=1):
    global s
    assert s.count(old)==n,(old,s.count(old))
    s=s.replace(old,new)
for stem in ('maps','skins','discs','ground'):
    convert(stem+'.bin',stem+'44.bin')
    patch('"'+stem+'.bin"','"'+stem+'44.bin"')
i,j=s.index('live34:'),s.index('mobile34:')
a=s[i:j]
def address(base,reg):
    return f"""    subi.w #8192,d0
    move.w d0,d1
    lsr.w #2,d1
    add.w d1,d0
    lea road44+{base}.l,{reg}
    adda.w d0,{reg}"""
a=a.replace('    add.w #72,d0',address(144,'a0'))
a=a.replace('    move.w $1061ba.l,d0','    move.w $1061ba.l,d0\n'+address(0,'a0'))
assert a.count('    sub.w #16,d0')==9 and a.count('    addq.w #1,d0')==20
a=a.replace('    sub.w #16,d0','    suba.w #32,a0')
a=a.replace('    move.w d0,(a1)\n    addq.w #1,d0','    move.w (a0)+,(a1)')
s=s[:i]+a+s[j:]
i=s.index('mobile34:')
j=s.index('    move.w #1,4(a2)',i)
s=s[:i]+'mobile34:\n'+s[j:]
s+='\n    even\nroad44:\n    incbin "road44.bin"\n'
i=s.index('    tst.w d4\n    beq.s .hulls')
j=s.index('.radar:',i)
s=s[:i]+'    addq.l #4,a0\n'+s[j:]
assert 'movie33' not in s and 'expand44' not in s
s=s.replace("    jsr present.l","    jsr flush46.l\n    jsr present.l").replace("    jsr FRAME_RUST.l","    jsr FRAME_RUST.l\n    jsr render46.l").replace("init_video:\n","init_video:\n    clr.l $102096.l\n    clr.l $10209a.l\n    move.w #-1,$108fc0.l\n")
s+=f"\nRUN46 equ {RUN}\n"+Path('../port/ir68_3d/tools/spans46.s').read_text()+'\n'
buf=bytearray(Path("maps44.bin").read_bytes())
for n in range(60):
    for k in range(1,10):
        struct.pack_into('>HH',buf,128*(153+n)+4*k,ROCK+186+n//20,0x2100)
Path("maps44.bin").write_bytes(buf)
s=s.replace("    jsr flush46.l","    jsr terrain47.l\n    jsr flush46.l").replace("    jsr render46.l","    jsr ridge47.l\n    jsr render46.l").replace("init_video:\n","init_video:\n    clr.w $10900a.l\n")
# Remise à zéro des rangées hors champ. Le zoom vertical peut les lire sur la piste.
clear="    move.w #64,4(a2)\n    move.w #"+str(gi[0])+",d0\n"
for k in range(1,10):
    clear+=f"    move.w #{153*64+2*k},(a2)\n    rept 60\n    move.w d0,(a1)\n    endr\n"
s=s.replace("    lea tiles34.l,a0",clear+"    move.w #1,4(a2)\n    lea tiles34.l,a0")
# Restaurer les deux mots de chaque tuile après avoir quitté la piste.
s=s.replace("    lea cartes+19584.l,a0","    move.w #3,$10900c.l\n    lea cartes+19584.l,a0")
s=s.replace("    clr.w $10900a.l","    clr.l $10900a.l")
s+=relief47.driver(ROCK)
Path('startup.s').write_text(s)

s=s.replace("    jsr ridge47.l","    jsr tunnel47.l\n    jsr ridge47.l")
assert 'lea $109200.l,a0' in s
s+='\n'+Path('../port/ir68_3d/tools/tunnel47.s').read_text()+'\n'
Path('startup.s').write_text(s)
Path('startup.s').write_text(globe48.install(city48.install(s,CITY),GLOBE))
s=Path('startup.s').read_text().replace('    jsr FRAME_RUST.l','    jsr FRAME_RUST.l\n    jsr walls48.l')
Path('startup.s').write_text(s+'\n'+Path('../port/ir68_3d/tools/walls48.s').read_text()+'\n')
