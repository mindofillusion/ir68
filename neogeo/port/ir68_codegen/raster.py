"""Sélection indépendante par arête à partir des données Rust en lecture seule."""
import struct
def classify(words):
    x,y,a,b,c,d=words
    if not (0<=y<b<d<=200 and all(0<=v<320 for v in (x,a,c))):
        return 0
    return sum(1<<i for i,(dx,dy) in enumerate(((a-x,b-y),(c-x,d-y),(c-a,d-b)))
               if -32<=dx<=31 and 1<=dy<=32)

def compile_static(obj):
    indices=[i for i,name in enumerate(obj.names) if name=='.ir68.triangles']
    if not indices:return None
    if len(indices)!=1:raise ValueError("Une seule table de triangles est attendue")
    ix=indices[0]
    _,ty,flags,_,_,size,_,_,align,_=obj.sh[ix]
    if ty!=1 or flags&5 or not flags&2 or align!=2 or size%12 or not size:
        raise ValueError("Table de triangles mal formée ou modifiable")
    if any(s[1]in(4,9)and s[7]==ix for s in obj.sh):
        raise ValueError("Les coordonnées ne peuvent pas dépendre du lien")
    payload=obj.contents(ix)
    if len(payload)!=size:raise ValueError("Section incomplète")
    return bytes(classify(row)for row in struct.iter_unpack('>6h',payload))

def emit_edge(dx,dy,scratch,table):
    # Le premier élément de la table correspond à dy=1, dx=-32.
    return f"""    move.w {dx},{scratch}
    move.w {dy},{dx}
    lsl.w #6,{dx}
    add.w {scratch},{dx}
    add.w {dx},{dx}
    lea ${table-64:x}.l,a2
    move.w (a2,{dx}.w),{dx}
    ext.l {dx}
    nop
    nop
"""

