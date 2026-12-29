//! Retraits variables par angle, directement ou via seize motifs partagés.
//!
//! Chaque bord qui rentre de zéro ou un pixel à chaque angle tient dans
//! un masque. Un bord qui rentre davantage emploie une des seize entrées
//! du dictionnaire. Le quartet de poids faible du mot long correspond
//! au premier angle du secteur.
//!
//! ```
//! use ir68_3d::{depth::{Span,Draw},sectors::Table,patterns::Patterns};
//! let base=Table::folded(1,1,[0;48]);
//! let mut shifts=[[[0;8];2];48];
//! shifts[0][0]=[0,1,2,2,3,2,1,0];
//! shifts[32][0]=[1,2,3,3,4,3,2,1];
//! let p=Patterns::new(&base,shifts).unwrap();
//! let global=Span::new(54,65).unwrap();
//! let front=Span::new(57,65).unwrap();
//! assert_eq!(p.choose(&base,front,global,0,Some(0),4),Draw::Hidden);
//! assert_eq!(p.choose(&base,front,global,0,Some(0),2),Draw::Equivalent);
//! assert_eq!(p.choose(&base,front,global,0,Some(0),1),Draw::High);
//! ```
//!
//! Employer la table de secteurs ayant servi à la construction. Couvrir
//! l'union des deux angles opposés pour les différences de niveau. Lorsque
//! la construction échoue, réduire les retraits ou passer à la table de
//! secteurs sans correction. Vérifier la pose et l'opacité du panneau.
use crate::{depth::{Span,Draw},sectors::{Table,unpack,EMPTY}};

/// En-tête de 12 octets, seize mots longs et deux codes par secteur.
/// Exposer une seule statique IR68_PATTERNS en section `.ir68.patterns`.
#[repr(C)]
pub struct Patterns<const N:usize> {
    version:u16,objects:u16,pairs:u16,tag:u8,count:u8,check:u16,reserved:u16,
    words:[u32;16],codes:[[u8;2];N],
}
impl<const N:usize> Patterns<N> {
    /// Fournir huit retraits supplémentaires par côté (gauche, droite)
    /// dans l'ordre des secteurs de la table pliée. Le retrait total doit
    /// tenir dans quatre bits. Une zone vide n'accepte aucune correction.
    /// Retourne None si les motifs distincts dépassent seize ou si tous
    /// les préfixes des masques directs sont pris.
    pub const fn new(base:&Table<N>,shifts:[[[u8;8];2];N])->Option<Self> {
        let Some((objects,pairs))=base.folded_shape() else {return None;};
        let mut words=[0;16];
        let mut count=0usize;
        let mut used=0u16;
        let mut codes=[[0u8;2];N];
        let mut indirect=[[false;2];N];
        let mut i=0;
        while i<N*2 {
            let code=base.bytes()[i>>1];
            let margin=if i&1==0 {code>>4} else {code&15};
            let mut j=0;
            let mut word=0u32;
            let mut mask=0u8;
            let mut simple=true;
            while j<8 {
                let v=shifts[i>>1][i&1][j];
                if v>15-margin {return None;}
                if v>1 {simple=false;}
                word|=(v as u32)<<(4*j);
                mask|=(v&1)<<j;
                j+=1;
            }
            if simple {
                used|=1<<(mask>>4);
                codes[i>>1][i&1]=mask;
            } else {
                let mut k=0;
                while k<count && words[k]!=word {k+=1;}
                if k==16 {return None;}
                if k==count {words[k]=word;count+=1;}
                codes[i>>1][i&1]=k as u8;
                indirect[i>>1][i&1]=true;
            }
            i+=1;
        }
        if used==u16::MAX {return None;}
        let mut tag=0u8;
        while (used>>(tag>>4))&1!=0 {tag+=16;}
        let mut sum=objects.wrapping_add(pairs.wrapping_mul(257))
            .wrapping_add(tag as u16).wrapping_add((count as u16)*17);
        i=0;
        while i<16 {
            let v=words[i];
            sum=sum.wrapping_add((i as u16+1).wrapping_mul((v>>16)as u16))
                .wrapping_add((i as u16+17).wrapping_mul(v as u16));
            i+=1;
        }
        i=0;
        while i<N {
            let mut b=0;
            while b<2 {
                if indirect[i][b] {codes[i][b]|=tag;}
                b+=1;
            }
            let n=(i as u16).wrapping_mul(3);
            sum=sum.wrapping_add(n.wrapping_add(33).wrapping_mul(base.bytes()[i] as u16))
                .wrapping_add(n.wrapping_add(34).wrapping_mul(codes[i][0]as u16))
                .wrapping_add(n.wrapping_add(35).wrapping_mul(codes[i][1]as u16));
            i+=1;
        }
        Some(Self{version:0x8101,objects,pairs,tag,count:count as u8,check:sum,reserved:0,words,codes})
    }
    /// Préfixe réservé aux motifs. Comparer à `code & 0xf0`.
    pub const fn tag(&self)->u8 {self.tag}
    /// Nombre de motifs utilisés.
    pub const fn count(&self)->u8 {self.count}
    /// Mots longs, dans l'ordre du premier usage.
    pub const fn words(&self)->&[u32;16] {&self.words}
    /// Codes de marge. Contrôler les indices avant tout accès direct.
    pub const fn codes(&self)->&[[u8;2];N] {&self.codes}
    const fn value(&self,code:u8,j:u32)->u8 {
        if code&240==self.tag {((self.words[(code&15)as usize]>>(j*4))&15)as u8}
        else {(code>>j)&1}
    }
    /// Décoder les deux corrections d'une ligne à un angle de 0 à 255.
    pub const fn extra(&self,index:usize,angle:u32)->Option<[u8;2]> {
        if index>=N || angle>255 {return None;}
        let [l,r]=self.codes[index];
        Some([self.value(l,angle&7),self.value(r,angle&7)])
    }
    fn area(&self,base:&Table<N>,global:Span,index:usize,angle:u32)->Option<Span> {
        let [l,r]=self.extra(index,angle)?;
        let (x,y)=unpack(global,base.bytes()[index])?.edges();
        Span::new(x+l as u32,y.checked_sub(r as u32)?)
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
    fn dictionary() {
        let t=Table::folded(1,0,[0;32]);
        let mut shifts=[[[0;8];2];32];
        for i in 0..16 {shifts[i][1]=[2,i as u8,0,2,0,0,0,0];}
        shifts[16][0]=shifts[1][1];
        let p=Patterns::new(&t,shifts).unwrap();
        assert_eq!(core::mem::size_of::<Patterns<208>>(),492);
        assert_eq!(p.count(),16);
        assert_eq!(p.codes()[1][1],p.codes()[16][0]);
        for i in 0..32 {
            for j in 0..256 {
                let k=j as usize&7;
                assert_eq!(p.extra(i,j),Some([shifts[i][0][k],shifts[i][1][k]]));
            }
        }
        shifts[17][0][0]=5;
        assert!(Patterns::new(&t,shifts).is_none());
    }
    #[test]
    fn prefixes() {
        let t=Table::folded(1,0,[0;32]);
        let mut shifts=[[[0;8];2];32];
        for i in 0..16 {for j in 0..4 {shifts[i][0][4+j]=((i>>j)&1)as u8;}}
        assert!(Patterns::new(&t,shifts).is_none());
        shifts[15][0][7]=2;
        let p=Patterns::new(&t,shifts).unwrap();
        assert_eq!(p.tag(),240);
        assert_eq!(p.extra(15,255),Some([2,0]));
        assert_eq!(p.extra(15,256),None);
    }
    #[test]
    fn invalid() {
        let mut q=[0;48];q[32]=255;
        let mut s=[[[0;8];2];48];
        s[32][0][1]=1;
        assert!(Patterns::new(&Table::folded(1,1,q),s).is_none());
        assert!(Patterns::new(&Table::new(1,1,q),s).is_none());
        s[32][0][1]=0;
        s[0][1][0]=16;
        assert!(Patterns::new(&Table::folded(1,1,q),s).is_none());
    }
}
