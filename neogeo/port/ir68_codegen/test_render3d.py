"""Tests autonomes du profil 3D. Aucune ressource de jeu."""
import unittest,struct,tempfile,json,sys
from pathlib import Path
from dataclasses import replace
from rendercheck import Surface,View,publish_3d,verify
from verify68 import Mismatch,verify_batch
from batch114t import check_link,PRE,START,BODY,END,specialize
from object51 import Object
from elf68 import link

TOOLS=None

class Gates(unittest.TestCase):
    def test_bool_index(self):
        from bool68 import indices,VERSION
        ir="""define internal fastcc void @choose(i8 %a) {
start:
  %cmp = icmp ne i8 %a, 11
  %j = zext i1 %cmp to i32
  %slot = getelementptr inbounds i8, ptr %base, i32 %j
  ret void
}"""
        a="choose:\n sub.b #11, %d4\n sne %d4\n move.w %d2, %d1\n rts\n.Lfunc_end8:\n .ident "+VERSION+"\n"
        fixed,sites=indices(a,ir)
        self.assertIn("and.b #1, %d4",fixed)
        self.assertEqual(len(sites),1)
        self.assertEqual(indices(fixed,ir),(fixed,[]))
        for test in (ir.replace('zext','sext'),ir.replace('ne i8','eq i8'),ir.replace('i32 %j','i32 %other'),ir.replace('ret void','call void @use(i1 %cmp)')):
            self.assertEqual(indices(a,test),(a,[]))
        for test in (a.replace(VERSION,"unknown"),a.replace('move.w','bne'),a.replace('move.w','movea.w'),a.replace('#11','#10')):
            self.assertEqual(indices(test,ir),(test,[]))

    def test_packed_local(self):
        from flags68 import spills
        s=" suba.l #40, %sp\n movem.l %d0, (24,%sp)\n move.b %d3, (26,%sp)\n movem.l (24,%sp), %d3\n adda.l #40, %sp\n.Lfunc_end0:\n"
        fixed,_=spills(s)
        self.assertIn("movem.l (40,%sp), %d3",fixed)
        self.assertIn("move.b %d3, (26,%sp)",fixed)

    def test_btst_after_copy(self):
        from flags68 import protect
        seq=' btst %d3, %d1\n move.w %d4, %d3\n bne .LBB47_68\n'
        compiler=' .ident "rustc version 1.85.1 (4eb161250 2025-03-15)"\n'
        fixed,sites=protect(seq+compiler)
        self.assertIn('beq .Lir68_ccr_',fixed)
        self.assertEqual(fixed.count('move.w'),2)
        self.assertIn('bne .Lir68_ccr_',protect(seq)[0])
        self.assertFalse(protect(fixed)[1])
        self.assertIn('bne .LBB',protect(seq.replace('move.w','add.w')+compiler)[0])

    def test_btst_version(self):
        from flags68 import protect
        s=" btst %d0, %d1\n bne .LBB0_2\n"
        self.assertFalse(protect(s)[1])
        self.assertTrue(protect(s+' .ident "rustc version 1.85.1 (4eb161250 2025-03-15)"\n')[0].startswith(" btst %d0, %d1\n beq"))
    def test_spill_group(self):
        from flags68 import spills
        s=" suba.l #20, %sp\n movem.l %d0, (12,%sp)\n movem.l %d1, (14,%sp)\n movem.l (12,%sp), %d3\n movem.l (8,%sp), %d5/%d7\n adda.l #20, %sp\n.Lfunc_end0:\n"
        v,_=spills(s)
        self.assertIn("movem.l (20,%sp), %d7",v)

    def test_compare_after_join(self):
        from flags68 import protect
        s=" cmpi.w #0, %d3\n bmi .LBB4_8\n move.l %d1, %a4\n movem.l %d0, (180,%sp)\n.LBB4_8:\n move.w %d5, %d6\n beq .LBB4_12\n"
        self.assertEqual(protect(s)[0].count("cmpi.w"),2)
        self.assertFalse(protect(s.replace("%d6","%d3"))[1])
        self.assertFalse(protect(s+" bra .LBB4_8\n")[1])

    def test_compare_spill_move_reload(self):
        from flags68 import protect
        s=" cmpi.w #0, %d1\n movem.l (16,%sp), %d1\n move.w %d1, %d2\n movem.l (56,%sp), %d5\n beq .LBB21_29\n"
        fixed,changes=protect(s)
        self.assertEqual(changes,[5])
        self.assertEqual(fixed.count("movem.l"),4)
        self.assertLess(fixed.index("beq"),fixed.index("movem.l"))
        self.assertFalse(protect(s.replace(" move.w %d1, %d2\n",""))[1])

    def test_compiler_scene(self):
        if not TOOLS:self.skipTest("Exécuter test_render3d.sh avec le kit")
        from compiler import compile_scene
        with tempfile.TemporaryDirectory() as d:
            src=Path(d)/"input"
            src.mkdir()
            work=Path(d)/"out"
            # Deux points identiques, un point mort et aucune coupe.
            a=struct.pack(">iii",0,0,16384)
            raw=struct.pack(">HHH",2,65535,1)+a+bytes(12)+a+struct.pack(">HHH",8,0,65535)
            (src/"A.input").write_bytes(raw)
            (src/"palette").write_bytes(bytes(32))
            (src/"A.idx").write_bytes(bytes([3])*64)
            def render(work,keys):
                (work/"tiles.bin").write_bytes(bytes(64)+bytes([3])*64)
            def package(work,keys):
                self.assertEqual((work/"A.points").read_bytes(),bytes.fromhex("00a00054"))
                packet=(work/"A.input").read_bytes()
                self.assertEqual(packet,bytes.fromhex("00000000000100010000")+a+bytes.fromhex("000000000000ffff"))
                self.assertTrue((work/"solid.bin").is_file())
                # Un noyau de test à sortie connue, indépendant du générateur.
                data=self.rom[:]
                code=bytes.fromhex("207c00100000 20bc00a00054 207c00100000 203c03030303 720f 20c0 51c9fffc 30bc0001 4e71")
                for offset,block in [(0x280,packet),(0x1000,code)]:
                    for j,v in enumerate(block):data[4096+((offset+j)^1)]=v
                return data,replace(self.s,projected=0x100c,stop=0x1024),[0x200]
            dest=work/"x.neo"
            compile_scene(src,work,["A"],TOOLS,render,package,dest)
            self.assertTrue(dest.exists())
            (src/"A.idx").write_bytes(bytes(64))
            with self.assertRaises(Mismatch):
                compile_scene(src,work,["A"],TOOLS,render,package,dest)

    def setUp(self):
        # Une couleur uniforme. La première écriture simule XY, la suite le dessin.
        self.s=Surface(0x1000,0x1014,0x1004,8,8,0x100000,0x100040)
        self.v=View("A",0x200,b"XYZ!",bytes([3])*4,bytes([3])*64,bytes(32))
        self.rom=bytearray(4096+0x100000+131072)
        struct.pack_into("<4sII",self.rom,0,b"NEO\1",1048576,131072)
        p=bytearray(1048576)
        struct.pack_into(">II",p,0x200,0x280,0x300)
        p[0x280:0x284]=self.v.source
        # Un mot XY, puis quinze autres longs et l’identifiant du motif.
        code=bytes.fromhex("207c00100000 203c03030303 20c0 720e 20c0 51c9fffc 30bc0001 4e71")
        self.s=replace(self.s,projected=0x100e,stop=0x101a)
        p[0x1000:0x1000+len(code)]=code
        self.rom[4096:4096+1048576:2],self.rom[4097:4096+1048576:2]=p[1::2],p[::2]
        self.rom[4096+1048576+32:4096+1048576+64]=bytes([0x33])*32

    def test_clobber(self):
        import runpy
        check=runpy.run_path(str(Path(__file__).resolve().parents[1]/"ir68_3d/tools/ccr.py"))["check_assembly"]
        for code in ["sub.l #64, %d2\nmove.l %a3, %d2\nblt .skip", "sub.l #65535, %d0\nmove.l %d2, %d0\nbhi .loop"]:
            with self.assertRaises(ValueError):check(code)
        check("sub.l #64, %d2\nmove.l %a3, %a2\nblt .skip")

    def test_branch_copy(self):
        from flags68 import protect
        seq="  sub.l #7, %d4\n  move.w %d5, %d2\n  bne .LBB2_2\n"
        fixed,sites=protect(seq)
        self.assertEqual(len(sites),1)
        self.assertLess(fixed.index("bne"),fixed.index("move.w"))
        self.assertEqual(fixed.count("move.w"),2)
        self.assertFalse(protect(fixed)[1])
    def test_reused_flags(self):
        from flags68 import protect
        seq="  cmpi.w #0, %d1\n  bne .LBB2_4\n  move.w %d2, %d1\n.LBB2_4:\n  bne .LBB2_6\n"
        fixed,sites=protect(seq)
        self.assertTrue(sites)
        self.assertIn("bra .LBB2_4_unchanged",fixed)
        self.assertFalse(protect(fixed)[1])
    def test_ccr_before_stack_reload(self):
        from flags68 import protect
        seq="  sub.l #4032, %d0\n  move.l %d1, %d3\n  movem.l (44,%sp), %d7\n  bcc .LBB20_23\n"
        fixed,sites=protect(seq)
        self.assertEqual(len(sites),1)
        self.assertLess(fixed.index("bcc"),fixed.index("move.l"))
        self.assertEqual(fixed.count("movem.l"),2)
        self.assertFalse(protect(fixed)[1])
        self.assertFalse(protect(seq.replace("%d3","%a3"))[1])
        self.assertFalse(protect(seq.replace("  move.l %d1, %d3\n",""))[1])
    def test_loop_counter_flag(self):
        from flags68 import protect
        seq=".LBB11_2:\n  add.w #-1, %d5\n  move.w %d0, %d3\n  bne .LBB11_2\n"
        fixed,sites=protect(seq)
        self.assertEqual(len(sites),1)
        self.assertIn("tst.w %d5\n  bne",fixed)
        self.assertFalse(protect(fixed)[1])
        for alt in (seq.replace("%d3","%a3"),seq.replace("%d3","%d5"),
                    seq.replace("-1","1"),seq.replace("bne","beq"),seq.split("\n",1)[1]):
            self.assertFalse(protect(alt)[1])

    def test_preserve_carry_across_store(self):
        from flags68 import protect
        seq="  sub.w %d5, %d4\n  movem.l %d6, (16,%sp)\n  move.w %d6, %d5\n  bcs .LBB2_2\n"
        fixed,sites=protect(seq)
        self.assertEqual(len(sites),1)
        self.assertLess(fixed.index("bcs"),fixed.index("movem.l"))
        self.assertEqual(fixed.count("movem.l"),2)
        self.assertFalse(protect(fixed)[1])
    def test_unsigned_extrema(self):
        from flags68 import protect
        seq="  move.w %d4, %d1\n  sub.w %d5, %d1\n  move.w %d4, %d1\n  bhi .LBB4_1\n  move.w %d5, %d1\n.LBB4_1:\n  bcs .LBB4_2\n"
        fixed,sites=protect(seq)
        self.assertIn(".LBB4_1:\n    cmp.w %d5, %d4\n  bcs",fixed)
        self.assertFalse(protect(fixed)[1])
        self.assertNotIn("cmp.w",protect(seq.replace("%d1","%d4"))[0])
        self.assertNotIn("cmp.w",protect(seq+"  bra .LBB4_1\n")[0])
    def test_unsigned_extrema_with_spill(self):
        from flags68 import protect
        seq="  move.w %d1, %d2\n  sub.w %d6, %d2\n  move.w %d1, %d2\n  move.b (24,%sp), %d5\n  bhi .LBB36_104\n  move.w %d6, %d2\n.LBB36_104:\n  bcs .LBB36_106\n  move.w %d6, %d1\n"
        fixed,sites=protect(seq)
        self.assertIn(".LBB36_104:\n    cmp.w %d6, %d1\n  bcs",fixed)
        self.assertLess(fixed.index("bhi"),fixed.index("move.b"))
        self.assertFalse(protect(fixed)[1])
        for reg in ("%d1","%d6","%d2"):
            self.assertNotIn("cmp.w",protect(seq.replace("%d5",reg))[0])
    def test_movem_slots(self):
        from flags68 import spills
        seq="  suba.l #48, %sp\n  movem.l %d0, (18,%sp)\n  movem.l %a2, (20,%sp)\n  movem.l (18,%sp), %d3\n  move.l (52,%sp), %d5\n  adda.l #48, %sp\n  rts\n.Lfunc_end1:\n"
        result,offsets=spills(seq)
        self.assertEqual(offsets,[18])
        self.assertEqual(result.count("(48,%sp)"),2)
        self.assertIn("(56,%sp)",result)
        self.assertEqual(result.count("#52, %sp"),2)
        self.assertFalse(spills(result)[1])

    def test_constant(self):
        self.assertEqual(verify(self.rom,self.s,[self.v])['A']['pixels'],64)
    def test_no_publication(self):
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/'x.neo'
            publish_3d(path,self.rom,self.s,[self.v])
            for i in [4096+(0x1009^1),4096+(0x1019^1),4096+0x300,4096+1048576+32,4096+0x280]:
                broken=self.rom[:]
                broken[i]^=1
                with self.assertRaises(Mismatch):
                    publish_3d(path,broken,self.s,[self.v])
                self.assertEqual(path.read_bytes(),self.rom)
    def test_empty(self):
        with self.assertRaises(Mismatch):verify(self.rom,self.s,[])
    def test_wrong_points(self):
        with self.assertRaises(Mismatch):verify(self.rom,self.s,[replace(self.v,points=bytes(4))])
    def test_wrong_pixel(self):
        with self.assertRaises(Mismatch):verify(self.rom,self.s,[replace(self.v,pixels=bytes(64))])
    def test_timeout(self):
        with self.assertRaises(Mismatch):verify(self.rom,replace(self.s,limit=30),[self.v])
    def test_wrong_code(self):
        code=PRE+bytes.fromhex("00004000")+START+BODY+END
        with self.assertRaises(Mismatch):verify_batch(code,bytes.fromhex("4e75"),[(0,[(1,-2,22222)])])

def mobile(path):
    from verify68 import run,require
    audit=json.loads(path.with_suffix(".3d.json").read_text())
    require([v["center"] for v in audit["verified"].values()]==[[160,112]],"Centre dynamique")
    values=[[0,0,18000],[0,0,19000],[11,22,32],[0,0,64],[-15,100,57000]]
    def simulate(elf,points):
        code,layout=link(elf.read_bytes())
        mem=bytearray(0x110000)
        mem[4096:4096+len(code)]=code
        mem[0x800:0x80a]=bytes.fromhex("302f0006 c1ef000a 4e75")
        sp=0x10fe00
        pc=layout["symboles"]["camera"]
        struct.pack_into(">II",mem,0,sp,pc)
        n=len(points)
        struct.pack_into(">5I",mem,sp,0x6000,0x20000,n,0x100000,n)
        for i,p in enumerate(points):struct.pack_into(">iii",mem,0x20000+12*i,*p)
        cpu=run(mem,[0]*15+[sp],pc,0x6000,0x100000,0x100000+n*4,sp-1024)
        require(cpu[0]&1 and cpu[15]==sp+4,"Retour caméra")
        return mem[0x100000:0x100000+4*n]
    from verify68 import vectors
    for shift,points in vectors():
        if not points:continue
        expected=bytearray()
        for x,y,z in points:
            k=min(32767,(1<<23)//(z>>(shift+6)))
            expected+=struct.pack(">hh",160+(((x>>shift)*k)>>21),112-(((y>>shift)*k)>>21))
        require(simulate(path,points)==expected,f"Caméra incorrecte bande {shift}")
    for points in [[],values,values[::-1],values*5]:
        xy=simulate(path,points)
        require(xy==simulate(path.with_suffix(".rust.o"),points),"Caméra divergente")
        if points==values:require(xy[:16]==bytes.fromhex("00a00070 00a00070 80028002 00a00070"),"Erreur de centre "+xy.hex())
    print("OK camera 320 x 224, mouvements et plan proche")

def project(path):
    mobile(path.with_name("camera.o"))
    report=json.loads(path.with_suffix(".json").read_text())
    audit=json.loads(path.with_suffix(".3d.json").read_text())
    if not audit['assembly_checked'] or audit['verified']['transform_xyz']['points']!=1241:
        raise RuntimeError("Passe absente")
    elf=path.read_bytes()
    code,meta=link(elf)
    p=bytearray(4096)+code
    result=check_link(elf,meta,p,report)['transform_xyz']
    for pos in [result['address']+65,result['table']+80]:
        p[pos]^=1
        try:check_link(elf,meta,p,report)
        except Mismatch:pass
        else:raise RuntimeError("Corruption au lien acceptée")
        p[pos]^=1
    original=Object(path.with_suffix(".rust.o").read_bytes())
    for name in ['.text.transform_xyz','.rela.text.transform_xyz']:
        obj=Object(bytes(original.raw))
        obj.raw[obj.sh[obj.names.index(name)][4]+3]^=1
        raw=bytes(obj.raw)
        if specialize(obj,'transform_xyz') or obj.raw!=raw:
            raise RuntimeError("Transformation indue")
    print("OK transform_xyz, tables, code, repli et relocations")

if __name__=="__main__":
    if len(sys.argv)>1:
        project(Path(sys.argv.pop(1)))
        TOOLS=Path(sys.argv.pop(1))
    unittest.main()
