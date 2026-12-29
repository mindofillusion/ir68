//! Reconnaissance exacte de motifs FIX de 8 × 8 pixels, sans carte précalculée.
//! Le constructeur reçoit des indices de palette de 0 à 15. L'identifiant
//! matériel d'un motif est sa position dans la tranche plus un. Zéro reste libre.
//!
//! ```
//! use ir68_3d::fix_search::Index;
//! let mut diagonal = [0;64];
//! for i in 0..8 { diagonal[i*9]=5; }
//! let bank = [[2;64],diagonal];
//! let index = Index::new(&bank).unwrap();
//! assert_eq!(index.find(&diagonal),Some(2));
//! diagonal[1]=5;
//! assert_eq!(index.find(&diagonal),None);
//! ```
use std::{boxed::Box,vec::Vec};

/// Une feuille propose un candidat. Toujours vérifier les 64 indices avant
/// d'utiliser le résultat pour un motif absent de la banque de compilation.
pub enum Node {
    Leaf(u16),
    Split { pixel:u8, below:u8, left:Box<Node>, right:Box<Node> },
}

pub struct Index<'a> {
    bank:&'a [[u8;64]],
    solid:[u16;16],
    root:Option<Node>,
}

fn build(bank:&[[u8;64]],ids:&mut [u16])->Option<Node> {
    if ids.len()==1 { return Some(Node::Leaf(ids[0])); }
    let mut best=(usize::MAX,0,0);
    for pixel in 0..64 {
        let mut hist=[0usize;16];
        for &id in ids.iter() { hist[bank[id as usize-1][pixel] as usize]+=1; }
        let mut sum=0;
        for (c,&n) in hist[..15].iter().enumerate() {
            sum+=n;
            if n==0 || sum==ids.len() { continue; }
            best=best.min((ids.len().abs_diff(sum*2),pixel,(c+1) as u8));
        }
    }
    let (score,pixel,below)=best;
    if score==usize::MAX { return None; } // doublon
    let low=|&id:&u16| bank[id as usize-1][pixel]<below;
    ids.sort_unstable_by_key(|i| !low(i));
    let cut=ids.partition_point(low);
    let (lo,hi)=ids.split_at_mut(cut);
    Some(Node::Split{pixel:pixel as u8,below,
        left:Box::new(build(bank,lo)?),right:Box::new(build(bank,hi)?)})
}

impl<'a> Index<'a> {
    /// Refuse les doublons, les indices invalides ou plus de 4095 motifs.
    pub fn new(bank:&'a [[u8;64]])->Option<Self> {
        if bank.len()>4095 { return None; }
        let mut solid=[0;16];
        let mut mixed=Vec::new();
        for (i,p) in bank.iter().enumerate() {
            if p.iter().any(|&v|v>15) {return None;}
            let id=(i+1) as u16;
            if p.iter().all(|&v|v==p[0]) {
                let slot=&mut solid[p[0] as usize];
                if *slot!=0 {return None;}
                *slot=id;
            } else { mixed.push(id); }
        }
        let root=if mixed.is_empty(){None}else{Some(build(bank,&mut mixed)?)};
        let index=Self { bank,solid,root };
        for (i,tile) in bank.iter().enumerate() {
            if index.find(tile)!=Some((i+1) as u16) {return None;}
        }
        Some(index)
    }
    pub fn solid_ids(&self)->&[u16;16] { &self.solid }
    pub fn root(&self)->Option<&Node> { self.root.as_ref() }
    pub fn find(&self,tile:&[u8;64])->Option<u16> {
        if tile.iter().all(|&v|v==tile[0]) {
            let &id=self.solid.get(tile[0] as usize)?;
            return (id!=0).then_some(id);
        }
        let mut node=self.root()?;
        loop {
            match node {
                Node::Leaf(id)=>return (&self.bank[*id as usize-1]==tile).then_some(*id),
                Node::Split{pixel,below,left,right}=>{
                    node=if tile[*pixel as usize]<*below {left}else{right};
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject() {
        let mut p=[5;64];
        p[7]=3;
        assert!(Index::new(&[p,p]).is_none());
        assert!(Index::new(&[[0;64];2]).is_none());
        assert!(Index::new(&[[16;64]]).is_none());
        assert_eq!(Index::new(&[]).unwrap().find(&p),None);
    }
    #[test]
    fn every_byte_matters() {
        let mut a=[8;64]; a[40]=9;
        let mut b=a; b[12]=2;
        let bank=[[8;64],a,b];
        let idx=Index::new(&bank).unwrap();
        for (i,tile) in bank.iter().enumerate() {
            assert_eq!(idx.find(tile),Some(i as u16+1));
            for p in 0..64 {
                let mut x=*tile;
                x[p]=15;
                assert_eq!(idx.find(&x),None);
            }
        }
    }
}
