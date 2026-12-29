//! Choix de rendu à la compilation pour des séries comparables.
//! Une série doit couvrir aussi le passage de la carte précédente à la suivante.
//!
//! ```
//! use ir68_3d::{budget::Budget,video_budget::{Flow,Limits},routing::{Route,Policy}};
//! let f=Flow::measure(128,0,640,&[(120,60,8)]).unwrap();
//! let r=Route{flow:f,columns:5,line:5,closed:0,valid:1};
//! let mut p=Policy::new(Limits::new(Budget::new(128,0),640,60,8));
//! assert_eq!(p.select(&[r]),Some(0));
//! p.line=4;
//! assert_eq!(p.select(&[r]),None);
//! ```
use crate::video_budget::{Flow,Limits};
/// closed = 1 exige un répertoire de motifs connu. valid = 1 après contrôle
/// des indices de couleur, de l'ordre des écritures et des bornes du profil.
#[repr(C)]
#[derive(Clone,Copy,Debug)]
pub struct Route{
    pub flow:Flow,
    pub columns:u16,
    pub line:u16,
    pub closed:u16,
    pub valid:u16,
}
pub struct Policy{
    pub limits:Limits,
    pub columns:u16,
    pub line:u16,
    pub allow_closed:bool,
}
impl Policy{
    pub const fn new(limits:Limits)->Self{Self{limits,columns:381,line:96,allow_closed:true}}
    /// Les plafonds de colonnes et par ligne représentent les ressources
    /// encore disponibles après réservation du reste de la scène.
    pub fn select(&self,plans:&[Route])->Option<usize>{
        plans.iter().enumerate().filter(|(_,r)|
            r.valid==1 && (r.closed==0 || (r.closed==1 && self.allow_closed))
            && r.columns<=self.columns.min(381) && r.line<=self.line.min(96)
            && r.line<=r.columns && self.limits.choose(core::slice::from_ref(&r.flow)).is_some()
        ).min_by_key(|(i,r)|{
            let c=r.flow.cpu;
            (c.cycles,c.peak,c.rom,c.ram,r.flow.graphics,r.line,r.columns,*i)
        }).map(|(i,_)|i)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::budget::Budget;
    #[test]fn fallback(){
        let f=Flow::measure(120,0,640,&[(40,9,2)]).unwrap();
        let a=Route{flow:f,columns:0,line:0,closed:1,valid:1};
        let b=Route{columns:5,line:3,closed:0,..a};
        let mut p=Policy::new(Limits::new(Budget::new(120,0),640,9,2));
        assert_eq!(p.select(&[a,b]),Some(0));
        p.allow_closed=false;assert_eq!(p.select(&[a,b]),Some(1));
        p.columns=4;assert_eq!(p.select(&[a,b]),None);
        assert!(p.select(&[Route{valid:0,columns:0,line:0,..b}]).is_none());
        assert!(p.select(&[]).is_none());
    }
}
