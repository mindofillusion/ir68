"""Choix de blocs à la construction. Le sélecteur Rust reçoit les mesures appariées."""
import ctypes as C
from dataclasses import dataclass

class Cost(C.Structure):
    _fields_=[('cycles',C.c_uint64),('rom',C.c_uint32),('ram',C.c_uint32),('peak',C.c_uint32)]

@dataclass(frozen=True)
class Plan:
    name:str
    patches:tuple
    rom:int
    ram:int

def layout(name,patches,ram=0):
    # Le banc remplace certains sites à taille constante. Le budget porte
    # sur le contenu additionnel compacté au-delà du segment original.
    spans=sorted((pc,pc+len(raw))for pc,raw in patches)
    if any(b>c for (_,b),(c,_)in zip(spans,spans[1:])):raise ValueError('Chevauchement')
    if any(a<0 or a%2 or b%2 or b>0x30000 or b<=a for a,b in spans):raise ValueError('Section')
    rom=sum(b-a for a,b in spans if a>=0x2d000)
    return Plan(name,tuple(patches),rom,ram)

def choose(lib,records,rom,ram,total=2**64-1,peak=2**32-1):
    if not (0<=rom<2**32 and 0<=ram<2**32 and 0<=total<2**64 and 0<=peak<2**32):
        raise ValueError('Budget hors domaine')
    if not records or len({r['n']for r in records})!=1 or records[0]['n']<=0:
        raise ValueError('Profils non appariés')
    facts=[]
    for r in records:
        if not (0<r['peak']<=r['cycles']<2**64 and r['peak']<2**32 and 0<=r['rom']<2**32 and 0<=r['ram']<2**32):
            raise ValueError('Coût hors domaine')
        facts.append(Cost(*(r[k]for k in ('cycles','rom','ram','peak'))))
    lib.select58.argtypes=[C.POINTER(Cost),C.c_size_t,C.c_uint32,C.c_uint32,C.c_uint64,C.c_uint32]
    lib.select58.restype=C.c_int
    idx=lib.select58((Cost*len(facts))(*facts),len(facts),rom,ram,total,peak)
    return None if idx<0 else records[idx]['name']

