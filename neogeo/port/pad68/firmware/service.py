from pathlib import Path
import struct
home=Path("port/pad68/firmware")
def install(src,d):
    grid=[0]*1280
    def line(y,x,s,c=0xa000):
        assert len(s)+x<=40,(y,s)
        for k,b in enumerate(s.encode('ascii')):grid[40*y+x+k]=c+b
    line(2,2,"IR68   /   SERVICE       PAD 37",0xb000)
    for i,name in enumerate(["MATERIEL","ZONE / SEUIL","INVERSER X","INVERSER Y","4 DIRECTIONS","CENTRER X / Y"]):line(4+i,4,name)
    line(10,4,"JEU                SOURCE",0xd000)
    for i,name in enumerate(["HAUT","BAS","GAUCHE","DROITE","A","B","C","D","START"]):line(11+i,4,name,0xc000)
    line(20,4,"REGLAGES USINE",0xb000)
    line(21,4,"APPLIQUER ET JOUER",0x9000)
    line(22,4,"ANNULER",0xc000)
    line(23,2,"J1    J2    X    Y    JEU")
    line(27,2,"HAUT BAS / LIGNE   G D / CHANGER")
    line(28,2,"A / VALIDER        B / ANNULER",0xc000)
    (d/'menu35.bin').write_bytes(struct.pack('>1280H',*grid))
    return src.replace('    jsr INIT_RUST.l','    jsr gate35.l\n    jsr INIT_RUST.l')+(home/'service.s').read_text()
def pack(s):
    s=s.replace("    subprocess.run([os.environ", """    with open('symbols.inc','a') as f:f.write('PANEL_RUST equ $%x\\n'%symbols['ir68_panel'])
    subprocess.run([os.environ""")
    return s.replace("    p=bytearray(len(raw))","""    need(Path("p1.bin").stat().st_size<=0xff000,'ROM profil')
    cfg=bytearray([0x35,0,0,0,128,128,*range(9)])
    cfg.extend([sum(cfg)&255,sum(sum(cfg[:i+1])for i in range(15))&255])
    raw=bytearray(raw)
    raw[0xff000:0xff019]=b'IR68IO35'+cfg
    p=bytearray(len(raw))""")

