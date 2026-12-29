//! Passe obligatoire des ressources .sprites. Les entrées représentent
//! les poses complètes, avant affectation des numéros de tuiles C-ROM.
#[path="../ir68_2d/src/silhouette.rs"]
mod silhouette;
use silhouette::{columns,Mode};
use std::{env,fs,collections::HashMap,io::{Read,Cursor}};
fn word(r:&mut Cursor<Vec<u8>>)->u16{
    let mut b=[0;2];r.read_exact(&mut b).expect("en-tête tronqué");u16::from_be_bytes(b)
}
fn main(){
 let args:Vec<_>=env::args_os().collect();
 let mut r=Cursor::new(fs::read(&args[1]).unwrap());
 let mut magic=[0;4];r.read_exact(&mut magic).unwrap();assert_eq!(&magic,b"IRSP");
 assert_eq!(word(&mut r),1);
 let base=(word(&mut r) as u32)<<16|word(&mut r) as u32;
 assert!(base<524288);
 let mut ids:HashMap<[u8;128],u32>=HashMap::new();
 let (mut rom,mut index,mut desc,mut scb)=(Vec::new(),Vec::new(),Vec::new(),Vec::new());
 let (mut poses,mut raw,mut cols,mut kept,mut optimized)=(0,0,0,0,0);
 while r.position()<r.get_ref().len() as u64 {
    let (w,h)=(word(&mut r) as usize,word(&mut r) as usize);
    let (ax,ay)=(word(&mut r) as i16,word(&mut r) as i16);
    assert!((1..=381).contains(&w) && (1..=16).contains(&h));
    let mut inks=vec![0;w*h];r.read_exact(&mut inks).unwrap();
    let mut b=vec![0;w*h*128];r.read_exact(&mut b).unwrap();
    index.extend(u32::try_from(desc.len()).unwrap().to_be_bytes());
    poses+=1;raw+=w*h;cols+=w;
    let before=scb.len();
    for x in 0..w {
       let col=&b[x*h*128..(x+1)*h*128];
       let ink=&inks[x*h..(x+1)*h];
       // Ne jamais fusionner deux palettes. Les tuiles vides n'imposent aucune couleur.
       let mut useful=ink.iter().zip(col.chunks_exact(128)).filter(|(_,t)|t.iter().any(|&v|v!=0)).map(|(&p,_)|p);
       let palette=useful.next().unwrap_or(0);
       let merge=useful.all(|p|p==palette);
       columns(col,h as u8,if merge {Mode::Repack}else{Mode::Aligned},|s|{
          kept+=1;
          desc.extend(((16*x+s.x as usize) as i16).checked_sub(ax).unwrap().to_be_bytes());
          desc.extend((s.y as i16).checked_sub(ay).unwrap().to_be_bytes());
          desc.extend(u32::try_from(scb.len()).unwrap().to_be_bytes());
          desc.extend((s.height() as u16).to_be_bytes());
          for (j,tile) in s.tiles.chunks_exact(128).enumerate(){
             let id=*ids.entry(tile.try_into().unwrap()).or_insert_with(||{
                let id=base+(rom.len()/128) as u32;
                assert!(id<524288,"C-ROM supérieure à 64 Mio");
                rom.extend_from_slice(tile);id
             });
             let pal=if merge {palette}else{ink[s.y as usize/16+j]};
             scb.extend((id as u16).to_be_bytes());
             scb.extend([pal,((id>>16) as u8)<<4]);
          }
       }).unwrap();
    }
    if scb.len()-before<w*h*4 {optimized+=1;}
    desc.extend([0u8;10]);
 }
 assert!(poses>0);
 fs::write("bank",rom).unwrap();
 fs::write("idx",index).unwrap();
 fs::write("desc",desc).unwrap();
 fs::write("scb", &scb).unwrap();
 let report=format!("poses={poses} reduced={optimized} columns={cols} active={kept} tiles={raw} sent={} unique={} base={base}\n",scb.len()/4,ids.len());
 print!("{}",report);
 fs::write("stats",report).unwrap();
}
