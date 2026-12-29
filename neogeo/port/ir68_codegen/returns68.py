"""Retour des agrégats internes fastcc. Ne pas traiter les appels ABI C."""
import re
from bool68 import VERSION

DEF=re.compile(r'^define internal fastcc void @([\w.$]+)\(ptr [^,\n]*\bsret\(\[(\d+) x i8\]\)[^,\n]*, i16 [^,\n]*, i16 [^,\n)]*\)',re.M)
EPILOGUE=re.compile(
 r'^[ \t]*move\.l[ \t]+\(%sp\),[ \t]*(%a[01])\n'
 r'[ \t]*adda\.l[ \t]+#4,[ \t]*%sp\n'
 r'[ \t]*move\.l[ \t]+\1,[ \t]*\(%sp\)\n(?=[ \t]*rts[ \t]*$)',re.M)
def aggregate_returns(asm,ir):
    """Le pointeur est passé par A0. RTS doit enlever uniquement l'adresse de retour."""
    if VERSION not in asm or 'sret(' not in ir or not EPILOGUE.search(asm):
        return asm,[]
    sites=[]
    changes=[]
    for fn in DEF.finditer(ir):
        name,size=fn.groups()
        token=re.escape(name)
        refs=re.findall(r'^[^\n]*@'+token+r'(?![\w.$])[^\n]*$',ir,re.M)
        if len(refs)!=2 or not re.match(r'^  call fastcc void @'+token+r'\(ptr [^,]*\bsret\(\['+size+r' x i8\]\)',refs[1]):continue
        code=re.search(r'^'+token+r':\n.*?(?=^\.Lfunc_end)',asm,re.M|re.S)
        if not code:continue
        tail=EPILOGUE.search(code[0])
        if not tail or len(re.findall(r'^\s*rts\s*$',code[0],re.M))!=1:continue
        # Le pointeur de résultat est conservé depuis A0 et retourné en D0.
        pro=re.match(r'^\s*suba\.l\s+#(\d+),\s*%sp\n(?:[ \t]*(?:movem\.l|move\.l)\s+[^%\n]*%d[^\n]*\n){0,6}[ \t]*move\.l[ \t]+%a0,[ \t]*(%a[2-5])\n',code[0].split(':\n',1)[1])
        if not pro:continue
        prefix=code[0][:tail.start()]
        if not re.search(r'move\.l\s+'+re.escape(pro[2])+r',\s*%d0\n[ \t]*movem\.l[^\n]*\n[ \t]*adda\.l\s+#'+pro[1]+r',\s*%sp\n\Z',prefix):continue
        # Un unique appel direct, LEA d'une zone locale dans A0 sans toucher SP.
        call=re.search(r'^[ \t]*lea[ \t]+\((\d+),%sp\),[ \t]*%a0\n(?:[ \t]*move\.[wl][ \t]+%d[0-7],[ \t]*%d[01]\n){0,2}[ \t]*jsr[ \t]+'+token+r'$',asm,re.M)
        if not call or len(re.findall(r'^\s*jsr\s+'+token+r'$',asm,re.M))!=1:continue
        before=asm[:call.start()].rsplit('.Lfunc_end',1)[-1]
        frame=re.findall(r'^[ \t]*suba\.l[ \t]+#(\d+),[ \t]*%sp$',before,re.M)
        if len(frame)!=1 or int(call[1])+int(size)>int(frame[0]):continue
        if re.search(r'^[ \t]*(?:adda|suba)\.l[^\n]+%sp$',before.split('suba.l',1)[-1],re.M):continue
        at=code.start()+tail.start()
        changes.append((at,code.start()+tail.end()))
        sites.append(dict(function=name,bytes=int(size),line=asm.count('\n',0,at)+1))
    for a,b in sorted(changes,reverse=True):asm=asm[:a]+asm[b:]
    return asm,sites
