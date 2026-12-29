"""Adaptateur IMF local vers quatre canaux FM YM2610 avec SSG et Delta-T.
La voie FM spéciale est divisée en deux paires par l'algorithme 4.
Aucune séquence musicale n'est embarquée dans cette bibliothèque.
"""
import struct
from collections import Counter

def fm(imf, bank=None, *, order=None, modulator_db_steps=None, percussion_patch=None, noise_channel=None):
    """Convertit des événements bruts. Un pas de niveau vaut 0,75 dB.
    L'ordre des voies et les paramètres instrumentaux sont fournis par l'appelant.
    """
    modulator_db_steps = modulator_db_steps or {}
    if bank is not None and (len(bank)%256 or len(bank)>524288):raise ValueError('Banque Delta-T non alignée ou pleine')
    if not imf or len(imf)%4:raise ValueError("Format des événements")
    # DOS règle le PIT par division entière de 1192030 par 700.
    # Timer B Neo Geo = 8 MHz / (144 * 16 * 29). Arrondi sur des dates absolues.
    events={};t=0
    used=Counter();drums=Counter();attacks=Counter();pre=bytearray(256)
    for a,v,dt in struct.iter_unpack('<BBH',imf):
        events.setdefault(round(t*8000000*1702/(1193182*2304*29)),[]).append((a,v))
        if 176<=a<=184 and v&32 and not pre[a]&32:
            c=a-176;attacks[c]+=1
            base=(c//3)*8+c%3
            if (pre[192+c],pre[32+base],pre[35+base],pre[96+base],pre[99+base])==percussion_patch:
                drums[c]+=1
        pre[a]=v
        for c in range(9):
            if pre[176+c]&32:used[c]+=dt
        t+=dt
    end=round(t*8000000*1702/(1193182*2304*29))
    if not end:raise ValueError("Durée nulle")
    events.setdefault(end,[])
    # Affectations fixes pour préserver les timbres et les queues de notes.
    # Les attaques brèves répétées passent en dernier, après les parties tenues.
    source=sorted(attacks,key=lambda c:(-used[c]/max(1,attacks[c])**0.55,c))
    if order is not None:
        if sorted(order)!=sorted(source):raise ValueError("Ordre des voix incomplet")
        source=list(order)
    drum=None
    # Un instrument de percussion exclusif sur toute la piste.
    channel=next((c for c in source if drums[c]==attacks[c]),None)
    if len(source)>8 and (channel is None or bank is None):raise ValueError('Capacité de voix dépassée')
    if channel is not None and bank is not None:
        if __package__:from .percussion import Percussion
        else:from percussion import Percussion
        drum=Percussion(imf,channel,bank)
        source.remove(channel)
        source.append(channel)
    if len(source)>8+int(drum is not None):raise ValueError("Capacité de voix dépassée")
    regs=bytearray(256);out=bytearray();last=0
    shadow={};peak=0;stats=Counter()
    def flush(now,ops):
        nonlocal last,peak
        if not ops and now!=end:return
        while now>last:
            wait=min(127,now-last);out.append(128+wait);last+=wait
        peak=max(peak,len(ops))
        i=0
        while i<len(ops):
            bank=ops[i][0];j=i+1
            while j<len(ops) and ops[j][0]==bank and j-i<63:j+=1
            out.append((bank<<6)+(j-i))
            for _,a,x in ops[i:j]:out.extend([a,x])
            i=j
    held=set();masks={};noise=drum is None and noise_channel is not None and source[5:6]==[noise_channel]
    # Ports 0/1, sous-canal, décalages modulateur/porteuse, fréquences.
    layout=((0,1,0,8,(1,)),(0,2,0,8,(9,10)),(1,1,0,8,(1,)),(1,2,0,8,(2,)),(0,2,4,12,(8,2)))
    def gate(n,start):
        bank,slot=layout[n][:2];key=4*bank+slot
        mask=192 if n==4 else 48
        if start:masks[key]=masks.get(key,0)|mask
        else:masks[key]=masks.get(key,0)&~mask
        write(0,40,masks[key]|key,True)
    for now,batch in sorted(events.items()):
        released=set()
        for a,v in batch:
            if 176<=a<=184 and regs[a]&32 and not v&32:released.add(a-176)
            regs[a]=v
        active={i for i in source if regs[176+i]&32 and ((regs[176+i]&3) or regs[160+i])}
        ops=[]
        def write(bank,addr,val,force=False):
            if force or shadow.get((bank,addr))!=val:
                ops.append((bank,addr,val));shadow[(bank,addr)]=val
        if not shadow:
            write(0,7,0x31 if noise else 0x38)
            write(0,0xb2,4);write(0,0xb6,192)
        for n,ch in enumerate(source):
            if ch in held and (ch not in active or ch in released):
                if drum and ch==channel:pass
                elif n<5:gate(n,False)
                else:write(0,n+3,0)
                held.remove(ch)
        for n,ch in enumerate(source):
            if ch not in active:continue
            fresh=ch not in held
            if fresh:stats[n]+=1;held.add(ch)
            base=(ch//3)*8+ch%3
            f=(regs[176+ch]&3)*256+regs[160+ch];block=(regs[176+ch]>>2)&7
            if drum and ch==channel:
                if fresh:drum.hit(write,regs,ch,base)
                continue
            if n>=5:
                hz=f*49716/(1<<(20-block));tl=regs[67+base]&63
                if noise and n==5:
                    write(0,6,2 if hz>180 else 3)
                    write(0,8,max(0,12-round(tl/4)))
                else:
                    mul=regs[35+base]&15
                    period=max(1,min(4095,round(250000/(hz*(mul or 0.5)))))
                    write(0,(n-5)*2,period&255);write(0,(n-5)*2+1,period>>8)
                    write(0,n+3,max(0,10-round(tl/4)))
                continue
            bank,slot,mod,car,frequencies=layout[n]
            mode=regs[192+ch]
            if n!=4:
                write(bank,0xb0+slot,((mode>>1&7)<<3)+4)
                write(bank,0xb4+slot,192)
            for op,offset in enumerate((mod,car)):
                o=base+3*op;off=slot+offset;ctrl=regs[32+o]
                mul=(0,1,2,3,4,5,6,7,8,9,10,10,12,12,15,15)[ctrl&15]
                tl=regs[64+o];ad=regs[96+o];sr=regs[128+o]
                # KSL OPL en pas de 0,75 dB, puis compensation d'enveloppe.
                k=(0,32,40,45,48,51,53,55,56,58,59,60,61,62,63,64)[f>>6]
                damp=max(0,k-8*(7-block))>>(8,1,2,0)[tl>>6]
                level=(tl&63)+damp
                if not op:level=max(0,level+modulator_db_steps.get(ch,0))
                def rate(r):return min(31,r*2+3) if r else 0
                write(bank,0x30+off,mul)
                write(bank,0x40+off,min(127,level))
                write(bank,0x50+off,(128 if ctrl&16 else 0)|rate(ad>>4))
                write(bank,0x60+off,rate(ad&15))
                write(bank,0x70+off,0 if ctrl&32 else rate(sr&15))
                write(bank,0x80+off,(sr&240)|min(15,(sr&15)+1))
            number=round(f*49716*288/8000000)
            while 0<number<1024 and block>0:number*=2;block-=1
            high=(block<<3)|(number>>8);low=number&255
            for addr in frequencies:
                if fresh or shadow.get((bank,0xa4+addr))!=high or shadow.get((bank,0xa0+addr))!=low:
                    write(bank,0xa4+addr,high,True);write(bank,0xa0+addr,low,True)
            if fresh:gate(n,True)
        flush(now,ops)
    if drum and drum.index!=len(drum.lengths):raise ValueError("Nombre de frappes incohérent")
    out.append(0)
    return bytes(out),dict(frappes=drum.index if drum else 0,variantes=len(drum.cache) if drum else 0,octets=len(out),unites_imf=t,ticks=end,pic=peak,attaques=[stats[k] for k in range(max(8,len(source)))],voix=source)

def arrange(m,streams,order):
    # La fenêtre 8000-BFFF lit une banque de 16 Kio sélectionnée par IN.
    # Le pilote, les pointeurs et les effets occupent le préfixe de M1.
    if len(order)>15 or len(m)>2048:raise ValueError("Répertoire ou pilote M1 trop grand")
    if any(key not in streams for key in order):raise ValueError("Piste absente du répertoire")
    m.extend(bytes(262144-len(m)))
    at=2048;loc={}
    for k,data in streams.items():
        if not data or data[-1]!=0:raise ValueError("Flux sans fin")
        if at%16384>16252:at=(at+16383)&~16383
        if at>=len(m):raise ValueError("Capacité M1 dépassée")
        loc[k]=(0x8000+at%16384,at//16384)
        i=0
        while i<len(data):
            b=data[i]
            if b in (64,128) or (not b and i+1!=len(data)):
                raise ValueError("Commande réservée ou fin prématurée")
            n=1 if b>=128 or not b else 1+2*(b&63)
            if at%16384+n>16382:
                bank=1+at//16384
                m[at:at+2]=bytes([64,bank])
                at=bank*16384
            if at+n>len(m) or i+n>len(data) or (b and i+n==len(data)):raise ValueError('Flux M1 hors limites')
            m[at:at+n]=data[i:i+n];at+=n;i+=n
    for i,k in enumerate(order):struct.pack_into('<HB',m,0x700+3*i,*loc[k])
    return at
