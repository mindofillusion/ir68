//! Réutilisation de la carte FIX pendant un plan fixe.
//!
//! Séparer les volumes statiques des motifs animés. La carte appartient
//! à l’appelant. Toute modification externe du fond exige une invalidation.
//! Pour une scène à orientation, altitude et éclairage fixes, la paire X et Z
//! suffit dans la boucle interne. Invalider aussi à chaque coupe.
//!
//! ```
//! use ir68_3d::{city::Eye16,hold::Hold};
//! let eye=Eye16{x:0,y:0,z:0};
//! let mut cache=Hold::default();
//! assert!(!cache.reusable(eye,7));
//! cache.commit(eye,7);
//! assert!(cache.reusable(eye,7));
//! assert!(!cache.reusable(eye,8));
//! cache.invalidate();
//! assert!(!cache.reusable(eye,7));
//! ```
use crate::{city::Eye16,surface_id::Column,wallmarks::Panel};

/// État du dernier fond entièrement dessiné. Changer la génération pour
/// toute modification absente de la position de caméra.
#[derive(Clone,Copy,Debug,Default)]
pub struct Hold { last:Option<(Eye16,u32)> }
impl Hold {
    /// Vérifier la clé sans la modifier.
    pub fn reusable(&self,eye:Eye16,generation:u32)->bool{
        self.last==Some((eye,generation))
    }
    /// Publier un fond seulement après un rendu complet et réussi.
    pub fn commit(&mut self,eye:Eye16,generation:u32){
        self.last=Some((eye,generation))
    }
    /// En cas de coupe, d’écriture extérieure ou d’échec de rendu.
    pub fn invalidate(&mut self){self.last=None}
}

/// Plage exclusive de motifs animés. Les phases occupent des groupes de
/// même hauteur, rangés du pied vers le sommet. Réserver ces indices
/// exclusivement à cet usage et éviter les colonnes qui se chevauchent.
#[repr(C)]
#[derive(Clone,Copy,Debug)]
pub struct Band {pub first:u16,pub height:u16,pub phases:u16,pub sky:u16}
impl Band {
    /// Vérifier que les indices tiennent dans les 12 bits du mot FIX.
    pub const fn valid(self)->bool{
        self.height>0 && self.height<=21 && self.phases>0 && self.sky<15 &&
        self.first as u32+self.height as u32*self.phases as u32<=4096 &&
        (self.sky*0x111<self.first || self.sky as u32*0x111>=self.first as u32+self.height as u32*self.phases as u32)
    }
    /// Remplacer un ancien motif ou un fond vide. Si une seule cellule
    /// appartient à un obstacle, conserver toute la colonne intacte.
    /// La hauteur et la position restent constantes jusqu’au prochain rendu.
    pub fn refresh(self,col:Column,eye:Eye16,phase:u16,map:&mut[u16;1000])->bool{
        if !self.valid() || col.height==0 || col.height>self.height{return false}
        let anchor=Panel{x:col.x,y:col.y,z:col.z,wall:self.sky,first:1,width:1};
        let Some(at)=anchor.address(eye)else{return false};
        let n=col.height as usize;
        if at%25<n{return false}
        let lower=(self.sky<<12)|self.first;
        let count=self.height*self.phases;
        if map[at-n..at].iter().any(|&w|w!=self.sky*0x1111 && w.wrapping_sub(lower)>=count){return false}
        let base=lower+(phase%self.phases)*self.height+(self.height-col.height);
        for i in 0..n{map[at-i-1]=base+i as u16}
        true
    }
}
#[cfg(test)]mod tests{
    use super::*;
    const E:Eye16=Eye16{x:0,y:0,z:0};
    const B:Band=Band{first:4076,height:4,phases:5,sky:1};
    const C:Column=Column{x:0,y:0,z:64,height:3};
    #[test]fn updates(){
        let mut m=[0x1111;1000];
        assert!(B.refresh(C,E,4,&mut m));
        assert_eq!(&m[508..511],&[0x1fff,0x1ffe,0x1ffd]);
        assert!(B.refresh(C,E,5,&mut m));
        assert_eq!(&m[508..511],&[0x1fef,0x1fee,0x1fed]);
        m[509]=0x2fee;
        let old=m;
        assert!(!B.refresh(C,E,1,&mut m));
        assert_eq!(m,old);
    }
    #[test]fn invalid(){
        for b in [Band{first:4077,..B},Band{first:273,..B},Band{phases:0,..B},Band{sky:15,..B}]{
            assert!(!b.valid());
        }
        let mut m=[0x1111;1000];
        assert!(!B.refresh(Column{y:-22,..C},E,0,&mut m));
        assert!(!B.refresh(Column{height:5,..C},E,0,&mut m));
    }
    #[test]fn camera(){
        let mut h=Hold::default();
        h.commit(E,4);
        for e in [Eye16{x:1,..E},Eye16{y:-1,..E},Eye16{z:1,..E}]{
            assert!(!h.reusable(e,4))
        }
        assert!(h.reusable(E,4));
    }
}

/// Numéro de phase le plus proche du temps écoulé, arrondi supérieur
/// à mi-période. Cela évite de répéter une phase aux coupes avancées
/// d’un rafraîchissement. Vérifier le calendrier entier à la compilation.
///
/// ```
/// use ir68_3d::hold::nearest_phase;
/// assert_eq!(nearest_phase(87,3),Some(29));
/// assert_eq!(nearest_phase(89,3),Some(30));
/// assert_eq!(nearest_phase(91,0),None);
/// assert_eq!(nearest_phase(65535,1),Some(65535));
/// ```
pub const fn nearest_phase(elapsed:u16,period:u16)->Option<u16>{
    if period==0{return None}
    Some(((elapsed as u32+period as u32/2)/period as u32)as u16)
}
