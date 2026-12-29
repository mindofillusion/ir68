"""Lier le profil .ir68.stream dans la P-ROM du kit IR68.
Lancer dans un répertoire de construction contenant ir68demo.o et les ROM
de données. Le chemin du kit est déterminé par le module packneo.
"""
import json
import os
import re
from garde68 import check
import hashlib
import sys
import tempfile
from pathlib import Path
import packneo
from elf68 import link, need
from object51 import Object
from stream63 import profile, compile_stream


def prepare(raw, rust_ram=False):
    obj = Object(raw)
    cfg = profile(obj)
    need(cfg, "Profil .ir68.stream manquant")
    if rust_ram:
        from ram67 import relocate
        image,meta=relocate(raw)
    else:
        image,meta=link(raw)
    need(rust_ram or meta['ram'] == 0, "Les données Rust en RAM recouvrent le flux SCB")
    with tempfile.TemporaryDirectory(dir='.') as tmp:
        dst = Path(tmp)/'new.o'
        compile_stream(obj, dst)
        fresh = dst.with_suffix('.stream.bin').read_bytes()
        path = Path('ir68demo.stream.bin')
        if path.exists():
            need(path.read_bytes() == fresh, 'Routine vidéo périmée ou altérée')
        for suffix in ['.stream.s', '.stream.bin', '.stream.json']:
            dst.with_suffix(suffix).replace(Path('ir68demo'+suffix))
    base = 4096 + len(image)
    need(base % 2 == 0 and base+len(fresh) <= 1048576, "Placement vidéo hors P1")
    return base, fresh, cfg


def startup(src, base, trace=False, rust_ram=False, supervisor=False,layers=False):
    def replace(src, old, new):
        need(src.count(old) == 1, "Gabarit startup.s incompatible avec IR68 64")
        return src.replace(old,new)
    if rust_ram:
        from ram67 import BASE
        src=replace(src,'    lea $101000,a1',f'    lea ${BASE:x},a1')
    # Compteur de VBlank et refus dans les huit octets suivant le contexte.
    start=src.index('.ours:')
    end=src.index('irq2:',start)
    src=src[:start]+f""".ours:
    move.b d0,$300001
    addq.l #1,$10800c.l
    jmp ${base+16:x}.l
"""+src[end:]
    src=replace(src,'    jsr INIT_RUST.l',f"""    clr.l $10800c.l
    clr.l $108010.l
    jsr ${base:x}.l
    jsr INIT_RUST.l""")
    src=replace(src,'    stop #$2000\n    jsr FRAME_RUST.l',f"""    jsr FRAME_RUST.l
    jsr ${base+4:x}.l
    tst.l d0
    bmi.s .skip
    jsr ${base+8:x}.l
    bra.s .loop
.skip:
    addq.l #1,$108010.l
    move.l $108000.l,d1
    addi.l #256,d1
    move.l d1,$100000.l
    stop #$2000""")
    if supervisor:
        src=replace(src,'    jsr INIT_RUST.l',f"""    move.l #${base+20:x},$1097d0.l
    jsr INIT_RUST.l""")
        src=replace(src,'    jsr FRAME_RUST.l',f"""    jsr ${base+24:x}.l
    jsr FRAME_RUST.l
    jsr ${base+28:x}.l""")
    if layers:
        src=replace(src,'    jsr INIT_RUST.l',f"    move.l #${base+32:x},$1097c0.l\n    jsr INIT_RUST.l")
    if trace:
        # Diagnostic facultatif, hors du bloc vidéo relogeable.
        src=replace(src,'    clr.l $108010.l',"""    clr.l $108010.l
    clr.l $108014.l
    clr.l $108018.l
    clr.l $10801c.l
    clr.l $108020.l""")
        src=replace(src,'    tst.l d0\n    bmi.s .skip',"""    cmpi.l #3,d0
    bhi.s .skip
    move.l d0,d1
    lsl.w #2,d1
    lea $108014.l,a0
    addq.l #1,0(a0,d1.w)""")
    return src+'\n    incbin "ir68demo.stream.bin"\n'


def guard(path):
    """Refus prudent des emplacements MOVEM longs espacés de deux octets."""
    need(path.is_file(), 'Fichier assembleur ir68demo.s requis')
    need(not check(path), 'Opérande 68000 interdit')
    slots=set()
    for i,line in enumerate(path.read_text().splitlines(),1):
        if line.startswith('.Lfunc_end'):
            slots.clear()
        hit=re.match(r'\s*movem\.l\s+%[^,]+,\s*\((\d+),%sp\)',line)
        if hit:
            off=int(hit.group(1))
            need(off-2 not in slots and off+2 not in slots,
                 f'Chevauchement MOVEM potentiel à la ligne {i}')
            slots.add(off)


def main():
    need(len(sys.argv)==2, "Usage : cart64.py TITRE")
    kit=Path(packneo.__file__).resolve().parent
    guard(Path('ir68demo.s'))
    raw=Path('ir68demo.o').read_bytes()
    rust_ram=os.getenv('IR68_RUST_RAM')=='1'
    base, blob, cfg=prepare(raw,rust_ram)
    trace=os.getenv('IR68_TRACE_VIDEO')=='1'
    import driver71
    import depth73
    layers=depth73.enabled(Object(raw))
    supervisor=driver71.enabled(Object(raw))
    Path('startup.s').write_text(startup((kit/'startup.s').read_text(), base, trace, rust_ram, supervisor, layers))
    Path('header.inc').write_bytes((kit/'header.inc').read_bytes())
    # Le kit appelle son propre lieur dans main. Installer la même variante
    # pour ce seul appel puis rétablir l'état du module, même sur erreur.
    original=packneo.link
    try:
        if rust_ram:
            from ram67 import relocate
            packneo.link=relocate
        packneo.main()
    finally:
        packneo.link=original
    p=Path('p1.bin').read_bytes()
    need(p[base:]==blob, 'Placement des routines')
    neo=Path('demo.neo').read_bytes()[4096:4096+len(p)]
    need(neo[::2]==p[1::2] and neo[1::2]==p[::2], 'Entrelacement P1')
    entries={k:base+i*4 for i,k in enumerate(['init','choose','publish','flush','irq'])}
    for k in ('init','choose','publish','irq'):
        op=b'\x4e\xf9' if k=='irq' else b'\x4e\xb9'
        need(op+entries[k].to_bytes(4,'big') in p[:4096], 'Branchement '+k)
    out=dict(capacity=cfg[0],buffers=cfg[1],entries=entries,video_bytes=len(blob),
             p1_used=len(p),elf_sha256=hashlib.sha256(raw).hexdigest(),
             video_sha256=hashlib.sha256(blob).hexdigest())
    if rust_ram:
        from ram67 import verify
        out['rust_ram']=json.loads(Path('carte.json').read_text())['rust_ram']
        verify(p,out['rust_ram'])
    from cover69 import atlas
    first=atlas(Object(raw))
    if first is not None:
        need(not trace,'Compteurs de routes incompatibles avec atlas')
        out['cover_first']=first
    if supervisor:
        out['capture_entries']=driver71.addresses(base)
        driver71.verify(p,base,out['capture_entries'])
    if layers:
        out['layer_entries']=dict(keep=base+32,merge=base+36)
        depth73.verify(p,base,out['layer_entries'])
    import pressure75
    pairs=pressure75.verify(Object(raw),cfg[0],p,Path('demo.neo').read_bytes(),base)
    if pairs is not None:
        pressure75.guard(Path('ir68demo.s').read_text())
        out['pressure']=pairs
    import witness82
    pat=witness82.verify(Object(raw),json.loads(Path('carte.json').read_text()),p,Path('demo.neo').read_bytes())
    if pat is not None:out['witness']=pat
    import patterns81
    pat=patterns81.verify(Object(raw),json.loads(Path('carte.json').read_text()),p,Path('demo.neo').read_bytes())
    if pat is not None:out['patterns']=pat
    import finer80
    fine=finer80.verify(Object(raw),json.loads(Path('carte.json').read_text()),p,Path('demo.neo').read_bytes())
    if fine is not None:out['finer']=fine
    import range79
    ranges=range79.verify(Object(raw),json.loads(Path('carte.json').read_text()),p,Path('demo.neo').read_bytes())
    if ranges is not None:out['range']=ranges
    import planes78
    planes=planes78.verify(Object(raw),json.loads(Path('carte.json').read_text()),p,Path('demo.neo').read_bytes())
    if planes is not None:out['planes']=planes
    import edges76
    edges=edges76.verify(Object(raw),json.loads(Path('carte.json').read_text()),p,Path('demo.neo').read_bytes())
    if edges is not None:out['edges']=edges
    import sectors74
    sectors=sectors74.verify(Object(raw),json.loads(Path('carte.json').read_text()),p,Path('demo.neo').read_bytes())
    if sectors is not None:
        sectors74.guard(Path('ir68demo.s').read_text())
        out['sectors']=sectors
    if trace:
        out['route_counters']={name:0x108014+4*i for i,name in enumerate(('direct','split','buckets','exact'))}
    Path('link64.json').write_text(json.dumps(out,indent=2)+'\n')
    print(out)


if __name__=='__main__':
    main()
