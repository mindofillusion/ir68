//! Répartir les calculs d’image entre deux coupes d’un scénario.
//!
//! Un pas est une occasion de calculer une image. Le temps du monde et le son
//! continuent aussi lorsque l’image précédente est conservée. Le premier pas
//! est toujours dessiné. À partir de deux images, le dernier l’est aussi.
//! Le reste de la division est distribué sans table de dates.
//!
//! ```
//! use ir68_3d::pacing::{Cue, Pulse};
//! let cue = Cue::new(8, 4).unwrap();
//! let mut phase = Pulse::new();
//! let mut frames = Vec::new();
//! for tick in 0..8 {
//!     if phase.next(&cue) == 1 { frames.push(tick); }
//! }
//! assert_eq!(frames, [0, 3, 5, 7]);
//! assert_eq!(phase.next(&cue), 2);
//! ```
//! L’effectif est une cible globale par plan. Cette méthode ne reconstitue
//! pas les irrégularités des dates d’une capture. Pour rendre chaque pas,
//! utiliser le même nombre pour les deux arguments de [Cue::new].

/// Deux mots big-endian dans la table MC68000. Jusqu’à 32 768 pas par plan.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cue { span:u16, images:u16 }
impl Cue {
    pub const fn new(span:u16,images:u16)->Option<Self>{
        if span>32768 || images==0 || images>span {None}
        else {Some(Self{span,images})}
    }
    pub const fn span(&self)->u16{self.span}
    pub const fn images(&self)->u16{self.images}
}
/// Créer un état neuf à chaque changement de plan. Garder la même consigne
/// pendant tout le plan. Les quatre octets se remettent à zéro ensemble.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pulse { step:u16, remainder:u16 }
impl Pulse {
    pub const fn new()->Self{Self{step:0,remainder:0}}
    pub const fn position(&self)->u16{self.step}
    /// 0 conserve l’image, 1 demande son calcul, 2 indique la fin sans avancer.
    /// Avancer la simulation dans les deux premiers cas.
    #[inline(always)]
    pub fn next(&mut self,c:&Cue)->u32{
        if self.step>=c.span{return 2}
        self.step+=1;
        if self.step==1{return 1}
        let n=self.remainder.wrapping_add(c.images-1);
        let divisor=c.span-1;
        if n<divisor{self.remainder=n;return 0}
        self.remainder=n-divisor;
        1
    }
}
#[cfg(test)] mod tests{
    use super::*;
    fn check(len:u16,count:u16){
        let q=Cue::new(len,count).unwrap();
        let mut p=Pulse::new();
        let mut draws=0;
        for i in 0..len{
            let d=p.next(&q);assert!(d<=1);draws+=d;
            let target=1+u32::from(i)*u32::from(count-1)/u32::from((len-1).max(1));
            assert_eq!(draws,target);
        }
        let end=p;
        assert_eq!(p.next(&q),2);
        assert_eq!(p,end);assert_eq!(draws,count as u32);
    }
    #[test]fn phase(){
        for n in 1..=96{for k in 1..=n{check(n,k)}}
        for k in [1,2,111,32767,32768]{check(32768,k)}
    }
    #[test]fn limits(){
        for (n,k) in [(0,0),(1,0),(2,3),(32769,1)]{assert!(Cue::new(n,k).is_none())}
        assert_eq!(core::mem::size_of::<Cue>(),4);
        assert_eq!(core::mem::size_of::<Pulse>(),4);
    }
}
