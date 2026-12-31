"""Compilation Rust vers MC68000 avec sélection automatique après rustc."""
import argparse,json,os,re,subprocess,tempfile
from pathlib import Path
import llvmlite.binding as llvm
from lower import Keep,check,projection
from products68 import select as select_products
from object51 import Object
from orientation68 import orientation
from ranges57 import arithmetic
from matrices58 import pair as pair_block
from ranges56 import bounded
from masks68 import lower_mask
from raster import compile_static
from vectors import geometry
from loops import lower_loop
from arrays68 import specialize_array
from batch114t import specialize
from flags68 import scene_2d
from rendercheck import Surface,View,publish_3d
from saturate68 import specialize_saturation

def compile_scene(source,work,keys,tools,render,package,dest):
    """Profil 3D FIX 320 × 168. Une scène est l'unité de compilation.
    render(work,keys) produit les motifs des vues, package(work,keys)
    renvoie les octets liés, la surface et les adresses des enregistrements.
    Les références restent dans le répertoire source hors de la ROM.
    """
    from verify68 import require
    keys=list(map(str,keys))
    require(keys and len(keys)==len(set(keys)) and all(k.isascii() and k.isalnum() for k in keys),"Identifiants de vue")
    require(source.resolve()!=work.resolve(),"Répertoire source partagé")
    work.mkdir(parents=True,exist_ok=True)
    with (work/"points.csv").open("w") as log:
        subprocess.run([tools/"compact",source,work,*keys],stdout=log,check=True)
    frames=[((work/(k+".input")).read_bytes(),(work/(k+".points")).read_bytes(),
             (source/(k+".idx")).read_bytes()) for k in keys]
    palette=(source/"palette").read_bytes()
    require(len(palette)==32*len(keys),"Une palette par vue")
    render(work,keys)
    subprocess.run([tools/"tree",work],check=True)
    data,surface,records=package(work,keys)
    require(len(records)==len(keys),"Nombre de vues lié")
    views=[View(k,records[i],*frames[i],palette[32*i:32*i+32]) for i,k in enumerate(keys)]
    return publish_3d(dest,data,surface,views)

def sound_port(text):
    """Sélectionner le contrôle CCR sur une écriture directe du verrou sonore."""
    return bool(re.search(r"^\s*store volatile i8 [^,\n]+, ptr inttoptr \(i32 3276800 to ptr\)(?:,|$)",text,re.M))

def optimize(ll,raw,dest,ram=None,allocate=True,dbra=True,pair=None,pair_mode='guard',allow_orientation=True,uses_3d=False,uses_2d=False,branch_mode='legacy',sret_libs=None,require_sret=False,word_guards=False,sret_local=False):
    text=ll.read_text()
    obj=Object(raw.read_bytes())
    uses_3d=uses_3d or "ir68_3d" in text or any(n.startswith(".ir68.") for n in obj.names)
    uses_2d=uses_2d or scene_2d(text)
    assembly=ll.with_suffix(".s")
    has_asm=assembly.is_file()
    flag_sites=[]
    stack_sites=[]
    address_sites=[]
    mask_sites=[]
    word_sites=[]
    index_sites=[]
    scale_sites=[]
    returns=[]
    sret_report=None
    if (require_sret or sret_local) and not has_asm:
        raise ValueError("Assembleur requis pour vérifier les retours indirects")
    # Le défaut de lecture indexée peut se produire aussi dans les menus.
    if has_asm:
        from stack_words import check_stack_words
        source_asm=assembly.read_text()
        check_stack_words(text,source_asm)
        if word_guards:
            from width68 import word_shift, word_btst
            from logical68 import logical
            ambiguous=[]
            source_asm,word_sites=word_shift(source_asm,text,ambiguous)
            source_asm,bit_sites=word_btst(source_asm,text)
            word_sites.extend(bit_sites)
            for name,address,reason in ambiguous:
                print(f"IR68 i16 à vérifier dans {name}, MOVE.L {address}, {reason}")
            source_asm,logical_sites=logical(source_asm,text)
            word_sites.extend(logical_sites)
            from stack_words import repeated_words
            source_asm,repeated=repeated_words(source_asm,text)
            word_sites.extend(repeated)
            if word_sites:print("IR68 i16",word_sites)
        from bool68 import scaled_selects
        from returns68 import aggregate_returns
        from truth68 import numeric_truth
        normalized,scale_sites=scaled_selects(source_asm,text)
        normalized,truth_sites=numeric_truth(normalized,text)
        scale_sites.extend(truth_sites)
        normalized,returns=aggregate_returns(normalized,text)
        sret_path=dest.with_suffix(".sret.json")
        libs=sret_libs or [Path(x) for x in os.environ.get("IR68_SRET_LIBS","").split(os.pathsep) if x]
        if libs or sret_local:
            from sret68 import restore
            normalized,details=restore(normalized,text,libs,dest.parent,local=raw if sret_local else None)
            sret_report=details
            sret_path.write_text(json.dumps(details,indent=2)+"\n")
            returns.extend(details["restored"])
            print(sret_path,len(details["restored"]),"retours restaurés,",len(details["skipped"]),"écartés")
            if require_sret and details["skipped"]:
                raise ValueError(f"Retours indirects non vérifiés, consulter {sret_path}")
        elif require_sret:
            raise ValueError("Fournir au moins une rlib pour vérifier les retours indirects")
        else:
            sret_path.unlink(missing_ok=True)
    audio=sound_port(text)
    compact_path=dest.with_suffix(".compact.json")
    compact_enabled=os.environ.get("IR68_COMPACT") == "1"
    if compact_enabled:
        compact_path.write_text(json.dumps(dict(status="not-reassembled")))
    else:
        compact_path.unlink(missing_ok=True)
    guarded=has_asm and (uses_2d or uses_3d or audio or bool(scale_sites or returns or word_sites))
    if guarded:
        import runpy
        guards=Path(__file__).resolve().parents[1]/"ir68_3d/tools/ccr.py"
        from flags68 import prepare_assembly,assemble_prepared
        from bool68 import indices
        generated,index_sites=indices(normalized,text)
        protected,stack_sites,flag_sites=prepare_assembly(generated)
        from address68 import address_words
        protected,address_sites=address_words(protected)
        from mask_select68 import mask_selects
        protected,mask_sites=mask_selects(protected,text)
        guard=runpy.run_path(str(guards))["check_assembly"]
        guard(protected)
        if flag_sites or stack_sites or index_sites or scale_sites or returns or address_sites or mask_sites or word_sites:
            result=assemble_prepared(protected,raw.read_bytes(),dest.parent)
            if compact_enabled:
                from compact68 import compact
                protected,result,details=compact(protected,raw.read_bytes(),result,dest.parent,guard,text)
                compact_path.write_text(json.dumps(details,indent=2))
            obj=Object(result)
            dest.with_suffix(".rust.o").write_bytes(result)
            dest.with_suffix(".s").write_text(protected)
    if ".ir68.wide" in obj.names:
        from wide99 import profile
        profile(obj)
    from stream63 import compile_stream
    compile_stream(obj,dest)
    summary={}
    pairs=[]
    retained=[]
    selections=compile_static(obj)
    plan=dest.with_suffix('.tri.bin')

    with llvm.create_context() as ctx, llvm.parse_assembly(text,context=ctx) as m:
        m.verify()
        check(m.triple=='m68k-unknown-linux-gnu')
        for f in m.functions:
            if f.is_declaration:continue
            saturated=specialize_saturation(obj,f,dest.parent)
            if saturated:
                summary[f.name]=saturated
                continue
            if f.name=="ir68_fps_ground140":
                from ground68 import specialize as ground_kernel
                ground=ground_kernel(obj,f.name)
                if ground:
                    summary[f.name]=ground
                # Sans preuve de conformité, conserver la routine de départ.
                continue
            if f.name=="ir68_fps_wall64":
                from wall68 import specialize as wall_kernel
                from indexed68 import specialize as indexed_kernel
                wall=indexed_kernel(obj,f.name) or wall_kernel(obj,f.name)
                if wall:
                    summary[f.name]=wall
                    continue
            if f.name=="ir68_fps_nearest":
                from nearest68 import specialize as rotate_nearest
                result=rotate_nearest(obj,f.name)
                if result:
                    summary[f.name]=result
                    continue
            if f.name=="ir68_fps_basis":
                from basis68 import specialize as rotate_basis
                result=rotate_basis(obj,f.name)
                if result:
                    summary[f.name]=result
                    continue
            from ease68 import specialize_ease
            curve=specialize_ease(obj,f,dest.parent)
            if curve:
                summary[f.name]=curve
                continue
            if f.name=="ir68_fps_strip32":
                from fps68 import specialize as grid_kernel
                grid=grid_kernel(obj,f.name)
                if grid:
                    summary[f.name]=grid
                    continue
            array=specialize_array(obj,f,dest.parent,dbra)
            if array:
                summary[f.name]=array
                continue
            batch=specialize(obj,f.name)
            if batch:
                summary[f.name]=batch
                continue
            from motion68 import specialize_motion
            motion=specialize_motion(obj,f,dest.parent)
            if motion:
                summary[f.name]=motion
                continue
            if pair is not None:
                try:pairs.append(pair_block(f,pair_mode))
                except Keep:pass
            proof=None
            try:
                try:
                    try:
                        check(allow_orientation)
                        code=orientation(f)
                        kind='orientation'
                    except Keep:
                        code,expected,timing=select_products(f,allocate)
                        kind='integer'
                except Keep:
                    try:
                        kind,code=geometry(f,allocate)
                    except Keep:
                        try:
                            try:
                                kind,code=lower_loop(f,allocate,dbra)
                            except Keep:
                                kind,code=lower_mask(f,obj)
                        except Keep:
                            try:
                                code,proof=bounded(f)
                                kind='bounded'
                            except Keep:
                                try:
                                    code,proof=arithmetic(f)
                                    kind='arithmetic'
                                except Keep:
                                    code=projection(f,ram)
                                    kind='projection'
                with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
                    if branch_mode == 'legacy':
                        asm=''.join(('' if line.endswith(':') else '    ')+line+'\n' for line in code)
                        src=Path(temp)/'kernel.s'
                        src.write_text(asm)
                        out=src.with_suffix('.bin')
                        subprocess.run([os.environ.get('IR68_VASM','./vasmm68k_mot'),'-quiet','-m68000','-Fbin','-o',out,src],check=True)
                        block=out.read_bytes()
                    else:
                        from branches68 import assemble
                        try:
                            block,asm,layout=assemble(code,temp,branch_mode)
                        except ValueError as exc:
                            raise ValueError(f"{f.name} — {exc}") from exc
                before=obj.replace(f.name,block,kind in ('projection','bounded'),kind not in ('projection','bounded','integer'),kind=='arithmetic',kind=='orientation')
                summary[f.name]=dict(kind=kind,before=before,after=len(block),asm=asm)
                if branch_mode != 'legacy':summary[f.name]['layout']=layout
                if proof:summary[f.name]['bounds']=proof
                if kind=='integer':
                    if block!=expected:
                        raise ValueError(f"{f.name} : encodage différent du modèle MC68000")
                    summary[f.name]['timing']=timing
            except Keep:
                retained.append(f.name)
                continue
    if pair is not None:
        if len(pairs)!=1:raise ValueError('Une paire miroir reconnue est nécessaire')
        pair.write_text(''.join(('' if op.endswith(':')else '    ')+op+'\n' for op in pairs[0]))
    if sret_report and sret_report["restored"]:
        from sret68 import verify_object
        verify_object(Object(obj.raw),sret_report["restored"])
    dest.write_bytes(obj.raw)
    if selections is not None:
        plan.write_bytes(selections)
        print(len(selections), "triangles analysés", sum(bool(m) for m in selections), "spécialisés")
    elif plan.is_file():
        plan.unlink()
    dest.with_suffix('.json').write_text(json.dumps(summary,indent=2,sort_keys=True))
    path=dest.with_suffix(".3d.json")
    if uses_3d or any(v["kind"] in ("projection","verified-batch","orientation") for v in summary.values()):
        path.write_text(json.dumps(dict(stage="object",ccr_branches=flag_sites,bool_indices=index_sites,scaled_selects=scale_sites,aggregate_returns=returns,stack_offsets=stack_sites,**({"address_words":address_sites} if address_sites else {}),**({"word_guards":word_sites} if word_guards else {}),**({"mask_selects":mask_sites} if mask_sites else {}),assembly_checked=guarded,sound_port=audio,specialized={k:v["kind"] for k,v in summary.items()},
            verified={k:v["checks"] for k,v in summary.items() if "checks" in v},
            retained=retained,pixels="requires linked scene"),indent=2))
        print("IR68 3D",path,len(retained),"fonctions conservées sans transformation")
    else:
        path.unlink(missing_ok=True)
    ccr=dest.with_suffix(".ccr.json")
    if uses_2d or audio or scale_sites or returns or word_guards:
        ccr.write_text(json.dumps(dict(scene_2d=uses_2d,sound_port=audio,checked=guarded,ccr_branches=flag_sites,
                            bool_indices=index_sites,scaled_selects=scale_sites,aggregate_returns=returns,stack_offsets=stack_sites,**({"address_words":address_sites} if address_sites else {}),**({"word_guards":word_sites} if word_guards else {}),**({"mask_selects":mask_sites} if mask_sites else {})),indent=2))
    else:
        ccr.unlink(missing_ok=True)
    return summary

def optional_output(path, marker, content, legacy=None):
    """Ne retirer ou remplacer que les sorties signées par le générateur."""
    if path.is_symlink() or path.exists():
        current = None if path.is_symlink() or not path.is_file() else path.read_bytes()
        if current is None or (not current.startswith(marker) and current != legacy):
            if content is not None:
                raise FileExistsError(path)
            return
        if content is None:
            path.unlink()
            return
    if content is not None:
        path.write_bytes(content)


def emit_options(out, uv64, plan):
    from plane_uv68 import macros
    header = b"| IR68 generated UV64\n"
    uv = out.with_suffix(".uv64.inc")
    previous = macros().encode() if uv64 or uv.exists() else None
    optional_output(uv, header, header + previous if uv64 else None, previous)
    manifest = None
    if plan is not None:
        data = {"generator": "IR68 lekktor", **plan}
        manifest = (json.dumps(data, indent=2) + "\n").encode()
    optional_output(out.with_suffix(".lekktor.json"),
                    b'{\n  "generator": "IR68 lekktor",\n', manifest)


def compile_sprites(args, dest, work):
    """Traiter la banque adjacente au module Rust, sans option de contournement."""
    sources = [Path(s) for s in args if str(s).endswith(".rs") and Path(s).is_file()]
    banks = [s.with_suffix(".sprites") for s in sources if s.with_suffix(".sprites").is_file()]
    if not banks:
        return
    if len(banks) != 1:
        raise ValueError("Plusieurs banques de sprites pour le même objet")
    tool = work / "sprites68"
    src = Path(__file__).resolve().with_name("sprites68.rs")
    subprocess.run([args[0], "--edition=2021", "-O", str(src), "-o", str(tool)], check=True)
    subprocess.run([tool.resolve(), banks[0].resolve()], cwd=work, check=True)
    for name in ("bank", "idx", "desc", "scb", "stats"):
        (work/name).replace(dest.with_suffix(".sprites."+name))


def check_link(obj):
    """Calculer la carte de l'objet final avec les règles de la console."""
    from elf68 import link
    import hashlib
    report = obj.with_suffix('.link.json')
    raw = obj.read_bytes()
    image, layout = link(raw)
    layout.update(objet_sha256=hashlib.sha256(raw).hexdigest(),
                  image_sha256=hashlib.sha256(image).hexdigest(), octets=len(image))
    report.write_text(json.dumps(layout, indent=2, sort_keys=True))
    return layout


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--uv64", action="store_true", help="Émettre les macros MC68000 de lecture UV64 à côté de l’objet")
    p.add_argument('--word-guards',action='store_true',help="Contrôler les mots volatils et les booléens du profil LLVM 19")
    p.add_argument('--no-register-cache',action='store_true',help='Désactiver le cache de registres et les optimisations de produits signés')
    p.add_argument('--no-orientation',action='store_true',help="Conserver le calcul d'orientation de rustc")
    p.add_argument('--branches',choices=['legacy','strict','relax'],default='legacy',
                   help='Noyaux IR68 locaux : assemblage historique, tailles imposées ou relaxation')
    p.add_argument('--no-dbra',action='store_true',help='Utiliser SUBQ et BNE pour les lots')
    p.add_argument('--sret-rlib',type=Path,action='append',metavar='FICHIER',
                   help="Vérifier et corriger les retours indirects de cette rlib, option répétable")
    p.add_argument('--sret-local',action='store_true',
                   help="Contrôler aussi les retours indirects Rust définis dans cet objet")
    p.add_argument('--require-sret',action='store_true',
                   help="Refuser les appels sret reconnus mais non vérifiés")
    p.add_argument('--audit-rlib',type=Path,action='append',default=[],metavar='FICHIER',
                   help="Analyser les indicateurs et les sauvegardes d'une rlib MC68000, option répétable")
    p.add_argument('--pair-mode',choices=['guard','dense','hybrid'],default='guard',help='Convention miroir en registres, IR68 57 ou chargement groupé IR68 58')
    p.add_argument('--pair-asm',type=Path,help='Bloc miroir avec sélection de matrice en registres')
    p.add_argument('--ram',type=lambda x:int(x,0),help='Base du tableau RAM de triplets, optionnelle')
    p.add_argument('--check-link',action='store_true',
                   help="Vérifier l'objet complet avec elf68 et produire la carte .link.json")
    p.add_argument('--lekktor-table',type=Path,help="Table exhaustive de sélecteurs u8 à inclure dans le module Rust")
    p.add_argument('--lekktor-record',action='store_true',help="Activer les points de couverture Rust ir68_record")
    p.add_argument('--lekktor-profile',type=Path,help="256 compteurs big-endian de 32 bits, pour ordonner les chemins observés")
    p.add_argument('--out',type=Path,required=True,help='Nouvel objet ELF')
    p.add_argument('args',nargs=argparse.REMAINDER,help='-- chemin de rustc et arguments de compilation')
    a=p.parse_args()
    check(a.args[:1]==['--'] and len(a.args)>1 and a.out.suffix=='.o')
    if a.ram is not None:check(0<a.ram<0x800000 and a.ram%2==0)
    if a.audit_rlib:
        from audit68 import report as audit_libraries
        audit_libraries(a.audit_rlib,a.out.with_suffix('.rlib.json'))
    # Une seule invocation produit le code et son IR associé.
    with tempfile.TemporaryDirectory(dir=a.out.parent) as d:
        here=Path(d)
        command = a.args[1:]
        env = os.environ.copy()
        env.pop("IR68_LEKKTOR", None)
        plan = None
        if a.lekktor_table or a.lekktor_record or a.lekktor_profile:
            from lekktor68 import configure
            flags, env["IR68_LEKKTOR"], plan = configure(a.lekktor_table, a.lekktor_profile, a.lekktor_record, here)
            command = command + flags
        subprocess.run(command+['--emit=llvm-ir,obj,asm','--out-dir',d],check=True,env=env)
        ll,=here.glob('*.ll')
        obj=ll.with_suffix('.o')
        a.out.with_suffix('.s').write_bytes(ll.with_suffix('.s').read_bytes())
        a.out.with_suffix('.rust.o').write_bytes(obj.read_bytes())
        a.out.with_suffix('.ll').write_bytes(ll.read_bytes())
        compile_sprites(a.args[1:],a.out,here)
        report=optimize(ll,obj,a.out,a.ram,not a.no_register_cache,not a.no_dbra,a.pair_asm,a.pair_mode,not a.no_orientation,any('ir68_3d' in arg for arg in a.args),uses_2d=scene_2d('',a.args),branch_mode=a.branches,sret_libs=a.sret_rlib,require_sret=a.require_sret,word_guards=a.word_guards,sret_local=a.sret_local)
        from present68 import emit
        emit(ll.read_text(),a.out)
        emit_options(a.out, a.uv64, plan)
        print(a.out,len(report),'fonctions spécialisées')
        if a.check_link:
            layout=check_link(a.out)
            print(a.out,layout['octets'],'octets liés, relocalisations =',layout['relocalisations'])

