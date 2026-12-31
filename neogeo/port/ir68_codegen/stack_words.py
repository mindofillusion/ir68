"""Détection des pertes d'indice des petites tables locales de mots, LLVM m68k.

Ne modifie aucune instruction. Refuse le motif observé où les initialisations
sont écrites à des adresses de pile fixes et la boucle relit systématiquement
la base non initialisée au lieu de base+indice. Détecte aussi les boucles
d’écriture dont l’adresse de pile reste fixe. Voir stack_words.md.
"""
import re

FN=re.compile(r'^define [^\n@]*@"?([\w.$]+)"?\([^\n]*\n(.*?)^}',re.M|re.S)
VAL=r'(%[\w.$]+)'
LOCAL=re.compile(VAL+r' = alloca \[(\d+) x i8\]')
FIXED=re.compile(VAL+r' = getelementptr (?:inbounds )?i8, ptr '+VAL+r', i32 (\d+)')
INDEX=re.compile(VAL+r' = getelementptr (?:inbounds )?i16, ptr '+VAL+r', i32 '+VAL)
STORE=re.compile(r'store i16 (-?\d+), ptr '+VAL)
IMM=re.compile(r'^\s*move\.([wl])\s+#(-?\d+),\s*\((\d+),\s*%sp\)\s*$',re.M)
READ=re.compile(r'^\s*move\.w\s+\((\d+),\s*%sp\),\s*%d[0-7]\s*$',re.M)
LOOP=re.compile(r'^(\.LBB[\w.]+):\n((?:(?!^\.LBB).)*?^\s*b\w+\s+\1\s*$)',re.M|re.S)

def tables(ir):
    bases={k:(k,0) for k,n in LOCAL.findall(ir) if int(n)<=256}
    if not bases:return
    for v,p,off in FIXED.findall(ir):
        if p in bases:
            name,offset=bases[p]
            bases[v]=(name,offset+int(off))
    init={}
    for val,p in STORE.findall(ir):
        if p in bases:init[bases[p]]=int(val)&65535
    for v,p,idx in INDEX.findall(ir):
        if p not in bases:continue
        if not re.search(r'load i16, ptr '+re.escape(v)+r'(?:,|\n)',ir):continue
        name,off=bases[p]
        words={i:w for (n,i),w in init.items() if n==name}
        if len(words)>=3 and 0 not in words and len(set(words.values()))>=2:
            yield name,idx,words

def check_stack_words(ir,assembly):
    check_word_writes(ir,assembly)
    check_record_indices(ir,assembly)
    check_literal_tables(ir,assembly)
    if 'alloca [' not in ir:return
    for name,body in FN.findall(ir):
        for table,index,init in tables(body):
            start=assembly.find('\n'+name+':')
            if start<0:continue
            end=assembly.find('\n.Lfunc_end',start)
            if end<0:continue
            code=assembly[start:end]
            immediates={}
            for size,val,at in IMM.findall(code):
                pos=int(at)
                if size=='l':
                    immediates[pos]=(int(val)>>16)&65535
                    pos+=2
                immediates[pos]=int(val)&65535
            if len(immediates)<len(init):continue
            for _,loop in LOOP.findall(code):
                for at in READ.findall(loop):
                    slot=int(at)
                    if not all(immediates.get(slot+k)==w for k,w in init.items()):continue
                    if re.search(r',\s*\((?:'+str(slot)+'|'+str(slot-2)+r'),\s*%sp\)',code):continue
                    if re.search(r'(?:lea|pea)\s+[^\n]*%sp|move\.l\s+%sp,',code):continue
                    raise ValueError(f'IR68 m68k {name} : indice {index} de {table} absent, '
                                     f'lecture fixe de ({slot},%sp) dans la boucle. '
                                     'Placer la table de mots en static ou utiliser des constantes explicites.')

# Cas sans boucle, une table entièrement initialisée et une lecture dynamique.
# Les valeurs immédiates sont rapprochées par octets en ordre 68000.
IMM_BLOCK=re.compile(r'^[ \t]*move\.([bwl])\s+#(-?\d+),\s*\((\d+),\s*%sp\)[ \t]*$')
READ_BLOCK=re.compile(r'^[ \t]*move\.([bw])\s+\((\d+),\s*%sp\),\s*%[ad][0-7][ \t]*$')
FETCH=re.compile(VAL+r' = getelementptr (?:inbounds )?i(8|16), ptr '+VAL+r', i32 '+VAL)
LITERAL=re.compile(r'store i(8|16) (-?\d+), ptr '+VAL)

def literal_tables(body):
    if 'alloca [' not in body:return
    locs={k:int(n) for k,n in LOCAL.findall(body) if 4<=int(n)<=256}
    offsets={k:(k,0) for k in locs}
    for v,p,off in FIXED.findall(body):
        if p in locs:offsets[v]=(p,int(off))
    data={k:{} for k in locs}
    for width,value,dst in LITERAL.findall(body):
        if dst not in offsets:continue
        k,at=offsets[dst]
        width=int(width)//8
        for i in range(width):
            data[k][at+i]=(int(value)>>(8*(width-i-1)))&255
    for v,bits,p,idx in FETCH.findall(body):
        if p not in locs or len(data[p])!=locs[p]:continue
        if not re.search(r'load i'+bits+', ptr '+re.escape(v)+r'(?:,|\n)',body):continue
        if set(data[p])!=set(range(locs[p])):continue
        b=bytes(data[p][i] for i in range(locs[p]))
        step=int(bits)//8
        if len(set(b[i:i+step] for i in range(0,len(b),step)))<3:continue
        yield p,idx,('b' if step==1 else 'w'),b

def check_literal_tables(ir,assembly):
    if 'alloca [' not in ir:return
    for name,body in FN.findall(ir):
        candidates=list(literal_tables(body))
        if not candidates:continue
        code=re.search('^'+re.escape(name)+r':\n(.*?)^\.Lfunc_end',assembly,re.M|re.S)
        if not code:continue
        if re.search(r'(?:lea|pea)\s+[^\n]*%sp|move\.l\s+%sp,|%sp,\s*%[ad]',code[1]):continue
        pending={}
        for line in code[1].splitlines():
            write=IMM_BLOCK.fullmatch(line)
            if write:
                kind,val,off=write.groups()
                n={'b':1,'w':2,'l':4}[kind]
                for i in range(n):
                    pending[int(off)+i]=(int(val)>>(8*(n-1-i)))&255
                continue
            read=READ_BLOCK.fullmatch(line)
            if read:
                width,off=read.groups()
                for var,index,kind,b in candidates:
                    if kind==width and all(pending.get(int(off)+i)==x for i,x in enumerate(b)):
                        raise ValueError(f'IR68 m68k {name} : indice {index} de {var} absent après initialisation '
                                         f'de {len(b)} octets, lecture fixe de ({off},%sp). Utiliser une table static.')
            pending.clear()


# Écritures de mots consécutifs rabattues sur un seul emplacement de pile.
# Deux formes de fin de boucle, borne immédiate ou longueur en registre.
FIXED_WRITE = re.compile(
    r'^(?P<label>\.LBB[\w.]+):\n'
    r'[ \t]+move\.w[ \t]+(?P<data>%d[0-7]),[ \t]*\((?P<slot>\d+),[ \t]*%sp\)\n'
    r'(?:[ \t]+add\.w[ \t]+#(?P<step>-?\d+),[ \t]*(?P=data)\n)?'
    r'[ \t]+add\.l[ \t]+#2,[ \t]*(?P<index>%d[0-7])\n'
    r'[ \t]+move\.l[ \t]+(?P<left>%d[0-7]),[ \t]*(?P<temp>%d[0-7])\n'
    r'[ \t]+sub\.l[ \t]+(?P<right>#\d+|%d[0-7]),[ \t]*(?P=temp)\n'
    r'[ \t]+bne[ \t]+(?P=label)[ \t]*$', re.M)

def word_writes(body):
    """Reconnaître uniquement des boucles simples à un store non volatile."""
    local = {var:int(n) for var,n in LOCAL.findall(body) if 4<=int(n)<=256}
    if not local:
        return
    for block in body.split('\n\n'):
        label = re.match(r'([\w.$]+):',block)
        if not label or 'store i16 %' not in block:
            continue
        back = '%'+label[1]
        branch = re.search(r'br i1 '+VAL+r', label [^,\n]+, label '+re.escape(back)+r'(?:,|$)',block,re.M)
        if not branch or len(re.findall(r'^\s*store ',block,re.M))!=1:
            continue
        defs = dict(re.findall(r'^  '+VAL+r' = (.+)$',block,re.M))
        store = re.search(r'store i16 '+VAL+r', ptr '+VAL+r'(?:,|$)',block,re.M)
        if not store:
            continue
        value,dst = store.groups()
        compare = re.fullmatch(r'icmp eq (ptr|i32) '+VAL+r', (%[\w.$]+|\d+)',defs.get(branch[1],''))
        if not compare:
            continue
        kind,nxt,limit = compare.groups()
        # Une valeur de remplissage est invariante. Une progression de X
        # revient par un phi i16 alimenté par l'addition du même bloc.
        step = None
        if value in defs:
            phi = defs[value]
            if not phi.startswith('phi i16 '):
                continue
            update = re.search(r'\[ '+VAL+r', '+re.escape(back)+r' \]',phi)
            if not update:
                continue
            add = re.fullmatch(r'add i16 '+re.escape(value)+r', (-?\d+)',defs.get(update[1],''))
            if not add:
                continue
            step = int(add[1])
        if kind=='ptr':
            if defs.get(nxt) != 'getelementptr inbounds i8, ptr '+dst+', i32 2':
                continue
            phi = defs.get(dst,'')
            origin = re.fullmatch(r'phi ptr \[ '+re.escape(nxt)+r', '+re.escape(back)+
                                  r' \], \[ '+VAL+r', %[\w.$]+ \]',phi)
            if origin and origin[1] in local and limit.startswith('%'):
                yield origin[1],dst,step,None
            continue
        gep = re.fullmatch(r'getelementptr inbounds i(8|16), ptr '+VAL+r', i32 '+VAL,defs.get(dst,''))
        if not gep or gep[2] not in local or not limit.isdigit():
            continue
        bits,base,index = gep.groups()
        scale = int(bits)//8
        phi = defs.get(index,'')
        if not phi.startswith('phi i32 ') or '[ '+nxt+', '+back+' ]' not in phi:
            continue
        if not re.fullmatch(r'add (?:nuw )?(?:nsw )?i32 '+re.escape(index)+', '+str(2//scale),
                            defs.get(nxt,'')):
            continue
        if int(limit)*scale==local[base]:
            yield base,index,step,local[base]

def assembly_symbol(assembly,position):
    """Dernier symbole non local, sans franchir une fin de fonction."""
    start = max(0,assembly.rfind('\n.Lfunc_end',0,position))
    names = re.findall(r'^([A-Za-z_$][\w.$]*):$',assembly[start:position],re.M)
    return names[-1] if names else None

def check_word_writes(ir,assembly):
    if 'alloca [' not in ir or 'store i16 %' not in ir:
        return
    matches = list(FIXED_WRITE.finditer(assembly))
    if not matches:
        return
    funcs = dict(FN.findall(ir))
    for loop in matches:
        data,idx,tmp = loop['data'],loop['index'],loop['temp']
        if len({data,idx,tmp})!=3:
            continue
        left,right = loop['left'],loop['right']
        if left==idx and right.startswith('#'):
            bound = int(right[1:])
        elif right==idx and left not in (data,idx,tmp):
            bound = None
        else:
            continue
        name = assembly_symbol(assembly,loop.start())
        if name not in funcs:
            continue
        step = int(loop['step']) if loop['step'] is not None else None
        for base,index,delta,end in word_writes(funcs.get(name,'')):
            if (delta,end)==(step,bound):
                raise ValueError(f"IR68 m68k {name}, indice {index} de {base} absent, "
                                 f"écriture fixe en ({loop['slot']},%sp) dans {loop['label']}. "
                                 "Passer le tampon à une fonction non intégrée et examiner l'assembleur.")


# Petites tables locales de structures de quatre mots. Deux parcours doivent
# se recouper, initialisation par constante et copie vers un argument local.
_RECORD_TYPE = r'(%(?:"[^"\n]+"|[\w.$]+))'
_RECORD_LAYOUT = re.compile(r'^'+_RECORD_TYPE+r' = type \{ i16, i16, i16, i16 \}$',re.M)
_RECORD_GEP = re.compile(VAL+r' = getelementptr inbounds '+_RECORD_TYPE+
                         r', ptr '+VAL+r', i32 '+VAL+r'$',re.M)

def record_tables(body,layouts):
    """Rapprocher les deux boucles par allocation, disposition et taille."""
    slots = {key:int(n) for key,n in LOCAL.findall(body)}
    if 8 not in slots.values():
        return
    constants = {}
    for block in body.split('\n\n'):
        head = re.match(r'([\w.$]+):',block)
        if not head or 'getelementptr inbounds %' not in block:
            continue
        back = '%'+head[1]
        branch = re.search(r'br i1 '+VAL+r', label [^,\n]+, label '+re.escape(back)+r'(?:,|$)',block,re.M)
        if not branch:
            continue
        defs = dict(re.findall(r'^  '+VAL+r' = (.+)$',block,re.M))
        exit_test = re.fullmatch(r'icmp eq i32 '+VAL+r', (\d+)',defs.get(branch[1],''))
        if not exit_test:
            continue
        nxt = exit_test[1]
        size = 8*int(exit_test[2])
        if not 16<=size<=256:
            continue
        for address,layout,base,index in _RECORD_GEP.findall(block):
            if layout not in layouts or slots.get(base)!=size:
                continue
            phi = defs.get(index,'')
            if not re.fullmatch(r'phi i32 \[ 0, %[\w.$]+ \], \[ '+re.escape(nxt)+
                                r', '+re.escape(back)+r' \]',phi):
                continue
            if not re.fullmatch(r'add (?:nuw )?(?:nsw )?i32 '+re.escape(index)+r', 1',defs.get(nxt,'')):
                continue
            key = (base,layout,size)
            write = re.search(r'store i64 (-?\d+), ptr '+re.escape(address)+r'(?:,|$)',block,re.M)
            if write:
                constants[key] = int(write[1]) & ((1<<64)-1)
                continue
            if key not in constants:
                continue
            copy = re.search(VAL+r' = load i64, ptr '+re.escape(address)+
                             r', [^\n]+\n  store i64 \1, ptr '+VAL+r'(?:,|$)',block,re.M)
            if copy and slots.get(copy[2])==8:
                yield base,index,size,constants[key]

# Les deux écritures immédiates sont dans l'ordre des adresses croissantes.
# Au moment du passage de l'argument, le backend copie le bas en premier.
_RECORD_TAIL = (
    r'[ \t]+add\.l[ \t]+#8,[ \t]*(?P<idx>%d[0-7])\n'
    r'[ \t]+move\.l[ \t]+(?P=idx),[ \t]*(?P<tmp>%d[0-7])\n'
    r'[ \t]+sub\.l[ \t]+#(?P<size>\d+),[ \t]*(?P=tmp)\n'
    r'[ \t]+bne[ \t]+(?P=label)[ \t]*$')
_RECORD_FILL = re.compile(
    r'^(?P<label>\.LBB[\w.]+):\n'
    r'[ \t]+move\.l[ \t]+#(?P<hi>-?\d+),[ \t]*\((?P<base>\d+),[ \t]*%sp\)\n'
    r'[ \t]+move\.l[ \t]+#(?P<lo>-?\d+),[ \t]*\((?P<other>\d+),[ \t]*%sp\)\n'
    +_RECORD_TAIL,re.M)
_RECORD_COPY = re.compile(
    r'^(?P<label>\.LBB[\w.]+):\n'
    r'[ \t]+move\.l[ \t]+\((?P<other>\d+),[ \t]*%sp\),[ \t]*\((?P<low>\d+),[ \t]*%sp\)\n'
    r'[ \t]+move\.l[ \t]+\((?P<base>\d+),[ \t]*%sp\),[ \t]*\((?P<dst>\d+),[ \t]*%sp\)\n'
    r'(?:[ \t]+(?:move|and)\.l[ \t]+[^\n]+\n){1,12}'
    r'[ \t]+jsr[ \t]+[^\n]+\n'
    r'[ \t]+add\.w[ \t]+#1,[ \t]*%d[0-7]\n'
    r'[ \t]+add\.l[ \t]+#\d+,[ \t]*%d[0-7]\n'
    +_RECORD_TAIL,re.M)

def check_record_indices(ir,assembly):
    if 'store i64 ' not in ir or 'load i64,' not in ir:
        return
    layouts = set(_RECORD_LAYOUT.findall(ir))
    if not layouts:
        return
    funcs = dict(FN.findall(ir))
    for fill in _RECORD_FILL.finditer(assembly):
        base,size = int(fill['base']),int(fill['size'])
        if fill['idx']==fill['tmp'] or int(fill['other'])!=base+4:
            continue
        name = assembly_symbol(assembly,fill.start())
        if name not in funcs:
            continue
        end = assembly.find('\n.Lfunc_end',fill.end())
        if end<0:
            continue
        literal = ((int(fill['hi']) & 0xffffffff)<<32) | (int(fill['lo']) & 0xffffffff)
        for var,idx,n,value in record_tables(funcs[name],layouts):
            if (n,value)!=(size,literal):
                continue
            for copy in _RECORD_COPY.finditer(assembly,fill.end(),end):
                if assembly_symbol(assembly,copy.start())!=name:
                    continue
                dst = int(copy['dst'])
                if copy['idx']==copy['tmp'] or copy['label']==fill['label']:
                    continue
                if int(copy['size'])!=size or int(copy['base'])!=base or int(copy['other'])!=base+4:
                    continue
                if int(copy['low'])!=dst+4 or (dst < base+size and dst+8 > base):
                    continue
                raise ValueError(f"IR68 m68k {name}, indice {idx} de {var} absent, "
                                 f"structure de 8 octets fixe en ({base},%sp) dans "
                                 f"{fill['label']} et {copy['label']}. "
                                 "Séparer les champs ou emprunter le tableau.")



def repeated_words(asm, ir):
    """Réparer les deux MOVE.L fixes d'un remplissage local de quatre mots."""
    from bool68 import VERSION
    if VERSION not in asm or 'target triple = "m68k-unknown-linux-gnu"' not in ir:
        return asm, []
    layouts = set(_RECORD_LAYOUT.findall(ir))
    if not layouts or 'repeat_loop_body' not in ir:
        return asm, []
    funcs = dict(FN.findall(ir))
    sites = []

    def repair(fill):
        base, size = int(fill['base']), int(fill['size'])
        reg = fill['idx']
        name = assembly_symbol(asm, fill.start())
        if (name not in funcs or reg == fill['tmp'] or int(fill['other']) != base + 4
                or size < 16 or size > 256 or size % 8 or base % 2):
            return fill[0]
        start = asm.rfind('\n' + name + ':', 0, fill.start())
        end = asm.find('\n.Lfunc_end', fill.end())
        pre = asm[start:fill.start()]
        frame = re.match(r'\n[\w.$]+:\n\s*suba\.l\s+#(\d+),\s*%sp\n', pre)
        if (not frame or base + size > int(frame[1]) or end < 0
                or not re.search(r'\bmoveq\s+#0,\s*'+reg+r'\n\Z', pre)
                or asm[start:end].count(fill['label']+'\n') != 1
                or not re.search(r'\blea\s+\('+str(base)+r',%sp\),', asm[fill.end():end])):
            return fill[0]
        words = [(int(fill[k]) >> shift) & 65535 for k in ('hi','lo') for shift in (16,0)]
        slots = {key:int(n) for key,n in LOCAL.findall(funcs[name])}
        for block in funcs[name].split('\n\n'):
            head = re.match(r'(repeat_loop_body\d*):', block)
            fields = _RECORD_GEP.findall(block)
            if not head or len(fields) != 1:
                continue
            ptr, layout, var, idx = fields[0]
            if layout not in layouts or slots.get(var) != size:
                continue
            step = re.search(VAL+r' = add (?:nuw )?(?:nsw )?i32 '+re.escape(idx)+r', 1\n', block)
            if not step:
                continue
            label = '%'+head[1]
            phi = re.escape(idx)+r' = phi i32 \[ 0, %[^\n]+? \], \[ '+re.escape(step[1])+', '+label+r' \]'
            stop = re.search(VAL+r' = icmp eq i32 '+re.escape(step[1])+', '+str(size//8)+r'\n',block)
            if not re.search(phi,block) or not stop or not re.search(
                    r'br i1 '+re.escape(stop[1])+r', label %[^,\n]+, label '+label+r'$',block):
                continue
            offsets = {p:int(i) for p,b,i in FIXED.findall(block) if b == ptr}
            offsets[ptr] = 0
            values = [(offsets.get(p),int(w)&65535) for w,p in STORE.findall(block)]
            if values != list(zip((0,2,4,6),words)):
                continue
            # Le 68000 limite le déplacement indexé à huit bits signés.
            if base+4 > 127:
                raise ValueError(f"IR68 m68k {name}, tableau {var} hors déplacement indexé, utiliser une table statique")
            sites.append(dict(function=name, table=var, register=reg, offset=base, size=size))
            return fill[0].replace('%sp)', '%sp,'+reg+')')
        return fill[0]

    return _RECORD_FILL.sub(repair, asm), sites
