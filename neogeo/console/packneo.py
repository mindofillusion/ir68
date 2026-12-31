from elf68 import link,need
import hashlib,struct,json,os,sys,subprocess
from pathlib import Path
src=Path(__file__).resolve().parent
def fixed():
    # Police originale 5 x 7, un index FIX par code ASCII.
    glyphs={
      'A':'0e11111f111111','B':'1e11111e11111e','C':'0f10101010100f','D':'1e11111111111e',
      'E':'1f10101e10101f','F':'1f10101e101010','G':'0f10101711110f','H':'1111111f111111',
      'I':'0e04040404040e','J':'0702020212120c','K':'11121418141211','L':'1010101010101f',
      'M':'111b1515111111','N':'11191513111111','O':'0e11111111110e','P':'1e11111e101010',
      'Q':'0e11111115120d','R':'1e11111e141211','S':'0f10100e01011e','T':'1f040404040404',
      'U':'1111111111110e','V':'111111110a0a04','W':'1111111515150a','X':'11110a040a1111',
      'Y':'11110a04040404','Z':'1f01020408101f','0':'0e11131519110e','1':'040c040404040e',
      '2':'0e11010204081f','3':'1e01010e01011e','4':'02060a121f0202','5':'1f101e0101011e',
      '6':'0e10101e11110e','7':'1f010204080808','8':'0e11110e11110e','9':'0e11110f01010e',
      '/':'01010204081010','+':'0004041f040400','>':'00100804081000','-':'0000001f000000',
      '#':'1f1f1f1f1f1f1f',':':'00040000000400','.':'00000000000c0c'}
    out=bytearray(131072)
    for c,rows in glyphs.items():
        for y,b in enumerate(bytes.fromhex(rows)):
            for x in range(1,6):
                if b&(32>>x):
                    out[ord(c)*32+[16,24,0,8][x//2]+y]|=1<<(4*(x&1))
    return out
def padded(f,n):
    b=Path(f).read_bytes()
    need(0<len(b)<=n,f)
    return b.ljust(n,b'\0')
def game_id(raw, expected=None):
    """Identifiant de P1 avant permutation des octets du conteneur."""
    need(len(raw)>=0x10a and raw[0x100:0x108]==b'NEO-GEO\0','en-tête P1')
    value=struct.unpack_from('>H',raw,0x108)[0]
    if expected is not None:
        need(type(expected) is int and 0<=expected<=65535,'identifiant hors limites')
        need(value==expected,'identifiant P1 différent de celui demandé')
    return value

def main(*,expected_id=None,title=None):
    from garde68 import check
    if Path("ir68demo.s").exists():check(Path("ir68demo.s"))
    data,m=link(Path('ir68demo.o').read_bytes())
    Path('rust.bin').write_bytes(data)
    Path('carte.json').write_text(json.dumps(m,indent=2))
    symbols=m['symboles']
    Path('symbols.inc').write_text('INIT_RUST equ $%x\nFRAME_RUST equ $%x\nRAM_BYTES equ %d\nDATA_ROM equ $%x\n'%(symbols['ir68_init'],symbols['ir68_frame'],m['ram'],m['initial']))
    if any(k in symbols for k in ('ir68_mul16','__mulsi3','memset','memcpy')):
        if 'ir68_line3d' in symbols:need('line3d:' in Path('startup.s').read_text(),'pilote 3D requis')
        with open('symbols.inc','a') as f:f.write('IR68_ARITH equ 1\n')
    subprocess.run([os.environ['IR68_VASM'],'-quiet','-m68000','-Fbin','-L','startup.lst','-o','p1.bin','startup.s'],check=True)
    raw=padded('p1.bin',1048576)
    need(raw[4096:4096+len(data)]==data and raw[256:263]==b'NEO-GEO','placement')
    p=bytearray(len(raw));p[::2]=raw[1::2];p[1::2]=raw[::2]
    c=Path('c1.bin').read_bytes() if Path('c1.bin').exists() else bytes(1048576)
    s=Path('s1.bin').read_bytes() if Path('s1.bin').exists() else fixed()
    need(len(s)==131072 and len(c)==1048576,'dimensions S/C')
    parts=[p,s,padded('m1.bin',131072),padded('v1.bin',1048576),b'',c]
    header=bytearray(4096);header[:4]=b'NEO\1'
    struct.pack_into('<10I',header,4,*map(len,parts),2026,1,0,game_id(raw,expected_id))
    title=(sys.argv[1] if title is None else title).encode('ascii')
    need(1<=len(title)<=30,'titre')
    header[44:44+len(title)]=title
    header[77:81]=b'IR68'
    cart=bytes(header)+b''.join(parts)
    Path('demo.neo').write_bytes(cart)
    print('Cartouche',len(cart),'octets,',len(data),'octets compilés,',m['ram'],'octets RAM,',m['relocalisations'],'relocalisations',hashlib.sha256(cart).hexdigest())
if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser()
    parser.add_argument('title')
    parser.add_argument('--expect-id',type=lambda x:int(x,0))
    args=parser.parse_args()
    main(expected_id=args.expect_id,title=args.title)
