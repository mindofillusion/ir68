//! Carte FIX 40 × 32 en ordre colonne. La fenêtre 320 × 200 occupe les lignes
//! de tuiles 3 à 27. La tuile 0 est entièrement transparente.
//!
//! ```
//! use ir68_3d::fixmap::{runs,Direction,Map};
//! let mut map:Map=[0;1280];
//! map[3]=9; map[35]=10;
//! let mut writes=Vec::new();
//! runs(&[0;1280],&map,Direction::Row,0,|addr,data|writes.push((addr,data.len())));
//! assert_eq!(writes,[(0x7003,2)]);
//! ```
use crate::transfer::changes;
pub type Map=[u16;1280];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Direction { Column, Row }
impl Direction {
    pub const fn step(self)->u16{match self {Self::Column=>1,Self::Row=>32}}
}
/// Les deux cartes appartiennent au même plan FIX, marges comprises.
/// Une chaîne peut inclure jusqu'à gap mots inchangés entre deux modifications.
/// Rétablir le pas vidéo à 1 après la dernière écriture.
pub fn runs(old:&Map,new:&Map,dir:Direction,gap:u16,mut emit:impl FnMut(u16,&[u16])){
    let mut group=|base:u16,a:&[u16],b:&[u16]|{
        let _=changes(Some(a),b,gap,|r|{
            let i=r.start as usize;
            emit(base+dir.step()*r.start,&b[i..i+r.len as usize]);
        });
    };
    match dir {
        Direction::Column=>group(0x7000,old,new),
        Direction::Row=>{
            let mut a=[0u16;40];let mut b=a;
            for y in 0..32 {
                for x in 0..40 {a[x]=old[32*x+y];b[x]=new[32*x+y];}
                group(0x7000+y as u16,&a,&b);
            }
        }
    }
}
/// Construction sur l'hôte. En cas de dépassement, aucune tuile n'est écrasée.
#[cfg(not(target_arch="m68k"))]
pub mod offline {
    use super::Map;
    use crate::{tiles,planes::Planes};
    use std::{collections::BTreeMap,vec::Vec};
    pub struct Bank {
        pub(crate) index:BTreeMap<[u8;32],u16>,
        data:Vec<[u8;32]>,
        max:usize
    }
    impl Bank{
        /// La capacité inclut la tuile transparente.
        pub fn new(max:usize)->Option<Self>{
            if max==0 || max>4096{return None;}
            let mut b=Self{index:BTreeMap::new(),data:Vec::new(),max};
            b.data.push([0;32]);b.index.insert([0;32],0);Some(b)
        }
        pub fn tiles(&self)->&[[u8;32]]{&self.data}
        /// Pas de mutation partielle si le cadre ne tient pas en S-ROM.
        pub fn frame(&mut self,src:&Planes,palette:u8)->Option<Map>{
            if palette>=16{return None;}
            let old=self.data.len();
            let mut map=[0u16;1280];
            let mut p=[0u8;64];
            for x in 0..40 {for y in 0..25 {
                for i in 0..64 {
                    p[i]=src.index((8*x+i%8)as u16,(8*y+i/8)as u16)?;
                }
                let raw=tiles::fix(&p)?;
                let k=if let Some(&v)=self.index.get(&raw){v}else{
                    if self.data.len()==self.max{
                        for key in self.data.drain(old..){self.index.remove(&key);}
                        return None;
                    }
                    let id=self.data.len() as u16;
                    self.data.push(raw);self.index.insert(raw,id);id
                };
                if k!=0{map[32*x+y+3]=k|((palette as u16)<<12);}
            }}
            Some(map)
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn limits(){
        use offline::Bank;
        use crate::planes::Planes;
        let mut v=[0;32000];v[0]=255;v[1]=128;
        let p=Planes::new(&v).unwrap();
        let mut b=Bank::new(2).unwrap();
        assert!(b.frame(&p,0).is_none());
        assert_eq!(b.tiles().len(),1);
        assert!(b.index.len()==1 && Bank::new(4097).is_none());
        let mut b=Bank::new(3).unwrap();
        assert!(b.frame(&p,16).is_none());
        let map=b.frame(&p,15).unwrap();
        assert_eq!((map[3],map[35]),(0xf001,0xf002));
        assert_eq!(b.frame(&p,15).unwrap(),map);
    }
    #[test]fn replay(){
        let mut a=[0u16;1280];
        let mut b=a;
        for i in 0..1280{a[i]=(i%7)as u16;b[i]=if i%3==0{9}else{a[i]};}
        for d in [Direction::Column,Direction::Row] {for gap in [0,1,2,65535]{
            let mut dst=a;
            runs(&a,&b,d,gap,|addr,words|{
                for (j,&v) in words.iter().enumerate(){dst[(addr-0x7000)as usize+j*d.step()as usize]=v;}
            });
            assert_eq!(dst,b);
        }}
    }
}
