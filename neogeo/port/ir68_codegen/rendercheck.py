"""Contrat de publication MC68000 + couche FIX, indépendant du jeu."""
from dataclasses import dataclass
from pathlib import Path
import tempfile,struct,os,json
from verify68 import require,run,Mismatch

@dataclass(frozen=True)
class Surface:
    entry:int
    stop:int
    projected:int
    width:int=320
    height:int=168
    framebuffer:int=0x100000
    tilemap:int=0x10d200
    stack:int=0x10e200
    sp:int=0x10f200
    limit:int=12000000

@dataclass(frozen=True)
class View:
    name:str
    record:int  # deux pointeurs dans P1, scène puis palette
    source:bytes
    points:bytes
    pixels:bytes
    palette:bytes

def compare(actual,expected,label):
    require(len(actual)==len(expected),label+" taille")
    if actual!=expected:
        i=next(i for i,(a,b) in enumerate(zip(actual,expected)) if a!=b)
        raise Mismatch(f"{label} écart à l’octet {i} ({actual[i]} au lieu de {expected[i]})")

def verify(rom,s,views):
    require(rom[:4]==b'NEO\x01' and len(rom)>=4096,"En-tête NEO")
    size,fixsize=struct.unpack_from("<II",rom,4)
    require(size==0x100000 and fixsize==131072 and len(rom)==4096+sum(struct.unpack_from('<6I',rom,4)),"Format P1/S1 non pris en charge")
    require(0<s.width<=320 and 0<s.height<=224 and s.width%8==s.height%8==0,"Dimensions FIX")
    n=s.width*s.height
    require(0x100000<=s.framebuffer<=s.tilemap-n and s.tilemap+n//32<=s.stack<=s.sp<=0x10ff00,"Emprise RAM")
    require(all(0x100<=pc<size and pc%2==0 for pc in (s.entry,s.projected,s.stop))
            and len({s.entry,s.projected,s.stop})==3,"Points de contrôle")
    p=bytearray(size)
    end=4096+size
    p[::2],p[1::2]=rom[4097:end:2],rom[4096:end:2]
    fix=rom[end:end+fixsize]
    result={}
    for v in views:
        require(v.name not in result and 8<=v.record<=size-8 and v.record%2==0,"Enregistrement invalide")
        a,pal=struct.unpack_from(">II",p,v.record)
        require(len(v.pixels)==n and len(v.palette)==32 and v.source and
                0<len(v.points)<=n and len(v.points)%4==0,"Référence incomplète")
        require(a%2==pal%2==0 and a>=8 and pal>=8,"Accès P1")
        compare(p[a:a+len(v.source)],v.source,v.name+" géométrie")
        compare(p[pal:pal+32],v.palette,v.name+" palette")
        for until in (s.projected,s.stop):
            ram=bytearray(0x110000)
            ram[:size]=p
            struct.pack_into(">II",ram,0,s.sp,s.entry)
            regs=[0]*16
            regs[12]=a
            regs[15]=s.sp
            cpu=run(ram,regs,s.entry,until,s.framebuffer,s.stack,s.stack,s.limit)
            if until==s.projected:
                compare(ram[s.framebuffer:s.framebuffer+len(v.points)],v.points,v.name+" projections")
        require(cpu[15]==s.sp,"Pile non restaurée")
        compare(ram[s.framebuffer:s.framebuffer+n],v.pixels,v.name+" raster")
        # Décodage indépendant du générateur de motifs, ordre de lecture matériel.
        out=bytearray(n)
        for k,(tile,) in enumerate(struct.iter_unpack(">H",ram[s.tilemap:s.tilemap+n//32])):
            require(0<tile<4096,v.name+" motif ou palette non valide")
            x,y=divmod(k,s.height//8)
            for dx in range(8):
                start=tile*32+(16,24,0,8)[dx//2]
                for dy in range(8):
                    out[(8*y+dy)*s.width+8*x+dx]=(fix[start+dy]>>(4*(dx%2)))&15
        compare(out,v.pixels,v.name+" sortie FIX")
        result[v.name]=dict(points=len(v.points)//4,pixels=n,tiles=n//64,differences=0)
    require(result,"Aucune vue à vérifier")
    return result

def publish_3d(dest,rom,surface,views):
    dest=Path(dest)
    data=bytes(rom)
    checks=verify(data,surface,views)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        target=Path(tmp)/"candidate.neo"
        target.write_bytes(data)
        report=Path(tmp)/"checks.json"
        report.write_text(json.dumps(checks,indent=2))
        os.replace(report,dest.with_suffix(".3d.json"))
        os.replace(target,dest)
    return checks
