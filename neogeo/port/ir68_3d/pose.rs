//! Occultation pour poses discrètes. La table reste liée au masque,
//! aux sommets et à l'arrondi utilisés pendant la préparation.
//!
//! ```
//! use ir68_3d::pose::{Pose, Interval};
//! let p = Pose {center:[100,100], cos:0, sin:4096};
//! assert_eq!(p.vertex([3,5]),Some([95,103]));
//! assert!(!Interval::DRAW.hidden(0));
//! ```
use crate::coverage::{Triangle, Coverage, HiddenRange};

/// Rotation dans le plan après projection. cos et sin incluent le facteur
/// d'échelle en Q12. Les demi-pixels sont arrondis vers le haut.
#[derive(Clone,Copy,Debug)]
pub struct Pose {
    pub center:[i16;2],
    pub cos:i16,
    pub sin:i16,
}
impl Pose {
    /// Retourne None en cas de dépassement, sans saturation des coordonnées.
    pub fn vertex(self,[x,y]:[i16;2])->Option<[i16;2]>{
        let (x,y,c,s)=(x as i64,y as i64,self.cos as i64,self.sin as i64);
        let coord=|v:i64,k:i16| i16::try_from(((v+2048)>>12)+k as i64).ok();
        Some([coord(x*c-y*s,self.center[0])?,coord(x*s+y*c,self.center[1])?])
    }
    /// Trier les sommets par Y. Le retour None impose le chemin général.
    pub fn face(self, t:Triangle)->Option<Triangle>{
        let mut p=[self.vertex(t[0])?,self.vertex(t[1])?,self.vertex(t[2])?];
        for (i,j) in [(0,1),(1,2),(0,1)] {
            if p[i][1]>p[j][1] { p.swap(i,j); }
        }
        if p[0][1]==p[1][1] || p[1][1]==p[2][1] {None} else {Some(p)}
    }
    /// Préparation hors ligne. En cas d'échec, ignorer le tampon et dessiner
    /// normalement. Le centre, le premier plan et Y doivent rester les mêmes.
    pub fn prepare(self,mask:&Coverage,local:&[Triangle],screen:&mut[Triangle],lo:i16,hi:i16)
        ->Option<Interval> {
        if local.is_empty() || screen.len()!=local.len(){return None;}
        for (dst,src) in screen.iter_mut().zip(local) { *dst=self.face(*src)?; }
        Some(match HiddenRange::prepare(mask,screen,lo,hi) {
            Some(h)=>{let [a,b]=h.bounds(); Interval{first:a,width:b-a}},
            None=>Interval::DRAW
        })
    }
}

/// Deux mots par pose. Une largeur négative interdit l'élimination.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(C)]
pub struct Interval { first:i16, width:i16 }
impl Interval {
    pub const DRAW:Self=Self{first:0,width:-1};
    pub const fn words(self)->[i16;2]{[self.first,self.width]}
    pub const fn hidden(self,dx:i16)->bool{
        self.width>=0 && dx.wrapping_sub(self.first) as u16 <= self.width as u16
    }
    /// Une pose inconnue ne donne jamais l'autorisation de sauter le dessin.
    pub fn lookup(table:&[Self], id:usize, dx:i16)->bool{
        table.get(id).is_some_and(|p|p.hidden(dx))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn guard(){
        let a=Interval{first:-4,width:7};
        for x in i16::MIN..=i16::MAX {
            assert_eq!(a.hidden(x),(-4..=3).contains(&x));
            assert!(!Interval::DRAW.hidden(x));
        }
        assert!(!Interval::lookup(&[a],1,0));
    }
    #[test] fn failures(){
        let mut p=Pose{center:[100,100],cos:4096,sin:0};
        assert_eq!(p.face([[1,0],[2,0],[3,1]]),None);
        assert_eq!(p.prepare(&Coverage::new(),&[],&mut[],0,1),None);
        p.cos=-32768;p.sin=-32768;
        assert_eq!(p.vertex([-32768,-32768]),None);
    }
    #[test] fn away(){
        let p=Pose{center:[100,100],cos:4096,sin:0};
        let t=[[1,1],[9,9],[3,14]];
        assert_eq!(p.prepare(&Coverage::new(),&[t],&mut [t],0,1),Some(Interval::DRAW));
    }
}
