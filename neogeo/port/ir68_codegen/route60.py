"""Sélection au moment de la construction. Exclut les sorties non validées."""
import ctypes as C
def choose(lib,plans,cap):
    if not plans:return None
    n=len(plans[0]['samples'])
    if n==0 or any(len(p['samples'])!=n for p in plans):raise ValueError('Mesures non appariées')
    def array(rows,w):
        data=[]
        for r in rows:
            if len(r)!=w or any(type(v)!=int or not 0<=v<2**32 for v in r):
                raise ValueError('Valeur hors domaine')
            data.extend(r)
        return (C.c_uint32*len(data))(*data)
    frames=array((v for p in plans for v in p['samples']),3)
    sizes=array(([p[k]for k in ('rom','ram','gfx','slots','line','closed','valid')]for p in plans),7)
    caps=array([cap],9)
    lib.select60.argtypes=[C.c_void_p,C.c_size_t,C.c_size_t,C.c_void_p,C.c_void_p]
    lib.select60.restype=C.c_int
    index=lib.select60(frames,len(plans),n,sizes,caps)
    if index==-2:raise OverflowError('Coût ou capacité invalide')
    return None if index==-1 else plans[index]['name']

