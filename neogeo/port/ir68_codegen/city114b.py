"""Profil 114B pour une caméra XZ et des surfaces opaques. Liaison stricte."""
from object51 import Object
from reuse105 import assemble
from pathlib import Path
import struct

def compile_city(d):
    obj=Object((d/'urban.o').read_bytes())
    if bytes(obj.contents(obj.names.index('.ir68.city'))) != struct.pack('>7H',114,2,80,50,64,22,20):
        raise ValueError('ABI des surfaces')
    i=obj.names.index('.text.span114b')
    if any(s[1] in (4,9) and s[7]==i for s in obj.sh):
        raise ValueError('relocalisation inattendue')
    raster=assemble(d,'draw',Path(__file__).with_name('city114b.s').read_text())
    return raster,bytes(obj.contents(i))

def validate(blob):
    # Le profil borne la caméra à X dans [-4,6], Z dans [-8,12], Y nul.
    if len(blob)<2 or len(blob)>4096 or len(blob)==2 or 22*int.from_bytes(blob[:2],'big')!=len(blob)-2:
        raise ValueError('taille de scène')
    for words in struct.iter_unpack('>11h',blob[2:]):
        if not(0<=words[8]<=14 and words[9] in (0,1) and words[10] in (0,1,2,5,6,7,8,9,10)):
            raise ValueError('style')
        for k in (0,4):
            a,l,h,z=words[k:k+4]
            if l>h or max(map(abs,(a,l,h)))>474 or not 44<=z<=2039:
                raise ValueError('projection hors domaine')
    return blob
