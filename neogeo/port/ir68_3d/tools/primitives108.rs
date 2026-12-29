//! Dictionnaire hors ligne. Entrée facultative de tuiles non ordonnées,
//! chaque enregistrement contient 256 rôles de couleur sur un octet.
use ir68_3d::{dictionary::{Budget,Index},primitives::{Primitive,signature},motif::Tile};
use std::collections::{BTreeMap,BTreeSet};
use std::path::Path;
type Key=[u8;128];
fn encode(p:[u32;256])->Key{
    let t=Tile::canonical(&p).expect("plus de trente couleurs");
    assert!(t.colors<=15,"séparer les couches avant l’apprentissage");
    t.layers[0].planes
}
fn add(keys:&mut BTreeSet<Key>,p:Primitive){keys.insert(encode(p.pixels()));}
fn generate()->(Vec<(Key,u8)>,usize){
    let mut seeds=BTreeSet::new();
    seeds.insert([0;128]);
    seeds.insert(encode([1;256]));
    for y in 0..16{
        for x in 0..16{
            let mut p=[0;256];p[y*16+x]=1;seeds.insert(encode(p));
            // Segments ancrés aux bords et par réflexion aux bords opposés.
            for axis in 0..2{
                let mut line=[0;256];
                for k in 0..=x {line[if axis==0{y*16+k}else{k*16+y}]=1;}
                seeds.insert(encode(line));
            }
            for (dx,dy) in [(2,1),(3,1),(1,2),(1,3),(2,2)]{
                if x+dx<=16 && y+dy<=16{
                    let mut patch=[0;256];
                    for j in y..y+dy{for i in x..x+dx{patch[j*16+i]=1;}}
                    seeds.insert(encode(patch));
                }
            }
            add(&mut seeds,Primitive::Corner{x:(2*x+2)as u8,y:(2*y+2)as u8});
            add(&mut seeds,Primitive::Join{x:(2*x+2)as u8,y:(2*y+2)as u8});
        }
    }
    let mut pools:[BTreeSet<Key>;3]=Default::default();
    for a in 0..=14i8{for b in 0..=14i8{
        if a==0&&b==0{continue;}
        for k in 1..=31{
            let c=k*(a as i16+b as i16);
            for back in [0u8,2]{
                add(&mut pools[(back/2)as usize],Primitive::Cut{a,b,c,back});
            }
        }
    }}
    for cx in (-12..=16).step_by(2){for cy in (-12..=16).step_by(2){
        for r in 1..=42{add(&mut pools[2],Primitive::Disk{cx,cy,r});}
    }}
    let mut out:Vec<(Key,u8)>=seeds.iter().map(|&k|(k,0)).collect();
    let n=out.len();
    let mut queue=pools.map(|pool|{
        let mut v=pool.into_iter().collect::<Vec<_>>();
        // Éviter de concentrer les petites signatures dans les premiers seaux.
        v.sort_by_key(|key|signature(key).rotate_left(15).wrapping_mul(0x9e3779b1));v.into_iter()
    });
    loop{
        let mut done=true;
        for (i,pool) in queue.iter_mut().enumerate(){
            if let Some(k)=pool.next(){
                done=false;
                if seeds.insert(k){out.push((k,1+i as u8));}
            }
        }
        if done{break;}
    }
    (out,n)
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    assert!((2..=3).contains(&args.len()),"primitives108 dossier [tuiles]");
    let root=Path::new(&args[1]);
    let (generic,minimum)=generate();
    assert!(generic.len()>=8192 && minimum<=1024);
    let mut trained=BTreeMap::new();
    if let Some(path)=args.get(2){
        let input=std::fs::read(path).unwrap();
        assert_eq!(input.len()%256,0);
        for p in input.chunks_exact(256){
            *trained.entry(encode(core::array::from_fn(|i|p[i]as u32))).or_insert(0usize)+=1;
        }
    }
    let mut ranked=trained.into_iter().collect::<Vec<_>>();
    ranked.sort_by_key(|(_,n)|std::cmp::Reverse(*n));
    eprintln!("socle {minimum}, génériques {}, modèles {}",generic.len(),ranked.len());
    println!("profile,kib,slots,planes,index,seed,cut,bicolor,disk,model");
    for kib in [256,512,1024]{
        let cap=Budget::from_kib(kib).unwrap();
        let size=cap.slots();
        for mixed in [false,true]{
            if mixed && args.len()<3 {continue;}
            let profile=if mixed{"mixed"}else{"generic"};
            let stem=root.join(format!("{profile}{kib}"));
            let take=if mixed{size/2}else{size};
            let mut keys=BTreeSet::new();
            let mut planes=vec![];
            let mut index=BTreeMap::new();
            let mut family=[0usize;5];
            let iter=generic[..take].iter().copied()
                .chain(ranked.iter().map(|&(k,_)|(k,4)))
                .chain(generic[take..].iter().copied());
            for (p,group) in iter{
                if !keys.insert(p){continue;}
                let slot=(planes.len()/128)as u16;
                assert!(index.insert(signature(&p),slot).is_none(),"collision en banque");
                family[group as usize]+=1;
                planes.extend(p);
                if keys.len()==size{break;}
            }
            assert_eq!(planes.len(),cap.planes());assert_eq!(planes[..128],[0;128]);
            let mut bytes=vec![];
            for (key,slot) in index{bytes.extend(key.to_be_bytes());bytes.extend(slot.to_be_bytes());}
            let table=Index::read(&bytes,size).unwrap();
            for (i,k) in planes.chunks_exact(128).enumerate(){
                assert_eq!(table.candidate(signature(k.try_into().unwrap())),Some(i as u16));
            }
            std::fs::write(stem.with_extension("chr"),planes).unwrap();
            std::fs::write(stem.with_extension("idx"),bytes).unwrap();
            println!("{profile},{kib},{size},{},{},{},{},{},{},{}",cap.planes(),cap.index(),family[0],family[1],family[2],family[3],family[4]);
        }
    }
}
