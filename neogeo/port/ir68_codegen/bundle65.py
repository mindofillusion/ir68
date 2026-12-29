"""Construire une cartouche Rust dans un dossier neuf et publier le résultat vérifié.

L'environnement du kit doit exposer le dossier console dans PYTHONPATH et
IR68_VASM en chemin absolu. Les arguments suivant -- forment la commande
rustc ciblant le 68000, sans chemin source ni --emit ni -o.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from elf68 import need
from object51 import Object
from stream63 import profile

HERE=Path(__file__).resolve().parent


def digest(b):
    return hashlib.sha256(b).hexdigest()


def validate(cart, raw, link, cfg, blob, assets, title):
    need(cart[:4]==b'NEO\1' and len(cart)==3411968,'Taille ou signature .neo')
    need(struct.unpack_from('<6I',cart,4)==(1048576,131072,131072,1048576,0,1048576),'Découpage .neo')
    need(cart[44:74].rstrip(b'\0')==title.encode('ascii'),'Titre de cartouche')
    need((link['capacity'],link['buffers'])==cfg,'Profil lié')
    need(link['video_sha256']==digest(blob),'Bloc vidéo')
    need(link['p1_used']==len(raw),'Taille P1')
    start=link['entries']['init']
    need(raw[start:]==blob,'Placement final')
    need(link['entries']=={name:start+i*4 for i,name in enumerate(('init','choose','publish','flush','irq'))},
         'Ordre des entrées vidéo')
    need(link['video_bytes']==len(blob),'Taille vidéo')
    p=cart[4096:4096+1048576]
    need(p[::2]==raw[1::2].ljust(524288,b'\0') and
         p[1::2]==raw[::2].ljust(524288,b'\0'),'Image programme')
    pos=4096+1048576
    for name,size in [('s1',131072),('m1',131072),('v1',1048576),('c1',1048576)]:
        if name in assets:
            need(cart[pos:pos+size]==assets[name].ljust(size,b'\0'),name)
        pos+=size
    need(pos==len(cart),'Disposition des zones')


def orientations(original, elf, report, layout, raw, required=()):
    """Recouper les spécialisations pures avec les deux ELF et la P1 finale.

    Le rapport ne suffit jamais à lui seul. Cette famille n'emploie plus de
    relocalisation après spécialisation. Son code doit donc être strictement
    identique dans la section ELF et dans le programme placé.
    """
    before=Object(original)
    after=Object(elf)
    linked={}
    for name,item in report.items():
        if item['kind']!='orientation':continue
        section='.text.'+name
        need(before.names.count(section)==after.names.count(section)==1,'Section orientation')
        i=before.names.index(section)
        j=after.names.index(section)
        code=bytes(after.contents(j))
        size=len(code)
        need(item['before']==before.sh[i][5] and item['after']==size and 0<size<=item['before'],
             'Taille orientation')
        need(not any(s[1] in (4,9) and s[7]==j and s[5] for s in after.sh),'Référence orientation')
        start=layout['symboles'].get(name)
        sections=[s for s in layout['sections'] if s['nom']==section]
        need(len(sections)==1 and sections[0]['adresse']==start and sections[0]['octets']==size,
             'Adresse orientation')
        need(4096<=start and start%2==0 and start+size<=layout['initial'] and raw[start:start+size]==code,
             'Code orientation dans P1')
        linked[name]=dict(address=start,before=item['before'],after=size,sha256=digest(code))
    for name in required:
        need(name in linked,'Spécialisation orientation absente '+name)
    return linked


def bundle(args):
    out=args.out.absolute()
    need(not os.path.lexists(out),'Le dossier de livraison existe déjà')
    need(out.parent.is_dir(),'Répertoire parent absent')
    need(1<=len(args.title)<=30 and args.title.isascii() and args.title.isprintable(),'Titre ASCII de 1 à 30 caractères')
    disable=getattr(args,'no_orientation',False)
    need(not (disable and getattr(args,'require_orientation',())), 'Options orientation incompatibles')
    rust=args.rust
    need(rust and rust[0]=='--' and len(rust)>=2,'Commande rustc attendue après --')
    rust=[*rust[1:],'--crate-name','ir68demo','--extern','ir68_3d='+str(args.library.resolve()),str(args.app.resolve())]
    assets={}
    for name,limit,minimum in [('s1',131072,131072),('m1',131072,1),('v1',1048576,1),('c1',1048576,1048576)]:
        src=getattr(args,name)
        if src is None:continue
        need(minimum<=src.stat().st_size<=limit,'Taille '+name)
        assets[name]=src.read_bytes()
    with tempfile.TemporaryDirectory(prefix='.ir68-',dir=out.parent) as temp:
        t=Path(temp)
        for k,b in assets.items():
            (t/(k+'.bin')).write_bytes(b)
        obj=t/'ir68demo.o'
        subprocess.run([*rust,'--emit=asm','-o',t/'ir68demo.s'],check=True)
        extra=['--no-orientation'] if disable else []
        subprocess.run([sys.executable,HERE/'compiler.py',*extra,'--out',obj,'--',*rust],check=True)
        elf=obj.read_bytes()
        from cover69 import atlas,insert
        first=atlas(Object(elf))
        if first is not None:
            need(not getattr(args,'trace_video',False),'Compteurs de routes incompatibles avec atlas')
            from cover70 import partial,check_strips
            mixed=partial(Object(elf))
            if mixed:check_strips(assets['c1'])
            assets['c1'],cover=insert(assets['c1'],first)
            if mixed:cover.update(command=0x7002,ordinary_tiles_verified=128)
            import stacked72,driver71
            if stacked72.stacked(Object(elf)):
                cover.update(height=11,bank_offset=56)
                if not driver71.enabled(Object(elf)):cover.update(panel_command=0x7201)
            (t/'c1.bin').write_bytes(assets['c1'])
        cfg=profile(Object(elf))
        need(cfg,'Profil Rust absent')
        subprocess.run([sys.executable,HERE/'cart64.py',args.title],cwd=t,check=True,
                       env={**os.environ,'IR68_RUST_RAM':'1' if getattr(args,'rust_ram',False) else '0',
                            'IR68_STRICT_ASM':'1','IR68_TRACE_VIDEO':'1' if getattr(args,'trace_video',False) else '0'})
        cart=(t/'demo.neo').read_bytes()
        raw=(t/'p1.bin').read_bytes()
        link=json.loads((t/'link64.json').read_text())
        blob=(t/'ir68demo.stream.bin').read_bytes()
        need(('rust_ram' in link)==getattr(args,'rust_ram',False),'Placement RAM Rust')
        if 'rust_ram' in link:
            from ram67 import verify
            verify(raw,link['rust_ram'])
        need(('route_counters' in link)==getattr(args,'trace_video',False),'Compteurs vidéo')
        need(link['elf_sha256']==digest(elf),'Objet lié')
        import driver71
        import depth73
        need(('layer_entries' in link)==depth73.enabled(Object(elf)),'Profil multicouche lié')
        if 'layer_entries' in link:
            depth73.verify(raw,link['entries']['init'],link['layer_entries'])
        need(('capture_entries' in link)==driver71.enabled(Object(elf)),'Profil superviseur lié')
        if 'capture_entries' in link:
            driver71.verify(raw,link['entries']['init'],link['capture_entries'])
        import pressure75
        need(pressure75.verify(Object(elf),cfg[0],raw,cart,link['entries']['init'])==link.get('pressure'),'Paires après liaison')
        import witness82
        need(witness82.verify(Object(elf),json.loads((t/'carte.json').read_text()),raw,cart)==link.get('witness'),'Témoins après liaison')
        import patterns81
        need(patterns81.verify(Object(elf),json.loads((t/'carte.json').read_text()),raw,cart)==link.get('patterns'),'Motifs après liaison')
        import finer80
        need(finer80.verify(Object(elf),json.loads((t/'carte.json').read_text()),raw,cart)==link.get('finer'),'Retraits après liaison')
        import range79
        need(range79.verify(Object(elf),json.loads((t/'carte.json').read_text()),raw,cart)==link.get('range'),'Plage après liaison')
        import planes78
        need(planes78.verify(Object(elf),json.loads((t/'carte.json').read_text()),raw,cart)==link.get('planes'),'Plans après liaison')
        import edges76
        need(edges76.verify(Object(elf),json.loads((t/'carte.json').read_text()),raw,cart)==link.get('edges'),'Bords après liaison')
        import sectors74
        record74=sectors74.verify(Object(elf),json.loads((t/'carte.json').read_text()),raw,cart)
        need(record74==link.get('sectors'),'Secteurs différents après liaison')
        validate(cart,raw,link,cfg,blob,assets,args.title)
        methods=orientations((t/'ir68demo.rust.o').read_bytes(),elf,
            json.loads((t/'ir68demo.json').read_text()),json.loads((t/'carte.json').read_text()),
            raw,getattr(args,'require_orientation',()))
        from batch114t import check_link
        controls=json.loads((t/'ir68demo.3d.json').read_text())
        controls["linked"]=check_link(elf,json.loads((t/'carte.json').read_text()),raw,
                                      json.loads((t/'ir68demo.json').read_text()))
        result=t/"result"
        result.mkdir()
        (result/'demo.neo').write_bytes(cart)
        record=dict(link,controls_3d=controls,orientations=methods,title=args.title,cart_sha256=digest(cart),
                    inputs={k:digest(b) for k,b in assets.items()},
                    source_sha256=digest(args.app.read_bytes()),library_sha256=digest(args.library.read_bytes()))
        need(link.get('cover_first')==first,'Profil atlas lié')
        if first is not None:record['cover']=cover
        (result/'link.json').write_text(json.dumps(record,indent=2,sort_keys=True)+'\n')
        if args.diagnostics:
            for name in ['ir68demo.json','ir68demo.rust.o','ir68demo.s','ir68demo.o','ir68demo.stream.s','ir68demo.stream.bin','p1.bin','startup.lst','carte.json']:
                (t/name).replace(result/name)
        need(not os.path.lexists(out),'Dossier de sortie occupé')
        result.rename(out)
    return record


def parse():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--title',required=True)
    for k in ('out','app','library','c1','m1','v1','s1'):
        cli.add_argument('--'+k,type=Path,required=k!='s1')
    cli.add_argument('--no-orientation',action='store_true',help="Générer le témoin sans spécialisation de face")
    cli.add_argument('--require-orientation',action='append',default=[],metavar='NOM',
                      help="Exiger cette spécialisation dans la P1 finale. Option répétable.")
    cli.add_argument('--rust-ram',action='store_true',help="Placer les données modifiables entre $10A000 et $10CFFF")
    cli.add_argument('--trace-video',action='store_true',help="Compter les listes acceptées sur les quatre chemins en RAM de travail")
    cli.add_argument('--diagnostics',action='store_true',help="Conserver l'objet, les listings et le programme brut")
    cli.add_argument('rust',nargs=argparse.REMAINDER)
    return cli.parse_args()


if __name__=='__main__':
    bundle(parse())
