//! Couverture partielle et sélection par intervalles angulaires mesurés.
//!
//! Pour le contrat de couleur et de capture, consulter [crate::cover].
//! Les segments antérieurs qui débordent restent entiers, à leur rang
//! initial. La dernière couche recouvre donc exactement les mêmes pixels.
//!
//! ```
//! use ir68_3d::{cover::{Segment,Atlas},occlusion::compact,stream::Profile};
//! let mut list=vec![Segment::new(1,38,5,21).unwrap(),
//!                   Segment::new(1,41,1,22).unwrap()];
//! for y in (0..168).rev() { list.push(Segment::new(2,40,8,y).unwrap()); }
//! let mut out=Vec::new();
//! let result=compact(&list,Profile::new(256,2),Atlas::partial(512),83,
//!                    |tile| out.push(tile)).unwrap();
//! assert_eq!((result.hidden,result.kept,result.total),(1,1,12));
//! assert_eq!(out[0],[231,61697,4864]);
//! ```
use crate::{cover::{direct,recognize,Atlas,Segment},stream::Profile};

/// Bornes inclusives sur un tour de 256 unités. La plage peut passer par zéro.
/// Vérifier la borne de colonnes pour **toutes** les poses de l'intervalle
/// avant emploi, avec les mêmes paramètres de caméra, modèle et détail.
///
/// ```
/// use ir68_3d::{occlusion::Window,stream::Profile};
/// let w=Window::new(240,15,24);
/// assert!(w.fits(Profile::new(76,1),2));
/// assert!(!w.fits(Profile::new(76,1),16));
/// assert!(!w.fits(Profile::new(76,1),256));
/// ```
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Window {start:u8,end:u8,limit:u32}
impl Window {
    pub const fn new(start:u8,end:u8,limit:u32)->Self {Self{start,end,limit}}
    /// Angle hors domaine ou liste trop longue, conserver la capture.
    #[inline(always)]
    pub const fn fits(self,video:Profile,angle:u32)->bool {
        angle<256 && (angle as u8).wrapping_sub(self.start)<=self.end.wrapping_sub(self.start)
            && direct(video,self.limit)
    }
}

/// Comptage en segments pour les deux premiers champs et en sprites pour le dernier.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Summary {pub hidden:u16,pub kept:u16,pub total:u16}

/// Émettre les triplets SCB1, SCB3, SCB4 si la preuve aboutit.
/// `cut` est le seuil de ligne de la banque vidéo. Aucun appel à `emit` en cas
/// de refus. Un panneau de 1 à 16 pixels admet des débordements de segments
/// tenant chacun sur une tuile. Limiter alors la liste à 76 sprites au total.
/// Un panneau plus large doit couvrir tous les segments précédents.
pub fn compact(list:&[Segment],video:Profile,atlas:Atlas,cut:u16,
               mut emit:impl FnMut([u16;3]))->Option<Summary> {
    if !atlas.allows_partial() || !(168..=256).contains(&list.len()) {return None;}
    let (front,last)=list.split_at(list.len()-168);
    // La preuve géométrique est indépendante du nombre de sprites alloués.
    let r=recognize(last,Profile::new(256,1))?;
    emit_panel(front,last[0],r,video,atlas,cut,&mut emit)
}

pub(crate) fn emit_panel(front:&[Segment],end:Segment,r:crate::cover::Rectangle,
                         video:Profile,atlas:Atlas,cut:u16,mut emit:impl FnMut([u16;3]))
                         ->Option<Summary> {
    let [_,x,d,_]=end.words();
    let visible=|s:&&Segment| {
        let [_,a,w,_]=s.words();
        a<x || a+(w/2).max(1)>x+d/2
    };
    let mut kept=0;
    for s in front.iter().filter(visible) {
        if d>32 || s.words()[2]>32 {return None;}
        kept+=1;
    }
    let width=if atlas.stacks() {r.columns()/11} else {r.columns()};
    let total=kept+width;
    if total>video.capacity() || (kept>0 && total>76) {return None;}
    for s in front.iter().filter(visible) {
        let [c,a,w,line]=s.words();
        let y=(line-8192)/40;
        let tile=((c+3)&3)*16+(w/2).max(1);
        let (offset,dy)=if y<cut {(226,15)} else {(0,0)};
        emit([tile+offset,((488+dy-y)<<7)|1,a<<7]);
    }
    for i in 0..width {
        let t=if atlas.stacks() {
            let [id,sy,sx]=r.tile(atlas,i*11)?;
            [id,sy+10,sx]
        } else {r.tile(atlas,i)?};
        emit(t);
    }
    Some(Summary{hidden:front.len() as u16-kept,kept,total})
}

/// Demander la couverture partielle puis, en cas d'échec, la voie ordinaire.
/// Lier le profil [Atlas::partial] dans `.ir68.cover`.
///
/// # Safety
/// Réserver $1097F8 à $109FFF, remplir [crate::cover::BUFFER] avec `count`
/// segments natifs et ne plus y écrire avant consommation de la demande.
#[cfg(target_arch="m68k")]
#[inline(always)]
pub unsafe fn request_partial(count:u32) {
    use crate::cover::{BUFFER,END,COMMAND};
    use core::ptr::write_volatile;
    if count<=256 {
        write_volatile(END as *mut u32,BUFFER as u32+count*8);
        write_volatile(COMMAND as *mut u16,0x7002);
    } else {write_volatile(COMMAND as *mut u16,0xffff);}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        let video=Profile::new(256,2);
        for start in 0..=255u8 {
            let w=Window::new(start,start.wrapping_add(128),76);
            for j in 0..256 {assert_eq!(w.fits(video,j),((j+256-start as u32)%256)<=128);}
        }
        assert!(!Window::new(0,255,77).fits(video,255));
        assert!(!Window::new(0,255,76).fits(Profile::new(75,1),255));
    }
    #[test]
    fn transactional() {
        for width in [1,16,17] {
            for n in [65,66] {
                let mut list=std::vec![Segment::new(3,19,16,82).unwrap();n];
                for y in (0..168).rev() {list.push(Segment::new(0,20,width,y).unwrap());}
                let mut seen=0;
                let ret=compact(&list,Profile::new(256,2),Atlas::partial(512),83,|_|seen+=1);
                assert_eq!(ret.is_some(),n==65 && width<=16);
                assert_eq!(seen,if ret.is_some(){76}else{0});
            }
        }
    }
}
