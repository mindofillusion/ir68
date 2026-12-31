"""Rétablir la largeur d'une lecture volatile absolue avant décalage sur cible big-endian."""
import re
def word_shift(asm,ir,diagnostics=None):
 changes=[]
 def fix(fn):
  name=fn[1]
  lm=re.search(r'(?ms)^define [^\n]*@'+re.escape(name)+r'\([^\n]*\n(.*?)^\}',ir)
  if not lm:return fn[0]
  body=lm[1]
  def repair(site):
   if site['count']==site['dst']:return site[0]
   addr=int(site['addr'][1:],16)
   key=r'ptr inttoptr \(i32 '+str(addr)+r' to ptr\)'
   # Plusieurs lectures du même registre sont légitimes. Ne jamais les
   # fusionner, ni raccourcir un accès de largeur ambiguë (y compris float).
   accesses=re.findall(r'\bload ([^,\n]+), '+key,body)
   pat=r'(?m)^ +(%[\w.]+) = load volatile i16, '+key+r'[^\n]*\n +(%[\w.]+) = zext i16 \1 to i32\n +%[\w.]+ = shl (?:nuw |nsw )*i32 \2, 16\b'
   if not re.search(pat,body):return site[0]
   def skip(reason):
    if diagnostics is not None:
     diagnostics.append([name,hex(addr),reason])
    return site[0]
   if not accesses or any(x!='volatile i16' for x in accesses):
    return skip('largeurs ou qualifications différentes')
   if len(accesses)>1:
    # Extension limitée aux fonctions sans autre source possible de MOVE.L.
    # Une adresse calculée ou un alias de largeur inconnue reste hors profil.
    if len(re.findall(r'\bload\b',body))!=len(accesses):
     return skip('autres lectures dans la fonction')
    if re.search(r'\basm\b',body):return skip('assembleur intégré')
   changes.append([name,hex(addr)])
   return site[0].replace('move.l','move.w',1)
  return re.sub(r'(?m)^[ \t]*moveq[ \t]+#16,[ \t]*(?P<count>%d[0-7])\n[ \t]*move\.l[ \t]+(?P<addr>\$[a-fA-F0-9]+),[ \t]*(?P<dst>%d[0-7])\n[ \t]*lsl\.l[ \t]+(?P=count),[ \t]*(?P=dst)[ \t]*$',repair,fn[0])
 return re.sub(r'(?ms)^([A-Za-z_]\w*):\n.*?(?=^\.Lfunc_end\d+:)',fix,asm),changes
