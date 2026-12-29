use ir68_3d::vertex_plan::{Input,Plan,Route};
use std::{fs,path::Path};
fn main() {
    let src=std::env::args().nth(1).unwrap();
    let dst=std::env::args().nth(2).unwrap();
    let dst=Path::new(&dst);
    let group=!cfg!(reference_scalar);
    for id in std::env::args().skip(3) {
        let old=Path::new(&src);
        let raw=fs::read(old.join(format!("{id}.input"))).unwrap();
        let mut cursor=0;
        let mut take=|n| {let a=cursor;cursor+=n;&raw[a..cursor]};
        let word=|a:&[u8]|u16::from_be_bytes(a.try_into().unwrap()) as usize;
        // Compteurs DBRA, 0xffff signifie zéro dans les paquets source.
        let count=|a:&[u8]|(word(a)+1)&65535;
        let (np,nc,nr)=(count(take(2)),count(take(2)),count(take(2)));
        assert!(nr>0,"Aucune référence de dessin");
        let mut v=vec![];
        for _ in 0..np {
            v.push(Input::Point(std::array::from_fn(|_|i32::from_be_bytes(take(4).try_into().unwrap()))));
        }
        for _ in 0..nc {
            v.push(Input::Crossing(std::array::from_fn(|_|i32::from_be_bytes(take(4).try_into().unwrap()))));
        }
        let refs:Vec<_>=(0..nr).map(|_|{let x=word(take(2));assert_eq!(x%4,0);x/4}).collect();
        let plan=if group {Plan::compile(&v,&refs)} else {Plan::new(&v,&refs,false)}.unwrap();
        assert!(plan.inputs().len()<=8192 && nr<=0xe00/4,"Limites du profil mémoire");
        let items=plan.inputs();
        let count=|r|items.iter().filter(|x|x.route(group)==r).count();
        let (scalar,clip)=(count(Route::Scalar),count(Route::Clip));
        let fast=items.len()-scalar-clip;
        let mut bytes=vec![];
        let w=|x:usize|u16::try_from(x).unwrap().to_be_bytes();
        let mut used=0;
        let mut buf=Vec::<u8>::new();
        if group {
            for s in 0..=16 {
                let n=count(Route::Batch(s));
                if n>0 {
                    assert!(n<=4095,"Déplacement signé du pointeur de lot");
                    buf.extend(w(n));buf.extend(w(s as usize));
                    for p in &items[used..used+n] {
                        let Input::Point(v)=p else {unreachable!()};
                        for x in v {buf.extend(x.to_be_bytes());}
                    }
                    used+=n;
                }
            }
            buf.extend(w(0));
        }
        if group {
            bytes.extend(w(scalar));bytes.extend(w(clip));
        }else{
            bytes.extend(w(scalar-1));bytes.extend(w(clip-1));
        }
        bytes.extend(w(nr-1));
        bytes.extend(buf);
        for i in &items[used..] {
            let axes:&[i32]=match i {Input::Point(p)=>p, Input::Crossing(pair)=>pair};
            for a in axes {bytes.extend(a.to_be_bytes());}
        }
        for (&idx,&r) in plan.indices().iter().zip(&refs) {
            assert_eq!(items[idx],v[r]);
            bytes.extend(w(idx*4));
        }
        bytes.extend(&raw[cursor..]);
        // Référence de test séparée. Elle n'est jamais lue par l'éditeur de liens.
        let origin=old.join(format!("{id}.points"));
        let original=if origin.exists() {Some(fs::read(origin).unwrap())}else{None};
        if let Some(ref bytes)=original { assert_eq!(bytes.len(),4*v.len()); }
        let mut expected=vec![];
        for i in items {
            let xy=match *i {
                Input::Point(p)=>ir68_3d::perspective::wide(p)
                    .map(|v|ir68_3d::projection::screen(v,[160,84])).unwrap_or([-32766;2]),
                Input::Crossing([x,y,z,u,v,w])=>ir68_3d::near_cut::crossing([x,y,z],[u,v,w])
                    .unwrap_or([-32766;2])
            };
            for axis in xy {expected.extend(axis.to_be_bytes());}
        }
        if let Some(bytes)=original {
            for (&j,&r) in plan.indices().iter().zip(&refs) {
                assert_eq!(&expected[j*4..j*4+4],&bytes[r*4..r*4+4],"Référence de projection");
            }
        }
        fs::write(dst.join(format!("{id}.points")),expected).unwrap();
        fs::write(dst.join(format!("{id}.input")),&bytes).unwrap();
        println!("{id},{np},{nc},{fast},{scalar},{clip},{},{}",raw.len(),bytes.len());
    }
}
