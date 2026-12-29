//! Affiner un secteur de huit angles sans charger huit autres enveloppes.
//!
//! Chaque extrémité dispose d'un masque de huit bits. Au bit local j,
//! une valeur de 1 autorise un retrait supplémentaire d'un pixel à
//! l'intérieur du secteur. Les bornes restent conservatrices. Une
//! différence entre niveaux doit être couverte aux deux angles opposés.
//!
//! ```
//! use ir68_3d::{depth::{Span,Draw},sectors::Table,refine::Finer};
//! let base=Table::folded(1,1,[0;48]);
//! let mut edits=[[0;2];48];
//! edits[0]=[1,0];  // angle 0, bord gauche de l'objet
//! edits[32]=[2,0]; // angles 1 et 129, bord gauche des différences
//! let f=Finer::new(&base,edits).unwrap();
//! let global=Span::new(54,65).unwrap();
//! let panel=Span::new(55,65).unwrap();
//! assert_eq!(f.choose(&base,panel,global,0,Some(0),0),Draw::Hidden);
//! assert_eq!(f.choose(&base,panel,global,0,Some(0),1),Draw::Equivalent);
//! assert_eq!(f.choose(&base,panel,global,0,Some(0),2),Draw::High);
//! ```
//!
//! Lier une statique `IR68_FINER` en section `.ir68.finer` avec la table
//! de secteurs correspondante. Sur cible, vérifier la pose du modèle et
//! la validité du panneau avant tout test d'occultation.
use crate::{depth::{Span,Draw},sectors::{Table,unpack,EMPTY}};

/// Deux octets de corrections par secteur et huit octets de description.
#[repr(C)]
pub struct Finer<const N:usize> {
    version:u16,objects:u16,pairs:u16,check:u16,edits:[[u8;2];N],
}
impl<const N:usize> Finer<N> {
    /// Les retraits suivent l'ordre de la table. Le premier octet
    /// concerne la gauche, le second la droite. Ne pas corriger un
    /// secteur vide. N'activer un bit qu'après contrôle de la géométrie.
    pub const fn new(base:&Table<N>,edits:[[u8;2];N])->Option<Self> {
        let Some((objects,pairs))=base.folded_shape() else {return None;};
        let mut sum=objects.wrapping_add(pairs.wrapping_mul(257));
        let mut i=0;
        while i<N {
            let code=base.bytes()[i];
            let [l,r]=edits[i];
            if (code>>4==15 && l!=0) || (code&15==15 && r!=0) {return None;}
            let n=(i as u16).wrapping_mul(3);
            sum=sum.wrapping_add(n.wrapping_add(1).wrapping_mul(code as u16))
                   .wrapping_add(n.wrapping_add(2).wrapping_mul(l as u16))
                   .wrapping_add(n.wrapping_add(3).wrapping_mul(r as u16));
            i+=1;
        }
        Some(Self{version:0x8001,objects,pairs,check:sum,edits})
    }
    /// Accès direct aux deux masques d'une ligne validée.
    pub const fn masks(&self)->&[[u8;2];N] {&self.edits}
    /// Mesurer les deux retraits supplémentaires à l'angle local donné.
    pub const fn extra(&self,index:usize,angle:u32)->Option<[u8;2]> {
        if index>=N || angle>255 {return None;}
        let [l,r]=self.edits[index];
        Some([(l>>(angle&7))&1,(r>>(angle&7))&1])
    }
    fn area(&self,base:&Table<N>,global:Span,index:usize,angle:u32)->Option<Span> {
        let [l,r]=self.extra(index,angle)?;
        let (x,y)=unpack(global,base.bytes()[index])?.edges();
        Span::new(x+l as u32,y-r as u32)
    }
    /// Employer exactement la table ayant servi à la construction. Le
    /// paramètre pair désigne la ligne des différences ou None s'il
    /// n'existe pas de niveau réduit certifié. Échec prudent au niveau haut.
    pub fn choose(&self,base:&Table<N>,front:Span,global:Span,row:u16,pair:Option<u16>,angle:u32)->Draw {
        if angle>255 || row>=self.objects || base.folded_shape()!=Some((self.objects,self.pairs)) {
            return Draw::High;
        }
        let index=row as usize*32+(angle>>3)as usize;
        let Some(area)=self.area(base,global,index,angle) else {return Draw::High;};
        if front.covers(area) {return Draw::Hidden;}
        if let Some(p)=pair {
            if p>=self.pairs {return Draw::High;}
            let i=self.objects as usize*32+p as usize*16+((angle&127)>>3)as usize;
            if base.bytes()[i]==EMPTY {return Draw::Equivalent;}
            if let Some(diff)=self.area(base,global,i,angle) {
                if front.covers(diff) {return Draw::Equivalent;}
            }
        }
        Draw::High
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn format() {
        assert_eq!(core::mem::size_of::<Finer<208>>(),424);
        assert!(Finer::new(&Table::new(1,1,[0;48]),[[0;2];48]).is_none());
        let mut bytes=[0;48]; bytes[32]=255;
        let mut masks=[[0;2];48]; masks[32][0]=1;
        let base=Table::folded(1,1,bytes);
        assert!(Finer::new(&base,masks).is_none());
        let f=Finer::new(&base,[[0;2];48]).unwrap();
        assert_eq!(f.extra(48,0),None);
        assert_eq!(f.extra(1,256),None);
    }
    #[test]
    fn angles() {
        let t=Table::folded(1,1,[0;48]);
        let mut masks=[[0;2];48];
        masks[0]=[0x55,0xaa];
        masks[32]=[0xaa,0x55];
        let f=Finer::new(&t,masks).unwrap();
        let global=Span::new(0,12).unwrap();
        for j in 0..256 {
            let panel=Span::new(1,12).unwrap();
            let expected=if j<8 && j&1==0 {Draw::Hidden}
                else if j&127<8 && j&1!=0 {Draw::Equivalent}
                else {Draw::High};
            assert_eq!(f.choose(&t,panel,global,0,Some(0),j),expected);
        }
    }
    #[test]
    fn collapsed() {
        let t=Table::folded(1,0,[0;32]);
        let f=Finer::new(&t,[[255;2];32]).unwrap();
        let global=Span::new(0,2).unwrap();
        assert_eq!(f.choose(&t,global,global,0,None,1),Draw::High);
    }
}
