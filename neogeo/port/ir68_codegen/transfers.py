"""Descripteurs de transferts VRAM statiques. Entrée A1 données, A2 adresse."""
def emit(base,step,words,plan):
    # Le pas vidéo est restauré après chaque groupe.
    group=[]
    if not plan:return group
    if step!=1:group.append(f'move.w #{step},4(a2)')
    prev=0
    for addr,start,n in plan:
        if n<1 or start<prev or start+n>len(words) or addr!=base+step*start:
            raise ValueError('Transfert incohérent')
        if not (1<=step<=32767 and 0<=base<=addr and addr+step*(n-1)<(0x8000 if base<0x8000 else 0x8800)):
            raise ValueError('Adresse VRAM')
        group.append(f'move.w #{addr},(a2)')
        group.extend(f'move.w #{v},(a1)'for v in words[start:start+n])
        prev=start+n
    if step!=1:group.append('move.w #1,4(a2)')
    return group

