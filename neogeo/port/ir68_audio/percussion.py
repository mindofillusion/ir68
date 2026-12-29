"""Conversion à l'import de frappes OPL isolées vers le canal Delta-T du YM2610."""
import struct


def delta_b(samples):
    # Yamaha ADPCM-B. Chaque frappe recommence avec un prédicteur réinitialisé.
    out=bytearray()
    last,step=0,127
    scale=(57,57,57,57,77,102,128,153)
    for i in range((len(samples)+511)&~511):
        target=samples[i] if i<len(samples) else 0
        diff=target-last
        q=min(7,4*abs(diff)//step)
        v=((2*q+1)*step)//8
        last=max(-32768,min(32767,last+(-v if diff<0 else v)))
        step=max(127,min(24576,(step*scale[q])//64))
        nibble=q+(8 if diff<0 else 0)
        if i&1:out.append(pair|nibble)
        else:pair=nibble<<4
    return bytes(out)

RATE=49716
def strike(patch,gate):
    # Un seul instrument. Ne pas rejouer le reste du flux IMF.
    import pyopl
    chip=pyopl.opl(RATE,2,1)
    for reg,val in patch:chip.writeReg(reg,val)
    def take(n):
        while n:
            k=511 if n==513 else min(n,512)
            buf=bytearray(2*k);chip.getSamples(buf)
            yield from struct.unpack('<%dh'%k,buf)
            n-=k
    count=round(RATE*gate*1702/1193182)
    raw=list(take(count))
    chip.writeReg(0xb0,patch[-1][1]&223)
    raw.extend(take(768))
    for j in range(1,129):raw[-j]=raw[-j]*j//128
    return delta_b([max(-32000,min(32000,x*12)) for x in raw])

class Percussion:
    def __init__(self,imf,ch,bank):
        self.cache={};self.bank=bank
        self.lengths=[];self.index=0
        start=None;t=0
        for a,v,d in struct.iter_unpack('<BBH',imf):
            if a==176+ch:
                if v&32 and start is None:start=t
                elif not v&32 and start is not None:
                    self.lengths.append(t-start);start=None
            t+=d
        if start is not None:self.lengths.append(t-start)

    def hit(self,write,regs,ch,base):
        gate=max(1,min(70,self.lengths[self.index]));self.index+=1
        patch=[(1,32)]
        for r in (32,64,96,128,224):
            for op in (0,3):
                value=regs[r+op+base]
                if r==64 and op==3:
                    tl=value&63
                    value=(value&192)|16
                patch.append((r+op,value))
        patch.extend([(192,regs[192+ch]),(160,regs[160+ch]),(176,regs[176+ch])])
        key=(tuple(patch),gate)
        if key not in self.cache:
            start=len(self.bank)
            block=strike(patch,gate)
            if start+len(block)>524288:raise ValueError("Banque de frappes pleine")
            self.bank.extend(block)
            self.cache[key]=(2048+start//256,2047+len(self.bank)//256)
        lo,hi=self.cache[key]
        step=round(RATE*65536*144/8000000)
        gain=min(255,max(1,round(26*10**((16-tl)*.75/20))))
        write(0,0x10,1,True)
        for reg,val in ((17,192),(18,lo&255),(19,lo>>8),(20,hi&255),(21,hi>>8),
                        (25,step&255),(26,step>>8),(27,gain)):
            write(0,reg,val)
        write(0,0x10,128,True)
