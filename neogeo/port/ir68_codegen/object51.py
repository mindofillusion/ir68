"""Réduction en place de sections ELF32 MC68000 dédiées à une seule fonction."""
import struct
from lower import check,Keep

class Object:
    def __init__(self,data):
        self.raw=bytearray(data)
        check(data[:6]==b'\x7fELF\1\2' and data[16:20]==b'\0\1\0\4')
        self.base=struct.unpack_from('>I',data,32)[0]
        stride,n,idx=struct.unpack_from('>HHH',data,46)
        check(stride==40)
        self.sh=[struct.unpack_from('>10I',data,self.base+40*i) for i in range(n)]
        def string(tab,off):
            b=self.contents(tab)
            return b[off:b.index(0,off)].decode()
        self.names=[string(idx,s[0]) for s in self.sh]
        self.syms={}
        for i,s in enumerate(self.sh):
            if s[1]!=2:continue
            table=[]
            for j,(q,v,length,info,vis,sect) in enumerate(struct.iter_unpack('>IIIBBH',self.contents(i))):
                table.append((string(s[6],q),sect,v,length,info&15,s[4]+16*j))
            self.syms[i]=table

    def contents(self,i):
        offset,size=self.sh[i][4:6]
        return self.raw[offset:offset+size]

    def replace(self,name,block,view,vector=False,division=False,orientation=False):
        section='.text.'+name
        check(self.names.count(section)==1)
        ix=self.names.index(section)
        text=self.sh[ix]
        check(text[1:3]==(1,6) and 0<len(block)<=text[5] and len(block)%2==0)
        rel=[i for i,s in enumerate(self.sh) if s[1]==4 and s[7]==ix]
        check(len(self.syms)==1 and (len(rel)==1 or not rel and not view))
        table,sym=next(iter(self.syms.items()))
        ri=rel[0] if rel else None
        check(not any(s[1]==9 and s[7]==ix for s in self.sh))
        defined=[e for e in sym if e[1]==ix and e[4]!=3]
        check(len(defined)==1 and defined[0][:5]==(name,ix,0,text[5],2))
        # Une adresse intérieure serait invalidée par notre changement de taille.
        for j,s in enumerate(self.sh):
            if s[1]==4 and s[6]==table:
                for _,info,add in struct.iter_unpack('>IIi',self.contents(j)):
                    if sym[info>>8][1]==ix:check(add==0)
        calls=[]
        result=b''
        for pos,info,add in struct.iter_unpack('>IIi',self.contents(ri) if rel else b''):
            ident,sec,val,length,kind,_=sym[info>>8]
            check(info&255==1 and add==0)
            if sec==0:
                calls.append(ident)
            else:
                check(view and kind==3 and val==0 and self.names[sec].startswith('.rodata.') and not result)
                check(self.contents(sec)==struct.pack('>1024h',*(min(32767,8388608//max(1,i)) for i in range(1024))))
                magic=bytes.fromhex('51abcdef')
                check(block.count(magic)==1)
                result=struct.pack('>IIi',block.index(magic),info,0)
                block=block.replace(magic,b'\0'*4)
        if view:
            check(result and calls==['ir68_mul16']*2)
        elif orientation:
            check(calls==['ir68_mul16']*2)
        elif division:
            check(calls in (['__mulsi3','__divsi3'],['__divsi3']))
        else:
            check(len(calls)<=(192 if vector else 2) and all(x=='__mulsi3' for x in calls))
        # Offsets de fichier inchangés. Le lien du socle compacte les sections.
        for i,b in ((ix,block),(ri,result)):
            if i is None:continue
            off,size=self.sh[i][4:6]
            self.raw[off:off+size]=b.ljust(size,b'\0')
            struct.pack_into('>I',self.raw,self.base+40*i+20,len(b))
        struct.pack_into('>I',self.raw,defined[0][-1]+8,len(block))
        return text[5]

