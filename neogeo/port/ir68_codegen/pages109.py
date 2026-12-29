"""Programmation de deux groupes de sprites. Un transfert par VBlank."""
from upload98 import runs

def status(address):
    return 0x8200<address<=0x837d or 0x7000<=address<0x7500

def bridge(pairs,old,limit):
    """Combler de petits trous seulement avec des mots déjà connus, hors SCB1."""
    out=[]
    for a,v in pairs:
        if out:
            prev=out[-1][0]
            if 0<a-prev-1<=limit and prev>=0x7000 and (prev>>9)==(a>>9):
                gap=range(prev+1,a)
                if all(t in old for t in gap):out.extend((t,old[t])for t in gap)
        out.append((a,v))
    return out

def estimate(pairs):
    return 12*len(pairs)+46*len(runs(pairs))

def schedule(frames,palette,size=164,delta=True,limit=17634):
    if not 1<=size<=190:raise ValueError('Taille de page')
    pages=[]
    memory={}
    def append(label,i,p,v):
        cost=1200+estimate(v)+24*len(p)
        if cost>limit:raise ValueError(('VBlank',label,i,cost))
        if len(dict(v))!=len(v):raise ValueError('Écriture en double')
        pages.append((label,i,p,v))
        memory.update(v)
    # Une activation froide efface également les entrées au-delà des deux pages.
    append('cold',-1,palette,[(0x8200+j,0)for j in range(1,382)])
    for base in (0x7000,0x7280):
        append('clear',-1,[],[(base+j,0)for j in range(640)])
    append('zoom',-1,[],[(0x8001+j,4095)for j in range(2*size)])
    for i,words in enumerate(frames):
        off=(i&1)*size
        staged={}
        show={a:0 for a in range(0x8201,0x8201+2*size)}
        show.update({a:0 for a in range(0x7000,0x7500) if memory[a]})
        for a,w in words:
            if 64<=a<64*(size+1):
                staged[a+64*off]=w
            elif 0x8400<a<=0x8400+size:
                staged[a+off]=w
            elif 0x8200<a<=0x8200+size:
                show[a+off]=w
            elif 0x7000<=a<0x7500:show[a]=w
            else:raise ValueError(('Adresse',a))
        hidden=sorted((a,w)for a,w in staged.items()if not delta or memory.get(a)!=w)
        front=sorted((a,w)for a,w in show.items()if not delta or memory.get(a)!=w)
        if delta:
            hidden=bridge(hidden,memory,2)
            front=bridge(front,memory,2)
        assert not any(status(a)for a,_ in hidden) and all(status(a)for a,_ in front)
        # Chercher le point milieu en tenant compte des changements d'adresse.
        low=0;high=len(hidden)
        while high-low>1:
            k=(low+high)//2
            if estimate(hidden[:k])<estimate(hidden[k:]):low=k
            else:high=k
        cut=min((low,high),key=lambda j:max(estimate(hidden[:j]),estimate(hidden[j:])))
        append('prepare',i,[],hidden[:cut])
        append('prepare',i,[],hidden[cut:])
        append('publish',i,[],front)
    return pages

