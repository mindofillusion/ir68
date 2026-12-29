"""Génération hôte de tables compactes pour ir68_3d::pairs::Atlas."""
import struct

def encode(rows):
    """Prendre des listes de triplets (tuile, Y, X), renvoyer les mots ROM."""
    rows=[tuple(tuple(cmd)for cmd in seq)for seq in rows]
    if not 1<=len(rows)<=65536 or any(len(row)>15 for row in rows):
        raise ValueError('Nombre de clés ou longueur de liste hors limites')
    commands=set(cmd for row in rows for cmd in row)
    if any(len(cmd)!=3 or any(not isinstance(k,int) or k<0 or k>65535 for k in cmd)for cmd in commands):
        raise ValueError('Triplet invalide')
    pairs=sorted(set((a,b)for a,b,c in commands))
    xs=sorted(set(c for a,b,c in commands))
    if len(pairs)>128 or len(xs)>128:raise ValueError('Dictionnaire saturé')
    words=[v for p in pairs for v in p]+[0]*(256-len(pairs)*2)+xs+[0]*(128-len(xs))
    pair={p:2*i for i,p in enumerate(pairs)}
    x={v:i for i,v in enumerate(xs)}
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
            data.append(pair[a,b]|(x[c]<<8))
            if len(data)>4096:raise ValueError('Plus de 4096 mots de préfixes')
    words.extend((tail[row]<<4)|len(row) if row else 0 for row in rows)
    return words+data

def binary(rows):
    """Octets de cartouche, poids fort en premier."""
    values=encode(rows)
    return struct.pack('>'+str(len(values))+'H',*values)

