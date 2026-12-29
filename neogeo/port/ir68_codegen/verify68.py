"""Vérification différentielle du code machine. Aucune donnée de jeu requise."""
import ctypes as C
import os,struct,subprocess,tempfile
from pathlib import Path
from functools import lru_cache

class Mismatch(ValueError):
    """Le résultat de compilation ne satisfait pas le contrat de rendu."""

def require(ok,why):
    if not ok: raise Mismatch(why)

@lru_cache(maxsize=1)
def core():
    here=Path(__file__).resolve().parent
    workspace=here.parents[1]
    headers=Path(os.environ.get("IR68_M68K_INCLUDE",workspace/"tmp/core/m68k"))
    cpu=Path(os.environ.get("IR68_M68K_CPU",workspace/"tmp/cpu.o"))
    ops=Path(os.environ.get("IR68_M68K_OPS",workspace/"tmp/bench63/ops.o"))
    with tempfile.TemporaryDirectory() as tmp:
        path=Path(tmp)/"cpu.so"
        subprocess.run([os.environ.get("CC","cc"),"-O2","-fPIC","-shared","-I",headers,
                        here/"verify68.c",cpu,ops,"-lm","-o",path],check=True)
        lib=C.PyDLL(str(path))
    lib.ir68_run.argtypes=[C.c_void_p,C.c_void_p]+[C.c_uint]*5+[C.c_int]
    lib.ir68_run.restype=C.c_uint
    return lib

def run(memory,regs,entry,stop,lo,hi,stack,limit=12000000):
    require(len(memory)==0x110000 and len(regs)==16,"Image CPU incorrecte")
    require(0x100000<=lo<=hi<=stack<=0x10ff00,"Plages de travail incompatibles")
    require(entry!=stop and entry%2==stop%2==0,"Adresses de code non valides")
    buf=(C.c_ubyte*len(memory)).from_buffer(memory)
    out=(C.c_uint*18)(*regs)
    err=core().ir68_run(buf,out,entry,stop,lo,hi,stack,limit)
    require(not err,f"MC68000 à {entry:#x}, rejet {err}, pile ou accès mémoire ou délai")
    return list(out)

def vectors():
    # Deux bornes de chaque bande, centres, coordonnées négatives et
    # changements de réciproque. Pas de corpus extérieur.
    yield 0,[]
    for shift in range(17):
        pts=[]
        for i in [256,257,286,320,383,384,445,510,511]:
            for z in [(i<<6)<<shift,(((i+1)<<6)<<shift)-1]:
                for x,y in [(-z+1,z),(z,-z+1),(-1,0),(z//3,-(z//7))]:
                    pts.append((x,y,z))
        yield shift,pts[:1]
        yield shift,pts

def eval_batch(code,shift,pts):
    rom=bytearray(0x110000)
    sp=0x10ff00
    entry=0x1000
    src=0x20000
    dest=0x100022
    raw=b''.join(struct.pack(">iii",*p) for p in pts)
    rom[entry:entry+len(code)]=code
    rom[0x800:0x80a]=bytes.fromhex("302f0006 c1ef000a 4e75")
    table=struct.pack(">1024h",*(min(32767,8388608//max(1,i)) for i in range(1024)))
    rom[0x4000:0x4800]=table
    rom[src:src+len(raw)]=raw
    struct.pack_into(">II",rom,0,sp,entry)
    struct.pack_into(">5I",rom,sp,0x3000,src,dest,len(pts),shift)
    regs=[0x1098a0+i for i in range(15)]+[sp]
    end=dest+len(pts)*4
    rom[dest:end]=bytes([0xa5])*(end-dest)
    out=run(rom,regs,entry,0x3000,dest,end,sp-512)
    require(out[2:8]==regs[2:8] and out[10:15]==regs[10:15] and out[15]==sp+4,
            "Registre préservé ou pointeur de pile modifié")
    return bytes(rom[dest:end]),out[16]

def verify_batch(original,optimized,cases=None,center=(160,84)):
    before=after=count=trials=0
    for s,pts in (vectors() if cases is None else cases):
        a,c0=eval_batch(original,s,pts)
        b,c1=eval_batch(optimized,s,pts)
        expected=bytearray()
        for x,y,z in pts:
            require(0<=s<=16 and 16384<=z>>s<32768 and -z<x<=z and -z<y<=z,"Lot hors contrat")
            k=min(32767,(1<<23)//(z>>(s+6)))
            expected+=struct.pack(">hh",center[0]+(((x>>s)*k)>>21),center[1]-(((y>>s)*k)>>21))
        require(a==expected==b,f"Projection divergente, bande {s}, taille {len(pts)}")
        count+=len(pts);trials+=1;before+=c0;after+=c1
    require(count>0,"Aucun point comparé")
    return dict(center=center,cases=trials,points=count,cycles_rust=before,cycles_selected=after)

