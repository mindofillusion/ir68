"""Abaissement pour le 68000, commun au jeu et au banc de comparaison."""
from pathlib import Path
import struct
def setup(d,s):
    data=Path('d3/secteurs.bin').read_bytes()
    def w(i):return struct.unpack_from('>H',data,i)[0]
    table=bytearray(2048)
    for i in range(47):
        x,y=struct.unpack_from('>HH',data,766+4*i)
        j=2*((64*x+y)%1024)
        assert not any(table[j:j+2])
        struct.pack_into('>H',table,j,len(table))
        a,b=w(954+2*i)//2,w(956+2*i)//2
        table+=struct.pack('>4H',x,y,a,b-a)
        for k in range(a,b):table+=data[4*k:4*k+4]+data[468+k*2:470+k*2]
    assert len(table)==3126
    (d/'fast.bin').write_bytes(table+data[702:766]+data[1050:])
    (d/'sector.s').write_bytes(Path('port/ir68_3d/tools/sector.s').read_bytes())
    elf=Path('console/elf68.py').read_text()
    elf=elf.replace("'ir68_mul16','__mulsi3'","'ir68_sector','ir68_mul16','__mulsi3'").replace("{'ir68_mul16':0x800","{'ir68_sector':0x900,'ir68_mul16':0x800")
    assert elf.count('ir68_sector')==2
    (d/'elf68.py').write_text(elf)
    s=s.replace('    dcb.b $1000-*,0','    include "sector.s"\n    dcb.b $1000-*,0')
    return s+"""
    even
lookup32:
    incbin "fast.bin"
traits32 equ lookup32+3126
perturb32 equ traits32+64
grid32 equ perturb32+256
"""
