"""Les copies de registre de LLVM 19 détruisent le CCR du M68000.
Décider la branche immédiatement, puis exécuter les copies sur chaque chemin.
Réservé aux séquences du backend Rust, sans étiquette entre test et branche.
"""
from pathlib import Path
import re,subprocess,os,tempfile
from object51 import Object
from verify68 import require
from batch114t import PRE,END

_REGS = r'%[ad][0-7](?:[/-]%[ad][0-7])*'

def _registers(group):
    """Développer une liste MOVEM pour le contrôle et la réécriture."""
    regs = []
    for part in group.split('/'):
        if '-' in part:
            a, b = part.split('-')
            regs.extend(a[:2]+str(i) for i in range(int(a[2]), int(b[2])+1))
        else:
            regs.append(part)
    return regs

def _mixed_slots_to_keep(code, conflicts, byte_end):
    """Conserver une case octet/long si son voisin part déjà en zone privée."""
    # Les sauvegardes longues sans réemploi restent prioritaires. Ne jamais
    # fonder deux décisions de conservation sur le départ l'une de l'autre.
    moved = set(conflicts).difference(byte_end)
    candidates = {k for k in conflicts if k in byte_end and k+2 in moved}
    if not candidates:
        return set()
    # Prouver l'absence de tout autre accès aux quatre octets conservés.
    # Une adresse empruntée, un index ou une instruction non reconnue rend
    # la preuve locale insuffisante. Garder alors la séparation initiale.
    for line in code.splitlines():
        if '%sp' not in line:
            continue
        if re.fullmatch(r'\s*(?:add|sub)a\.l\s+#\d+,\s*%sp\s*', line):
            continue
        access = re.fullmatch(
            r'\s*(movem\.l|move\.[bwl])\s+(?:([^,]+),\s*)?'
            r'\((?:(\d+),)?%sp\)(?:,\s*([^,]+))?\s*', line)
        if not access:
            return set()
        op, src, offset, dst = access.groups()
        operand = src or dst or ''
        if '%sp' in operand or not operand:
            return set()
        start = int(offset or 0)
        width = 4
        if op == 'movem.l':
            if not re.fullmatch(_REGS, operand):
                return set()
            # Un groupe peut couvrir plusieurs cases, même si son premier
            # déplacement est extérieur à la case examinée.
            width = 4 * len(_registers(operand))
            if width == 4 and offset and (start in moved or start in candidates):
                continue
        elif op == 'move.b' and offset and start in candidates:
            continue
        candidates = {k for k in candidates if k+4 <= start or k >= start+width}
    return candidates

def spills(text):
    """Séparer les sauvegardes MOVEM.L que LLVM place à deux octets d'écart."""
    changes=[]
    def rewrite(m):
        code=m[0]
        if 'movem.l' not in code:return code
        slot=re.compile(r'\((\d+),%sp\)')
        sizes={}
        others=set()
        occupied=set()
        # Une adresse locale passée par LEA reste vivante à travers un appel.
        # Un mot y est parfois écrasé par la sauvegarde longue deux octets avant.
        addressed={int(k) for k in re.findall(r'(?m)^\s*lea\s+\((\d+),%sp\),\s*%a[0-6]',code)}
        byte_end={}
        first_spill={}
        for order,line in enumerate(code.splitlines()):
            pos=slot.search(line)
            if not pos:continue
            n=int(pos[1])
            if re.match(r'^\s*movem\.l\s+',line) and '/' not in line and '-' not in line:
                first_spill.setdefault(n,order)
                sizes.setdefault(n,set()).add('save' if line.rstrip().endswith('%sp)') else 'load')
            else:
                # LLVM réutilise parfois le début de la case pour un octet
                # temporaire avant les sauvegardes. Déplacer tous ces accès
                # ensemble, seulement si le dernier MOVE.B précède le MOVEM.
                if re.fullmatch(r'\s*move\.b\s+(?:%d[0-7],\s*\(\d+,%sp\)|\(\d+,%sp\),\s*%d[0-7])\s*',line):
                    byte_end[n]=order
                else:
                    others.add(n)
                # Un octet local ou le bloc de registres de fonction peut
                # suivre une réservation de deux octets élargie en MOVEM.L.
                if re.match(r'^\s*(?:move\.b|movem\.l)\s+%',line) and line.rstrip().endswith('%sp)'):
                    occupied.add(n)
                if n in addressed and re.match(r'^\s*move\.w\s+%d[0-7],',line):
                    occupied.add(n)
        conflicts=[n for n in sizes if (n+2 in sizes or n+2 in occupied) and n not in others
                   and len(sizes[n])==2 and byte_end.get(n,-1)<first_spill[n]]
        if not conflicts:return code
        keep = _mixed_slots_to_keep(code, conflicts, byte_end)
        conflicts = [k for k in conflicts if k not in keep]
        n=int(m[1])
        require(not re.search(r'-\(%sp\)|\(%sp\)\+|^\s*(?:add|sub)a?\.[wl]\s+[^#].*,\s*%sp\s*$',code,re.M),"Pile dynamique non gérée")
        require(all(0<=k<n-2 for k in conflicts),"Emplacement de pile incompatible")
        slots={k:n+4*i for i,k in enumerate(sorted(conflicts))}
        delta=len(slots)*4
        require(n+delta<32760,"Pile hors plage")
        changes.extend(conflicts)
        def fix(p):
            k=int(p[1])
            return f"({slots.get(k,k+delta if k>=n else k)},%sp)"
        # Une restauration groupée peut inclure en deuxième position
        # un mot déplacé. Expliciter alors les accès avant la translation.
        def grouped(m):
            start=int(m['off'])
            regs=_registers(m['regs'])
            if len(regs)<2 or not any(start+4*i in slots for i in range(len(regs))):return m[0]
            entries=[]
            for i,reg in enumerate(regs):
                args=[f"({start+4*i},%sp)",reg]
                if m.start('regs')<m.start('off'):args.reverse()
                entries.append("    movem.l "+", ".join(args))
            return "\n".join(entries)
        multi=rf'(?P<regs>{_REGS})'
        frame=r'\((?P<off>\d+),%sp\)'
        for args in (multi+r',\s*'+frame,frame+r',\s*'+multi):
            code=re.sub(r'^[ \t]*movem\.l[ \t]+'+args+r'[ \t]*$',grouped,code,flags=re.M)
        code=slot.sub(fix,code)
        code,times=re.subn(r'((?:add|sub)a\.l\s+#)'+str(n)+r'(,\s*%sp)',lambda p:p[1]+str(n+delta)+p[2],code)
        require(times>=2,"Épilogue de pile absent")
        return code
    updated=re.sub(r'^\s*suba\.l\s+#(\d+),\s*%sp\s*\n.*?(?=^\.Lfunc_end\d+:)',rewrite,text,flags=re.S|re.M)
    return updated,changes

def protect(text):
    result=[]
    branches=[]
    # Min et max non signés issus d'une même soustraction. Les deux
    # affectations du maximum écrasent C. Les opérandes encore intacts
    # permettent de rétablir les indicateurs sur les deux chemins.
    extrema=re.compile(
        r'^[ \t]+move\.(?P<w>[bwl])[ \t]+(?P<a>%d[0-7]),[ \t]*(?P<t>%d[0-7])\n'
        r'[ \t]+sub\.(?P=w)[ \t]+(?P<b>%d[0-7]),[ \t]*(?P=t)\n'
        r'[ \t]+move\.(?P=w)[ \t]+(?P=a),[ \t]*(?P<mx>%d[0-7])\n'
        r'(?P<reloads>(?:[ \t]+move\.[bwl][ \t]+\(\d+,%sp\),[ \t]*%d[0-7]\n){0,4})'
        r'[ \t]+bhi[ \t]+(?P<join>\.LBB\w+)\n'
        r'[ \t]+move\.(?P=w)[ \t]+(?P=b),[ \t]*(?P=mx)\n'
        r'(?P=join):\n(?=[ \t]+bcs[ \t]+\.LBB\w+\n)',re.M)
    def compare_again(m):
        if any(m[k] in (m['a'],m['b']) for k in ('t','mx')):return m[0]
        # Une restauration de pile peut s'intercaler dans le choix du
        # maximum. Répéter CMP uniquement si les deux sources sont intactes.
        if any(d in (m['a'],m['b'],m['mx']) for d in re.findall(r'%d[0-7]',m['reloads'])):return m[0]
        if len(re.findall(re.escape(m['join'])+r'\b',text))!=2:return m[0]
        branches.append(text.count("\n",0,m.start())+1)
        return m[0]+f"    cmp.{m['w']} {m['b']}, {m['a']}\n"
    text=extrema.sub(compare_again,text)
    # Si un second Bcc réutilise la même condition au point de jonction,
    # la branche non prise doit rester non prise malgré les MOVE de copie.
    chain=re.compile(r'^(?P<first>[ \t]+(?P<cc>b(?:eq|ne|lt|ge|le|gt|cs|cc|hi|ls))[ \t]+(?P<label>\.LBB\w+)\n)(?P<copies>(?:[ \t]+move(?:\.[bwl]|q)[ \t]+[^\n]+\n)+)(?P<tail>(?P=label):\n[ \t]+(?P=cc)[ \t]+\.LBB\w+\n)',re.M)
    def keep_condition(m):
        end=m['label']+'_unchanged'
        branches.append(text.count("\n",0,m.start())+1)
        return m['first']+m['copies']+'    bra '+end+'\n'+m['tail']+end+':\n'
    text=chain.sub(keep_condition,text)
    # Le bloc de jonction dépend encore du CMP précédant BMI. Une copie
    # MOVE.W au début du bloc écrase Z. Répéter CMP si son opérande reste intact.
    join=re.compile(r'^(?P<cmp>[ \t]+cmpi\.w[ \t]+#0,\s*(?P<reg>%d\d)\n)[ \t]+bmi[ \t]+(?P<target>\.LBB\w+)\n[ \t]+move\.l[ \t]+%d\d,\s*%a\d\n[ \t]+movem\.l[ \t]+%d\d,\s*\(\d+,%sp\)\n(?P=target):\n[ \t]+move\.w[ \t]+%d\d,\s*(?P<dst>%d\d)\n(?=[ \t]+beq[ \t]+\.LBB)',re.M)
    def repeat(m):
        if m['reg']==m['dst'] or len(re.findall(re.escape(m['target'])+r'\b',text))!=2:return m[0]
        branches.append(text.count("\n",0,m.start())+1)
        return m[0]+m['cmp']
    text=join.sub(repeat,text)
    # Le backend 19.1.7 de cette édition inverse Z pour le BTST dynamique.
    # Restreindre la correction au producteur et au couple exacts du test.
    if 'rustc version 1.85.1 (4eb161250 2025-03-15)' in text:
        def invert(m):
            branches.append(text.count("\n",0,m.start())+2)
            return m[1]+('beq' if m[2]=='bne' else 'bne')
        # Une copie de registre peut séparer BTST et son saut. Inverser
        # la condition avant de déplacer le saut en amont de ces copies.
        text=re.sub(r'^([ \t]+btst[ \t]+%d[0-7],[ \t]*%d[0-7][ \t]*\n(?:[ \t]+move\.[bwl][ \t]+%[da][0-7],[ \t]*%d[0-7][ \t]*\n){0,4}[ \t]+)(beq|bne)(?=[ \t]+\.LBB)',invert,text,flags=re.M)
    lines=text.splitlines()

    for i,line in enumerate(lines):
        match=re.fullmatch(r'\s*(b(?:cs|cc|lt|ge|le|gt|lo|hi|ls|eq|ne|mi|pl))\s+(\.LBB\w+)\s*',line)
        if match:
            start=i
            # Les rechargements de pile MOVEM.L préservent les indicateurs.
            # Un MOVE avant cette queue les a déjà détruits. Les recopier
            # sur chaque chemin, dans l'ordre et sans toucher à la pile.
            while start and re.fullmatch(r'\s*movem\.l\s+\(\d+,%sp\),\s*%[da][0-7]\s*',lines[start-1]):
                start-=1
            copies_end=start
            while start and re.match(r'^\s*move(?:\.[bwl]|q)\s+',lines[start-1]):
                start-=1
            # MOVEM sauvegarde ou recharge un registre sans modifier CCR.
            # Une copie MOVE peut suivre la sauvegarde et détruire la retenue.
            if start<copies_end:
                j=start
                while j and re.fullmatch(r'\s*movem\.l\s+(?:\(\d+,%sp\),\s*%[da][0-7]|%[da][0-7],\s*\(\d+,%sp\))\s*',lines[j-1]):
                    j-=1
                if j and re.match(r'^\s*(?:cmpi?|sub)\.[bwl]\s+',lines[j-1]):
                    start=j
            # Compteur de boucle décrémenté par ADD #-1. Une copie de
            # registre entre le calcul et BNE remplace Z par celui de la
            # donnée copiée. Limiter le rétablissement au retour arrière
            # dont le compteur est encore intact et n'est pas réaffecté.
            if start and start<copies_end and match[1]=='bne':
                dec=re.fullmatch(r'\s*add\.([bwl])\s+#-1,\s*(%d[0-7])\s*',lines[start-1])
                if dec and match[2]+':' in lines[max(0,start-128):start-1]:
                    regs=[re.fullmatch(r'\s*move\.[bwl]\s+%[da][0-7],\s*(%d[0-7])\s*',v) for v in lines[start:i]]
                    if all(r and r[1]!=dec[2] for r in regs):
                        result.append(f'    tst.{dec[1]} {dec[2]}')
                        branches.append(i+1)
                        result.append(line)
                        continue
            if (start<copies_end and start and any(not re.search(r',\s*%a\d\s*$',v) for v in lines[start:copies_end] if not v.lstrip().startswith('movem.'))
                and re.match(r'^\s*(?:sub\.[bwl]|cmpi?\.[bwl]|btst)\s+',lines[start-1])):
                branches.append(i+1)
                label=".Lir68_ccr_"+str(i)
                del result[-(i-start):]
                result += ["    "+match[1]+" "+label]+lines[start:i]+["    bra "+label+"_end",label+":"]
                result += lines[start:i]+["    bra "+match[2],label+"_end:"]
                continue
        result.append(line)
    return "\n".join(result)+"\n",branches

def scene_2d(ir,args=()):
    """Sélection des modules Rust 2D, y compris sans symbole 3D résiduel."""
    if 'ir68_2d' in ir and re.search(
            r'(?:\bir68_2d::|@"?_ZN7ir68_2d\d|^source_filename = "ir68_2d[."]|'
            r'^; ModuleID = \x27ir68_2d[.\x27])',ir,re.M):
        return True
    for i,arg in enumerate(args):
        option,sep,value=arg.partition('=')
        if option not in ('--extern','--crate-name'):continue
        if not sep:
            if i+1==len(args):continue
            value=args[i+1]
        if option=='--extern':value=value.partition('=')[0]
        if value=='ir68_2d':return True
    return False

def prepare_assembly(text):
    """Séparer les sauvegardes avant d'analyser les indicateurs."""
    clean,changes=spills(text)
    asm,branches=protect(clean)
    return asm,changes,branches

def assemble_3d(text,original,folder,force=False):
    """Entrée historique conservée pour les appels externes."""
    asm,changes,branches=prepare_assembly(text)
    if not branches and not changes and not force:return None,[]
    return assemble_prepared(asm,original,folder),branches

def assemble_prepared(asm,original,folder):
    """Recevoir le texte déjà protégé. Ne pas inverser à nouveau les BTST."""
    obj=Object(original)
    # Conserver les octets et les trois références du noyau à vérifier.
    for i,n in enumerate(obj.names):
        if not n.startswith(".text."):continue
        code=bytes(obj.contents(i))
        if not(code.startswith(PRE) and code.endswith(END) and len(code)==230):continue
        rel=[j for j,s in enumerate(obj.sh) if s[1]==4 and s[7]==i]
        require(len(rel)==1,"Références de lot")
        import struct
        entries=list(struct.iter_unpack(">IIi",obj.contents(rel[0])))
        table=obj.syms[obj.sh[rel[0]][6]]
        require([(a,b&255,c) for a,b,c in entries]==[(60,1,0),(122,1,0),(142,1,0)] and
                [table[t>>8][0] for _,t,_ in entries[1:]]==["ir68_mul16"]*2,"Relocations du lot")
        a=asm.index("\n"+n[6:]+":\n")+len(n[6:])+3
        b=asm.index(".Lfunc_end",a)
        target=re.search(r"move.l\s+#([.\w]+),\s*%a2",asm[a:b])[1]
        def blob(raw):return ".byte "+",".join(map(str,raw))+"\n"
        asm=asm[:a]+blob(code[:60])+".long "+target+"\n"+blob(code[64:122])+".long ir68_mul16\n"+blob(code[126:142])+".long ir68_mul16\n"+blob(code[146:])+asm[b:]
    asm="".join(re.sub(r'(?<=[\s,#])\$([a-fA-F0-9]+)\b',r'0x\1',line) if not line.lstrip().startswith(".") else line for line in asm.splitlines(True))
    asm=extend_address_words(asm)
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        a=Path(temp)/"guard.s"
        a.write_text(asm)
        local=Path(__file__).resolve().parents[2]/"tmp/ir68-as/usr"
        binary=local/"bin/m68k-linux-gnu-as"
        env=os.environ.copy()
        env["LD_LIBRARY_PATH"]=str(local/"lib/x86_64-linux-gnu")+":"+env.get("LD_LIBRARY_PATH","")
        subprocess.run([os.environ.get("IR68_AS",str(binary) if binary.exists() else "m68k-linux-gnu-as"),"-m68000","-o",a.with_suffix(".o"),a],check=True,env=env)
        return a.with_suffix(".o").read_bytes()


def extend_address_words(asm):
    """EXT.L n'accepte que Dn. MOVEA.W étend le signe sur An.
    CMPA.L #0 rétablit N/Z et annule V/C en préservant X et la pile.
    """
    return re.sub(r'(?m)^([ \t]*)ext\.l[ \t]+(%a[0-6])([ \t]*(?:[|;][^\n]*)?)$',
                  r'\1movea.w \2,\2\n\1cmpa.l #0,\2\3', asm)
