//! Parcours local à pas fixe pour les mires de vol. La simulation ne
//! consulte ni le maillage ni les paramètres de la caméra.
//!
//! ```
//! use ir68_3d::sortie::{State,Rig};
//! let mut w=State::new();
//! let mut cam=Rig::new();
//! for _ in 0..96 {
//!     w.advance(0);
//!     cam.follow(&w,1,0);
//! }
//! assert_eq!((w.hit,w.touch,w.z),(1,1,192));
//! ```
//! Les coordonnées sont locales à la scène. X croît vers la droite,
//! Y vers le bas. Le sol est à 40, les roues à six unités sous la coque.
//! Après 96 pas, initialiser une nouvelle mission avant de continuer.
use crate::{collision,combat,director,flight,landing::Approach,navigation,universe};
pub const STEPS:i32=96;
pub const ENEMY_Z:i32=228;
pub const RADIUS:i32=8;

/// État physique commun aux caméras. Dans ce banc, la cible suit une
/// trajectoire rectiligne. Les contacts d'arme utilisent une sphère continue.
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{
    pub time:i32,pub x:i32,pub altitude:i32,pub z:i32,pub vx:i32,
    pub target:i32,pub bolt:i32,pub hit:i32,pub gear:i32,pub touch:i32,
    pub flash:i32,pub sector:i32,pub shots:i32,pub origin:i32,pub muzzle:i32,
    pub cooldown:i32,
}
impl State{
    pub const fn new()->Self{
        Self{time:0,x:0,altitude:48,z:0,vx:0,target:-53,bolt:0,hit:0,gear:0,touch:0,
             flash:0,sector:4096,shots:0,origin:0,muzzle:0,cooldown:0}
    }
    /// Appliquer les commandes normalisées par pad68. B réserve les axes à
    /// la caméra, C inhibe le train et D remplace le tir automatique par A.
    /// Les commandes gauche et droite corrigent la route du pilote automatique.
    #[inline(always)]
    pub fn advance(&mut self,keys:i32){
        let t=self.time;
        if t>=STEPS{return}
        let nav=if keys&32!=0{0}else{keys};
        let course=if t<8{8}else if t<16{4}else{0};
        let intent=if nav&12!=0{nav}else{course};
        self.sector=navigation::axis(self.sector,intent,4,8);
        let direction=(self.sector-4096)-self.x;
        self.vx=combat::thrust(self.vx,direction,1,1,1);
        self.x=flight::bound(self.x+self.vx,-18,18);
        self.z=flight::advance(self.z,-2,0,192).0;
        if t<24||t>=72{self.altitude-=1;}
        if t>=72 && keys&64==0{self.gear=flight::bound(self.gear+10,0,100);}
        self.touch=Approach::contact(self.altitude,self.gear) as i32;
        let old=self.target;
        self.target+=1;
        if self.flash>0{self.flash-=1;}
        if self.cooldown>0{self.cooldown-=1;}
        if self.hit==0{
            let fire=t>=24 && t<72 && (keys&16!=0 || t==48 && keys&128==0) && self.cooldown==0 && self.bolt==0;
            if fire{
                self.cooldown=combat::COOL;
                self.shots+=1;
                self.origin=self.z;
                self.muzzle=self.x;
            }
            if self.bolt!=0 || fire{
                let dz=ENEMY_Z-self.origin;
                let x=self.muzzle;
                if collision::cannon(&mut self.bolt,fire,[old-x,0,dz],[self.target-x,0,dz],RADIUS){
                    self.hit=1;
                    self.flash=6;
                }
            }
        }
        universe::advance(&mut self.time,1);
    }
}
/// Caméra d'accompagnement, de mise en scène ou libre en translation.
/// Les offsets libres restent mémorisés tant que l'utilisateur maintient B.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(C)]
pub struct Rig{pub x:i32,pub y:i32,pub z:i32,pub dx:i32,pub dy:i32}
impl Rig{
    pub const fn new()->Self{Self{x:0,y:0,z:0,dx:0,dy:0}}
    /// Mode zéro pour la poursuite centrée. Mode un pour les travellings.
    #[inline(always)]
    pub fn follow(&mut self,w:&State,mode:i32,keys:i32){
        if keys&32!=0{
            self.dx=flight::bound(navigation::axis(self.dx+32,keys,4,8)-32,-16,16);
            self.dy=flight::bound(navigation::axis(self.dy+32,keys,1,2)-32,-5,5);
        }else if mode!=0{
            let q=director::ease((w.time&31)*8);
            let d=director::mix(-12,12,q);
            let goal=if w.time&32==0{d}else{-d};
            self.dx+=flight::bound(goal-self.dx,-2,2);
            self.dy+=flight::bound(director::mix(0,-3,q)-self.dy,-1,1);
        }else{self.dx=0;self.dy=0;}
        self.x=w.x+self.dx;
        self.y=flight::bound(34-w.altitude-16+self.dy,-32,24);
        self.z=w.z-64;
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn mission(){
        let mut a=State::new();let mut b=a;let mut c=Rig::new();
        for t in 0..96{
            a.advance(0);b.advance(40);c.follow(&b,1,40);
            assert_eq!(a,b);
            assert_eq!(a.z,(t+1)*2);
            assert_eq!(a.hit,(t>=51)as i32);
            assert_eq!(a.touch,(t==95)as i32);
        }
        assert_eq!(c.dx,16);assert_eq!(a.x,0);
        a.advance(0);assert_eq!(a,b);
    }
    #[test]fn failure(){
        let mut a=State::new();
        for _ in 0..96{a.advance(192);}
        assert_eq!((a.altitude,a.gear,a.touch,a.shots,a.hit),(0,0,0,0,0));
    }
}
