"""Normaliser Scc quand l'IR prouve qu'il faut un entier logique positif.
Restreindre le changement au registre de sortie, à la largeur et à l'usage
immédiat. Laisser intacts les sext, les masques 0xff et les fonctions ambiguës.
"""
import re
def logical(asm,ir):
 hits=[]
 for fn in re.finditer(r'(?ms)^define [^\n]*?@([\w.$]+)\([^\n]*\n(.*?)^\}',ir):
  name,body=fn.groups()
  if 'sext i1 ' in body:continue
  stores=set()
  for v in re.findall(r'(?m)^  (%[\w.]+) = zext i1 %[\w.]+ to i16$',body):
   for addr in re.findall(r'store volatile i16 '+re.escape(v)+r', ptr inttoptr \(i32 (\d+) to ptr\)',body):stores.add(int(addr))
  shift=bool(re.search(r'select i1 %[\w.]+, i32 2, i32 0\b',body))
  # Deux écritures à la même adresse peuvent avoir des extensions différentes.
  stores={a for a in stores if len(re.findall(
      r'store [^\n]*, ptr inttoptr \(i32 '+str(a)+r' to ptr\)',body))==1}
  if shift and (len(re.findall(r'select i1 %[\w.]+, i32 2, i32 0\b',body))!=1 or
                re.search(r'(?:sext|zext) i8 |and i32 [^,\n]+, 255\b',body)):
   shift=False
  if not stores and not shift:continue
  def patch(m):
   # Une seule normalisation possible par décalage dans ce corps.
   shifts=len(re.findall(r'(?m)^[ \t]*lsl\.l[ \t]+#1,',m[0]))
   def repl(t):
    value=t['target']
    if value.startswith('lsl'):
     if not shift or shifts!=1:return t[0]
    else:
     addr=value.split(',')[-1].strip()
     if int(addr.replace('$','0x'),0) not in stores:return t[0]
    hits.append(name)
    return t[0].replace('#255,','#1,',1)
   return re.sub(r'(?m)^[ \t]*s(?:eq|ne|ge|le|gt|lt|cc|cs|hi|ls)[ \t]+(?P<r>%d[0-7])\n[ \t]*and\.l[ \t]+#255,[ \t]*(?P=r)\n[ \t]*(?P<target>lsl\.l[ \t]+#1,[ \t]*(?P=r)|move\.w[ \t]+(?P=r),[ \t]*(?:\$|0x)[0-9a-fA-F]+)[ \t]*$',repl,m[0])
  asm=re.sub(r'(?ms)^'+re.escape(name)+r':\n.*?(?=^\.Lfunc_end)',patch,asm)
 return asm,hits
