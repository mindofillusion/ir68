"""Rétablir les lectures volatiles i16 avant décalage ou BTST sur cible big-endian."""
import re


_FUNCTION = re.compile(r'(?ms)^([A-Za-z_]\w*):\n.*?(?=^\.Lfunc_end\d+:)')
_BIT_SITE = re.compile(
    r'(?m)^[ \t]*and\.(?:l[ \t]+#15,[ \t]*(?P<idx>%d[0-7])'
    r'|w[ \t]+#15,[ \t]*(?P<short>%d[0-7])\n[ \t]*and\.l[ \t]+#65535,[ \t]*(?P=short))'
    r'\n[ \t]*move\.l[ \t]+(?P<addr>\$[a-fA-F0-9]+),[ \t]*(?P<dst>%d[0-7])'
    r'\n[ \t]*btst[ \t]+(?(idx)(?P=idx)|(?P=short)),[ \t]*(?P=dst)'
    r'\n[ \t]*b(?:eq|ne)[ \t]+\.L\w+[ \t]*$')
_BIT_IR = re.compile(
    r'(?m)^ +(?P<word>%[\w.]+) = load volatile i16, ptr inttoptr '
    r'\(i32 (?P<addr>\d+) to ptr\), align (?:4|8|16|32|64)(?:, [^\n]*)?\n'
    r' +(?P<i>%[\w.]+) = trunc i32 %[\w.]+ to i16\n'
    r' +(?P<idx>%[\w.]+) = and i16 (?P=i), 15\n'
    r' +(?P<bit>%[\w.]+) = shl nuw i16 1, (?P=idx)\n'
    r' +(?P<mask>%[\w.]+) = and i16 (?P=word), (?P=bit)\n'
    r' +(?P<z>%[\w.]+) = icmp (?:eq|ne) i16 (?P=mask), 0\n'
    r' +br i1 (?P=z),')


def word_btst(asm, ir):
    """LLVM 19, single absolute i16 load used only by a masked variable bit test.

    On 68000 a longword at A has the word at A+2 in its low half. MOVE.W
    leaves the top bits alone. Both accepted index sequences prove 0..15
    and the immediately following conditional branch only consumes Z.
    """
    changes = []

    def fix(fn):
        if not _BIT_SITE.search(fn[0]):
            return fn[0]
        name = fn[1]
        block = re.search(r'(?ms)^define [^\n]*@'+re.escape(name)+r'\([^\n]*\n(.*?)^\}', ir)
        if not block or re.search(r'\basm\b', block[1]):
            return fn[0]
        body = block[1]
        sites = {}
        for chain in _BIT_IR.finditer(body):
            addr = int(chain['addr'])
            if addr & 3 or len(re.findall(r'\bi32 '+str(addr)+r'\b', body)) != 1:
                continue
            if any(len(re.findall(re.escape(chain[k])+r'(?![\w.])', body)) != 2
                   for k in ('word', 'bit', 'mask', 'z')):
                continue
            sites[addr] = chain

        def patch(site):
            addr = int(site['addr'][1:], 16)
            if addr not in sites or (site['idx'] or site['short']) == site['dst']:
                return site[0]
            if len(re.findall(r'(?i)\$0*'+format(addr, 'x')+r'\b', fn[0])) != 1:
                return site[0]
            changes.append([name, hex(addr)])
            return site[0].replace('move.l', 'move.w', 1)

        return _BIT_SITE.sub(patch, fn[0])

    return _FUNCTION.sub(fix, asm), changes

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
