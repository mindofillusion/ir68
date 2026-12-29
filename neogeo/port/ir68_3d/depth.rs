//! Retirer des objets entiers avant de calculer leurs faces.
//!
//! Les bornes sont en pixels horizontaux de la vue 320 × 168. Une borne
//! droite vaut un de plus que le dernier pixel. La surface opaque doit
//! recouvrir toutes les lignes et se trouver **devant** les objets testés.
//! Inclure dans l'enveloppe tous les effets visibles associés à l'objet.
//! Continuer la simulation, les collisions et les sons des objets masqués.
//!
//! ```
//! use ir68_3d::{depth::{Span,Draw},occlusion::Window,stream::Profile};
//! const BOX:Span=Span::cube(0,2304,256);
//! let front=Span::new(120,200).unwrap();
//! assert_eq!(BOX.edges(),(126,195));
//! let v=Profile::new(64,2);
//! assert_eq!(front.choose(BOX,None,v,4),Draw::Hidden);
//! let side=Span::new(60,73).unwrap();
//! let same=Some(Window::new(250,15,2));
//! assert_eq!(front.choose(side,same,v,4),Draw::Equivalent);
//! assert_eq!(front.choose(side,same,v,18),Draw::High);
//! ```
//!
//! Sur cible, déclarer [crate::cover::Atlas::layered] et réserver au plus
//! 76 sprites dans [Profile]. Envoyer le premier plan par [crate::capture],
//! appeler `depth::keep` une seule fois dans `ir68_frame` puis émettre le
//! fond du plus lointain au plus proche. La fusion et la publication sont
//! automatiques au retour. Voir le programme complet dans `ir73/cart.rs`.
//! Le pilote refuse une image en cas de dépassement ou de capture invalide.
//! Les écritures directes des générateurs spécialisés doivent elles-mêmes
//! respecter la capacité restante avant toute émission.
use crate::{stream::Profile,occlusion::Window};

/// Intervalle horizontal non vide [gauche, droite[.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Span {left:u32,right:u32}

/// Seul le dessin est concerné par cette décision.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Draw {
    /// L'enveloppe tient entièrement dans le rectangle opaque.
    Hidden,
    /// Une mesure préalable garantit l'identité au niveau simplifié.
    Equivalent,
    /// Conserver le niveau normal.
    High,
}
impl Span {
    /// Refuser un intervalle vide, inversé ou extérieur à la vue.
    #[inline(always)]
    pub const fn new(left:u32,right:u32)->Option<Self> {
        if left<right && right<=320 {Some(Self{left,right})} else {None}
    }

    /// Enveloppe d'un cube aligné sur la caméra. Focale 256, centre 160,
    /// erreur de projection admissible de deux pixels de chaque côté.
    /// Calculer à la compilation ou sur l'hôte pour éviter les divisions
    /// sur cible. Si le cube touche le plan caméra ou sort entièrement de
    /// la vue, renvoyer la largeur maximale par prudence.
    pub const fn cube(x:i16,z:i16,radius:u16)->Self {
        let all=Self{left:0,right:320};
        let r=radius as i32;
        let z=z as i32;
        if z<=r {return all;}
        let l=x as i32-r;
        let h=x as i32+r;
        let start=158+(l*256).div_euclid(if l<0 {z-r} else {z+r});
        let end=163+(h*256).div_euclid(if h<0 {z+r} else {z-r});
        if start>=320 || end<=0 {return all;}
        Self{left:if start<0 {0} else {start as u32},
             right:if end>320 {320} else {end as u32}}
    }

    /// Coordonnées du premier pixel et du premier pixel exclu.
    pub const fn edges(self)->(u32,u32) {(self.left,self.right)}

    /// Un objet qui traverse un bord reste dessiné en entier.
    #[inline(always)]
    pub const fn covers(self,object:Self)->bool {
        self.left<=object.left && object.right<=self.right
    }

    /// Passer `None` si l'identité de pixels n'a pas été vérifiée.
    /// La fenêtre doit correspondre au modèle et à la pose considérés.
    /// Le budget total des autres objets reste à la charge de l'appelant.
    #[inline(always)]
    pub const fn choose(self,object:Self,exact:Option<Window>,video:Profile,angle:u32)->Draw {
        if self.covers(object) {return Draw::Hidden;}
        if let Some(window)=exact {
            if window.fits(video,angle) {return Draw::Equivalent;}
        }
        Draw::High
    }
}

/// Adresse du pointeur installé par le démarrage du profil $7301.
pub const KEEP:usize=0x1097c0;

/// Budget du fond, valable exclusivement dans la fonction courante.
#[cfg(target_arch="m68k")]
pub struct Rear {left:u32,front:Span}

/// Valider la capture courante et rendre la banque disponible pour le fond.
/// Un refus annule l'image. Sans appel à cette fonction le profil conserve
/// la voie de capture habituelle.
///
/// # Safety
/// Depuis `ir68_frame`, une seule fois, profil [crate::cover::Atlas::layered].
/// Réserver également $1097C0 à $1097C7 et les 3 zones à banque + 512,
/// + 2560 et + 3584 (deux octets par sprite). Ne plus utiliser USP ni
/// modifier la capture après cet appel. Ne pas conserver le résultat.
/// Respecter les contraintes de [crate::capture].
#[cfg(target_arch="m68k")]
#[inline(always)]
pub unsafe fn keep()->Option<Rear> {
    use core::ptr::read_volatile as get;
    let callback:unsafe extern "C" fn()->u32=core::mem::transmute(get(KEEP as *const u32));
    let count=callback();
    if count==0 {return None;}
    let end=get(crate::cover::END as *const u32) as *const u16;
    let left=get(end.sub(3)) as u32;
    let right=left+(get(end.sub(2)) as u32>>1);
    Some(Rear{left:count-1,front:Span{left,right}})
}

#[cfg(target_arch="m68k")]
impl Rear {
    /// Rectangle vérifié par la routine de capture.
    pub fn front(&self)->Span {self.front}
    /// Nombre maximal de sprites encore insérables.
    pub fn remaining(&self)->u32 {self.left}

    /// Ajouter une bande horizontale de 1 à 16 pixels (0 désigne un point).
    /// En cas de refus, le pilote annule l'image entière.
    ///
    /// # Safety
    /// Dans la même invocation après `keep`. Ne pas combiner avec un autre
    /// producteur SCB ou un changement de banque pendant l'émission.
    #[inline(always)]
    pub unsafe fn strip(&mut self,color:u32,x:u32,width:u32,y:u32)->bool {
        use core::ptr::{read_volatile as get,write_volatile as put};
        if self.left==0 || color>3 || x>=320 || width>16 || x+width>320 || y>=168 {
            put(crate::cover::COMMAND as *mut u16,0xffff);
            return false;
        }
        let p=get(0x100000 as *const u32);
        let height=if y<83 {503-y} else {488-y};
        let tile=if y<83 {226} else {0};
        let size=if width==0 {1} else {width};
        let id=tile+(((color+3)&3)<<4)+size;
        put((p+2048) as *mut u16,((height<<7)+1) as u16);
        put((p+3072) as *mut u16,(x<<7) as u16);
        put(p as *mut u16,id as u16);
        put(0x100000 as *mut u32,p+2);
        self.left-=1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        for a in 0..=321 {
            for b in 0..=321 {
                let s=Span::new(a,b);
                assert_eq!(s.is_some(),a<b && b<=320);
                if let Some(s)=s {
                    let p=Span::new(12,82).unwrap();
                    assert_eq!(p.covers(s),a>=12 && b<=82);
                }
            }
        }
        assert!(Span::new(1,u32::MAX).is_none());
    }
    #[test]
    fn projection() {
        for (x,z,a,b) in [(-1000,2560,18,95),(-475,2432,72,142),
              (0,2304,126,195),(425,2176,175,253),(800,2048,218,313)] {
            assert_eq!(Span::cube(x,z,256).edges(),(a,b));
        }
        for (x,z,r) in [(0,256,256),(32767,1,0),(-32768,32767,65535)] {
            assert_eq!(Span::cube(x,z,r).edges(),(0,320));
        }
    }
    #[test]
    fn decisions() {
        let p=Span::new(20,40).unwrap();
        let other=Span::new(19,40).unwrap();
        let v=Profile::new(1,1);
        let w=Some(Window::new(10,12,1));
        assert_eq!(p.choose(p,w,v,10),Draw::Hidden);
        assert_eq!(p.choose(other,w,v,10),Draw::Equivalent);
        assert_eq!(p.choose(other,w,v,13),Draw::High);
        assert_eq!(p.choose(other,w,v,256),Draw::High);
        assert_eq!(p.choose(other,Some(Window::new(10,12,2)),v,10),Draw::High);
    }
}
