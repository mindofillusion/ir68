//! Capture des segments et sélection avant dessin.
//!
//! [ViewLimits] reste indépendant du pilote. Le profil superviseur est
//! optionnel. Il réserve le registre USP entre l'entrée et la sortie
//! de `ir68_frame` et garde la pile du superviseur en service.
//! Ne jamais l'activer si un autre code utilise la pile utilisateur
//! pendant cet intervalle. Les interruptions doivent préserver USP.
//!
//! ```
//! use ir68_3d::{cover::Atlas, stream::Profile};
//! #[used]
//! #[link_section = ".ir68.stream"]
//! static VIDEO:Profile=Profile::new(256,2);
//! #[used]
//! #[link_section = ".ir68.cover"]
//! static COVER:Atlas=Atlas::supervisor(512);
//! assert!(COVER.uses_usp());
//! ```
//!
//! Avec ce profil, appeler `unsafe { capture::push(segment) }` depuis
//! `ir68_frame` sur MC68000. L'ordre des appels donne l'ordre de dessin.
//! Le pilote encadre automatiquement la capture puis essaie le compactage
//! et le repli ordinaire. Ne pas écrire de commande de fin soi-même.
use crate::occlusion::Window;

/// Trois bornes indépendantes pour les vues à gauche, à droite et éloignées.
/// Le programme fournit les coordonnées et vérifie l'appartenance au
/// domaine d'étalonnage (modèle, caméra, détail et poses validées).
/// En cas de doute, garder la capture sans utiliser la table.
///
/// ```
/// use ir68_3d::{stream::Profile,capture::ViewLimits,occlusion::Window};
/// let limits=ViewLimits::new(Window::new(51,179,25),Window::new(77,205,25),
///                            Window::new(0,255,25),1169);
/// let video=Profile::new(256,2);
/// assert!(limits.select(1050,-350).fits(video,51));
/// assert!(!limits.select(1050,350).fits(video,51));
/// assert!(limits.select(1200,400).fits(video,0));
/// assert!(!limits.select(1200,400).fits(video,256));
/// ```
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ViewLimits { left:Window, right:Window, far:Window, threshold:u16 }
impl ViewLimits {
    /// Le seuil de profondeur est inclus dans la zone éloignée.
    pub const fn new(left:Window,right:Window,far:Window,threshold:u16)->Self {
        Self{left,right,far,threshold}
    }
    /// Sélectionner la fenêtre latérale sans appliquer le seuil de distance.
    /// Utile pour un second critère calibré à toutes les profondeurs,
    /// comme l'identité des listes de deux niveaux de détail.
    #[inline(always)]
    pub const fn lateral(self,x:i16)->Window {
        if x<0 {self.left} else {self.right}
    }
    /// Pour une pose vérifiée uniquement, choisir la plage du niveau testé.
    /// Utiliser ensuite [Window::fits] avec la capacité du profil et l'angle.
    #[inline(always)]
    pub const fn select(self,z:u16,x:i16)->Window {
        let near=self.lateral(x);
        if z>=self.threshold {self.far} else {near}
    }
}

/// Adresse du pointeur de fonction installé par le démarrage de la cartouche.
pub const ENTRY:usize=0x1097d0;
/// Mot long réservé au pilote pour la sauvegarde du registre USP.
pub const SAVED_USP:usize=0x1097ec;

/// Soumettre un segment contrôlé. Au 257e appel, renvoyer `false` et
/// refuser la présentation complète, sans écrire hors du tampon.
///
/// # Safety
/// Depuis `ir68_frame` avec un atlas utilisant USP. Pour [crate::cover::Atlas::layered],
/// terminer les appels avant de réserver le premier plan.
/// Réserver [ENTRY], [SAVED_USP] et $1097F8 à $109FFF au pilote.
/// Garder la pile superviseur active et préserver USP dans les interruptions.
/// Ne pas imbriquer les captures.
#[cfg(target_arch="m68k")]
#[inline(always)]
pub unsafe fn push(segment:crate::cover::Segment)->bool {
    let entry=core::ptr::read_volatile(ENTRY as *const u32);
    let send:unsafe extern "C" fn(u32,u32)->u32=core::mem::transmute(entry);
    let [c,x,w,y]=segment.words();
    send((c as u32)<<16|x as u32,(w as u32)<<16|y as u32)!=0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cover::Atlas,stream::Profile};
    #[test]
    fn separate_zones() {
        let lim=ViewLimits::new(Window::new(0,12,25),Window::new(0,12,26),
                                Window::new(128,255,24),100);
        let v=Profile::new(25,1);
        assert!(lim.select(99,-1).fits(v,12));
        assert!(!lim.select(99,0).fits(v,12));
        assert!(!lim.select(100,-1).fits(v,12));
        assert!(lim.select(100,0).fits(v,255));
        assert!(!lim.select(100,0).fits(v,256));
        assert!(!lim.select(100,0).fits(v,127));
    }
    #[test]
    fn profiles() {
        for first in [291,512,8064] {
            let a=Atlas::supervisor(first);
            assert!(a.uses_usp() && a.allows_partial());
            assert!(!Atlas::partial(first).uses_usp());
            assert!(!Atlas::at(first).uses_usp());
            assert_eq!(a.bytes(),Atlas::partial(first).bytes());
        }
    }
}
