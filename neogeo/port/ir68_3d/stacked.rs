//! Panneau opaque couvrant les 168 lignes de la vue.
//!
//! Avec [Atlas::stacked], chaque bande de seize pixels au maximum occupe
//! un seul sprite de hauteur onze. L’interruption complète les dix tuiles
//! inférieures et leurs attributs. Les 8 dernières lignes sont transparentes.
//!
//! Si le producteur connaît la surface, il peut déclarer un [Panel] au lieu
//! de produire 168 lignes. Pour des segments arbitraires, appeler
//! [crate::occlusion::compact] afin de vérifier le suffixe intégral.
//!
//! ```
//! use ir68_3d::{cover::{Segment,Atlas},stacked::Panel,stream::Profile};
//! let p=Panel::new(2,40,8).unwrap();
//! let front=[Segment::new(1,38,5,21).unwrap(),Segment::new(1,41,1,21).unwrap()];
//! let mut out=Vec::new();
//! let s=p.compact(&front,Profile::new(25,2),Atlas::stacked(512),83,
//!                 |tile| out.push(tile)).unwrap();
//! assert_eq!((s.hidden,s.kept,s.total),(1,1,2));
//! assert_eq!(out,vec![[231,61697,4864],[590,62475,5120]]);
//! assert_eq!(p.descriptor().words(),[2,40,16,8192]);
//! ```
use crate::{cover::{Segment,Atlas,Rectangle},occlusion::{emit_panel,Summary},stream::Profile};

/// Zone rectangulaire finale sans transparence, ombre ni mélange.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Panel(Segment);
impl Panel {
    /// Largeur positive et bords entre 0 et 320. La couleur 0 est opaque.
    #[inline(always)]
    pub const fn new(color:u16,x:u16,width:u16)->Option<Self> {
        if width==0 {return None;}
        match Segment::new(color,x,width,0) {
            Some(s)=>Some(Self(s)),
            None=>None,
        }
    }

    /// Enregistrement final de la commande $7201. Sa ligne est toujours zéro.
    /// Cette convention ne s'applique pas aux listes ordinaires.
    pub const fn descriptor(self)->Segment {self.0}

    /// Nombre de sprites du panneau seul, hors dessins antérieurs.
    pub const fn columns(self)->u16 {(self.0.words()[2]+31)/32}

    /// Préparer la liste sur l’hôte. Vérifier la capacité avant la première
    /// émission. Un refus ne présente jamais le descripteur comme une ligne.
    pub fn compact(self,front:&[Segment],video:Profile,atlas:Atlas,cut:u16,
                   emit:impl FnMut([u16;3]))->Option<Summary> {
        if front.len()>88 || !atlas.stacks() || atlas.uses_usp() {return None;}
        emit_panel(front,self.0,Rectangle::panel(self.0.words()),video,atlas,cut,emit)
    }

    /// Terminer la liste RAM par le panneau. Le pilote gère sa publication.
    /// Un préfixe de plus de 88 segments provoque un refus.
    ///
    /// # Safety
    /// Utiliser [Atlas::stacked] exclusivement depuis `ir68_frame`.
    /// Réserver $1097F8 à $109FFF et initialiser les `count` premiers segments
    /// à partir de [crate::cover::BUFFER]. Ne plus écrire après l’appel.
    #[cfg(target_arch="m68k")]
    #[inline(always)]
    pub unsafe fn submit(self,count:u32) {
        use crate::cover::{BUFFER,END,COMMAND};
        use core::ptr::write_volatile as put;
        if count>88 {put(COMMAND as *mut u16,0xffff);return;}
        let address=BUFFER as u32+count*8;
        let [c,x,d,y]=self.0.words();
        put(address as *mut u32,((c as u32)<<16)|x as u32);
        put((address+4) as *mut u32,((d as u32)<<16)|y as u32);
        put(END as *mut u32,address+8);
        put(COMMAND as *mut u16,0x7201);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact() {
        let a=Atlas::stacked(512);
        for width in 1..=320 {
            let p=Panel::new(0,320-width,width).unwrap();
            let list:std::vec::Vec<_>=(0..168).rev().map(|y|Segment::new(0,320-width,width,y).unwrap()).collect();
            let mut first=std::vec::Vec::new();
            let mut second=std::vec::Vec::new();
            let v=Profile::new(p.columns(),2);
            let d=p.compact(&[],v,a,83,|t|first.push(t)).unwrap();
            let r=crate::occlusion::compact(&list,v,Atlas::stacked_supervisor(512),83,|t|second.push(t)).unwrap();
            assert_eq!(d,r);
            assert_eq!(d.total,p.columns());
            assert_eq!(first,second);
            assert!(first.iter().all(|t|t[1]&63==11));
        }
    }
    #[test]
    fn refusal() {
        let p=Panel::new(2,0,320).unwrap();
        let a=Atlas::stacked(512);
        let v=Profile::new(20,1);
        assert!(Panel::new(1,0,0).is_none());
        assert!(p.compact(&[],Profile::new(19,1),a,83,|_|panic!()).is_none());
        assert!(p.compact(&[p.descriptor();89],v,a,83,|_|panic!()).is_none());
        assert!(p.compact(&[],v,Atlas::stacked_supervisor(512),83,|_|panic!()).is_none());
    }
}
