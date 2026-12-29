use ir68_3d::fix_search::{Index,Node};
use std::{fs,fmt::Write,path::Path};
fn emit(n:&Node,code:&mut String,label:&mut usize) {
    match n {
        Node::Leaf(i)=>writeln!(code,"    move.w #{i},d0\n    rts").unwrap(),
        Node::Split {pixel,below,left,right}=>{
            let p=*pixel as usize;
            let offset=320*(p/8)+p%8;
            let id=*label; *label+=1;
            writeln!(code,"    cmpi.b #{below},{offset}(a0)\n    blo.w lt{id}").unwrap();
            emit(right,code,label);
            writeln!(code,"lt{id}:").unwrap();
            emit(left,code,label);
        }
    }
}
fn main(){
    let arg=std::env::args().nth(1).unwrap();
    let b=Path::new(&arg);
    let data=fs::read(b.join("tiles.bin")).unwrap();
    assert_eq!(data.len()%64,0);
    let tiles:Vec<[u8;64]>=data[64..].chunks_exact(64).map(|p|p.try_into().unwrap()).collect();
    let idx=Index::new(&tiles).unwrap();
    for (i,tile) in tiles.iter().enumerate(){assert_eq!(idx.find(tile),Some(i as u16+1));}
    let mut code=String::from("    org $9000\n");
    if let Some(root)=idx.root(){emit(root,&mut code,&mut 0);}
    else {code.push_str("    moveq #0,d0\n    rts\n");}
    fs::write(b.join("lookup.s"),code).unwrap();
    let mut table=Vec::new();
    for i in 0u8..16 {table.extend([i;4]);}
    for &id in idx.solid_ids(){table.extend(id.to_be_bytes());}
    fs::write(b.join("solid.bin"),table).unwrap();
}
