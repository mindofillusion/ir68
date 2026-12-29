"""Génération hôte de tables compactes pour ir68_3d::prefix::Atlas."""
import struct

def encode(rows):
    """Prendre des listes de triplets (tuile, Y, X), renvoyer les mots ROM."""
    rows=[tuple(tuple(cmd)for cmd in seq)for seq in rows]
    if not 1<=len(rows)<=65536 or any(len(row)>15 for row in rows):
        raise ValueError('Nombre de clés ou longueur de liste hors limites')
    commands=set(cmd for row in rows for cmd in row)
    if any(len(cmd)!=3 or any(not isinstance(k,int) or k<0 or k>65535 for k in cmd)for cmd in commands):
        raise ValueError('Triplet invalide')
    words=[]
    indices=[]
    for field,capacity in [(0,64),(2,64),(1,8)]:
        values=sorted({cmd[field] for cmd in commands})
        if len(values)>capacity:raise ValueError('Dictionnaire saturé')
        indices.append({v:i for i,v in enumerate(values)})
        words.extend(values+[0]*(capacity-len(values)))
    tile,x,y=indices
    tail={}
    data=[]
    for row in sorted(set(rows)):
        for end in range(1,len(row)+1):
            head=row[:end]
            if head in tail:continue
            if end>1:
                previous=tail[head[:-1]]
                if previous!=len(data)-1:
                    data.append(0x8000|previous)
            a,b,c=head[-1]
            tail[head]=len(data)
            data.append(tile[a]|(x[c]<<6)|(y[b]<<12))
            if len(data)>4096:raise ValueError('Plus de 4096 mots de préfixes')
    words.extend((tail[row]<<4)|len(row) if row else 0 for row in rows)
    return words+data

def binary(rows):
    """Octets de cartouche, poids fort en premier."""
    values=encode(rows)
    return struct.pack('>'+str(len(values))+'H',*values)

