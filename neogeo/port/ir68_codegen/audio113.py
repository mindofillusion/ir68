"""Liaison M1 d'un pilote audio68 à 50 Hz. Lire uniquement les banques privées locales."""
from pathlib import Path
import struct,runpy,hashlib,subprocess

def verify(data):
    if not data or data[-1]!=255 or len(data)<7 or len(data)%6!=1 or data[-7]==0:
        raise ValueError("fin de séquence")
    position=0
    used=0
    seen=set()
    for delta,ch,lo,hi in struct.iter_unpack('<BBHH',data[:-1]):
        if delta==255 or ch&0x7c or (ch&3) in seen:
            raise ValueError("canal ou événement simultané")
        seen.add(ch&3)
        if ch<4:
            if lo>hi or lo//4096!=hi//4096:raise ValueError("banque ADPCM-A")
            used=max(used,hi+1)
        if delta:seen.clear()
        position+=delta
    return used,position

def link(folder,source,fx,delays,timer,assembler,engine_gain=96):
    """Deux séquences existantes et un effet ADPCM-B. Toutes les adresses sont en pages."""
    if len(delays)!=2 or not all(isinstance(d,int)and 0<=d<=65535 for d in delays):
        raise ValueError("délais")
    seq=[(source/k).read_bytes() for k in ('notes.bin','danube.bin')]
    if 2048+sum(map(len,seq))>32768:raise ValueError("fenêtre M1")
    desc=list(map(verify,seq))
    start=max(p for p,t in desc)
    va=(source/'v1.bin').read_bytes()
    vb=(fx/'v1.bin').read_bytes()
    config=bytearray((fx/'burst.bin').read_bytes())
    if len((source/'rates.bin').read_bytes())!=24:raise ValueError('table de vitesses')
    if len(config)!=17 or config[0:10:2]!=bytes(range(17,22)) or config[-1]!=255:
        raise ValueError("entête ADPCM-B")
    lo=config[3]+256*config[5]
    hi=config[7]+256*config[9]
    end=start+hi-lo
    if not (lo<=hi and 256*(hi+1)<=len(vb) and 256*start<=len(va) and end<65536):
        raise ValueError("hors de la ROM V")
    # Le lecteur antérieur adressait les pages de la musique pour l'effet.
    v=va[:256*start]+vb[256*lo:256*(hi+1)]
    config[3:10:2]=struct.pack('<HH',start,end)
    if not 0<=engine_gain<=255 or config[14]!=27:raise ValueError("gain ADPCM-B")
    config[15]=engine_gain
    reloads=bytes(timer(i)for i in range(9))
    if sum(256-v for v in reloads)!=625 or set(reloads)!={186,187}:
        raise ValueError("période PAL")
    s=runpy.run_path('port/audio68/driver/audio.py')['s']
    def rewrite(a,b,code):
        nonlocal s
        assert s.count(a)==s.count(b)==1,(a,b)
        i=s.index(a);j=s.index(b,i+len(a))
        s=s[:i]+code+'\n'+s[j:]
    rewrite('    ld hl,0fe18h','reboot:',"""    ld hl,park
    ld de,0fff0h
    ld bc,park_end-park
    ldir
    ld hl,0fff0h
    push hl
    retn""")
    rewrite('    ld bc,026bbh','idle:',f"""    ld bc,{0x2600+reloads[0]}
    call ym
    ld bc,0276ah
    call ym
    ld bc,{0x2600+reloads[0]}
    call ym
    xor a
    out (8),a
    ei""")
    rewrite('    ld a,(pending)','    or a\n    jr z,no_msg',"""    call schedule
    ld a,(pending)""")
    rewrite('apply:', '    ld hl,events\n    or a',"""apply:
    cp 16
    ret c
    cp 18
    jr c,start_track
    jp z,check_pause
    cp 19
    jp z,check_resume
    cp 20
    jr z,stop_track
    cp 21
    jp z,mute_fx
    cp 22
    jp z,noise
    cp 25
    jp c,cue
    cp 33
    jp z,fire_a
    cp 35
    ret c
    jp z,repeat_b
    cp 48
    jp c,rate_b
    ret
start_track:
    and 1
    ld e,a
    xor a
    ld (once),a
    ld hl,0
    ld (delay_left),hl
    ld a,e
choose:""")
    s=s.replace('    ld (position),a','    ld (paused),a')
    rewrite('seq:', '    ld a,(remain)\n    or a\n    jr z,next_event',"""seq:
    ld a,(playing)
    or a
    ret z
    ld hl,(delay_left)
    ld a,h
    or l
    jr z,ready
    dec hl
    ld (delay_left),hl
    ret
ready:""")
    s=s.replace('    jr nz,valid\n','    jr nz,valid\n    ld a,(once)\n    or a\n    jp nz,stop_track\n')
    rewrite('effect:', 'repeat_b:', '')
    rewrite('noise:', 'cached:', '')
    rewrite('mute_song:', 'mute_fx:', """    ld bc,0800h
    call ym
    ld bc,0900h
    call ym
    ld bc,02801h
    call key_fm
    call release_ext
    ld bc,00bfh
    jp ymb
mute_song:
    ld bc,008fh
    jp ymb""")
    s=s.replace("    ld (fxprio),a\n    ld bc,0a00h","    ld (fxprio),a\n    ld bc,0800h\n    call ym\n    ld bc,0a00h")
    extension=Path('port/audio68/driver/scene.asm').read_text()
    s=s.replace('    defs 0800h-$,0',extension+f"""
delay_a: dw {delays[0]}
delay_b: dw {delays[1]}
reloads: db {','.join(map(str,reloads[1:]+reloads[:1]))}
    defs 0800h-$,0""")
    for name,val in zip(('notes.bin','danube.bin','burst.bin','rates.bin','v1.bin'),
                        [*seq,config,(source/'rates.bin').read_bytes(),v]):
        (folder/name).write_bytes(val)
    (folder/'scene.asm').write_text(s)
    subprocess.run([str(assembler.resolve()),'--bin','scene.asm','scene.m1','scene.sym'],cwd=folder,check=True)
    assert (folder/'scene.m1').stat().st_size==2048+sum(map(len,seq))
    return dict(periods=[t for p,t in desc],pages_a=start,pages_b=hi-lo+1,bytes_v=len(v),
                engine_gain=engine_gain,bytes_m1=2048+sum(map(len,seq)),delay=delays)


def service(code,folder):
    """Sélection stricte du prologue rustc de Player (repr(C), count/sent aux octets 8/9)."""
    from reuse105 import assemble
    prefix=bytes.fromhex('9ffc00000010 48ef003c0000 7000 206f0014 14280008 18280009 1202 8204 670000c8')
    if hashlib.sha256(code).hexdigest()!='624016b5195b60ddabd74dba7bfaa60961a6f0115bb77638120e66699c679264':
        raise ValueError('version de service non qualifiée')
    if len(code)!=246 or not code.startswith(prefix) or code[len(prefix):len(prefix)+6]!=bytes.fromhex('123900320000'):
        raise ValueError('prologue de Player::service incompatible')
    # Les branches restantes visent uniquement le corps de la fonction.
    # Le test mot utilise l'alignement 2 garanti par les compteurs u16.
    entry=assemble(folder,'entry113',"""    movea.l 4(sp),a0
    moveq #0,d0
    move.w 8(a0),d1
    bne.s active
    rts
active:
    suba.l #16,sp
    movem.l d2-d5,(sp)
    move.b d1,d4
    lsr.w #8,d1
    move.b d1,d2
""")
    return entry+code[len(prefix):]
