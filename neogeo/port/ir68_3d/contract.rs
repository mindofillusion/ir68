//! Contrat de ressources du moteur. La cadence est vérifiée sans arrondi.
//!
//! ```
//! use ir68_3d::contract::{Profile,Frame,Fault};
//! const PROFILE: Profile = Profile::STANDARD;
//! const HEADER: [u32;16] = PROFILE.header();
//! assert_eq!((HEADER[5],HEADER[6]), (3,608_256));
//! let mut f = Frame::new(PROFILE);
//! f.charge(450_000).unwrap();
//! for irq in [8636,748,14274] { f.vblank(irq).unwrap(); }
//! assert_eq!(f.finish(), Ok(134598));
//! assert_eq!(f.vblank(700), Err(Fault::Refresh));
//! ```
//! Compter une interruption une seule fois. La marge retournée porte sur
//! les phases déclarées. Une mesure incomplète ne constitue pas une garantie.
use crate::bands::{COLUMNS,PER_LINE};
/// Octets réellement accessibles au jeu entre 0x100000 et 0x10F2FF.
pub const GAME_BYTES:u32=0xf300;

/// Les groupes de tuiles peuvent employer la réserve seulement sur demande.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Profile {
    pub hz:u32, pub refresh:u32, pub min:u16, pub target:u16, pub max:u16,
    pub graphics:u32, pub engine:u32, pub game:u32, pub stack:u32, pub io:u32,
    pub line:u16, pub reserve:u16, pub screen:u16, pub irq:u32,
}
impl Profile {
    /// Profil commun AES et MVS sur le banc à 12 MHz. Les 6 912 octets
    /// hors moteur et jeu sont répartis en 4 Kio de pile et 2 816 octets d'E/S.
    pub const STANDARD:Self=Self{hz:12_000_000,refresh:202_752,min:15,target:20,max:25,
        graphics:524288,engine:24576,game:30720,stack:4096,io:2816,
        line:92,reserve:4,screen:381,irq:17634};
    /// Entier de 1 à 255 rafraîchissements minimisant l'écart de fréquence.
    /// En cas d'égalité, priorité à la cadence la plus rapide.
    pub const fn divisor(self)->Option<u8>{
        if self.min==0 || self.target<self.min || self.max<self.target || self.hz==0 ||
           self.refresh==0 || self.irq>self.refresh || self.irq==0 ||
           self.line==0 || self.line as u32+self.reserve as u32>PER_LINE as u32 ||
           self.screen==0 || self.screen>COLUMNS || self.graphics==0 || self.graphics%128!=0 ||
           self.engine as u64+self.game as u64+self.stack as u64+self.io as u64>GAME_BYTES as u64 {
            return None;
        }
        let mut d=1u64;
        let mut best=0;
        let mut error=0;
        while d<=255 {
            let time=d*self.refresh as u64;
            let hz=self.hz as u64;
            if time<=u32::MAX as u64 && self.min as u64*time<=hz && hz<=self.max as u64*time {
                let diff=hz.abs_diff(time*self.target as u64);
                if best==0 || diff*best<error*d {best=d;error=diff;}
            }
            d+=1;
        }
        if best==0 {None} else {Some(best as u8)}
    }
    /// Export en section ELF .ir68.budget. Les profils invalides échouent
    /// à la compilation lorsque la méthode est appelée dans une constante.
    pub const fn header(self)->[u32;16]{
        let d=match self.divisor(){Some(x)=>x as u32,None=>panic!("IR68 profil impossible")};
        [1,self.hz,self.refresh,self.min as u32,self.max as u32,d,d*self.refresh,
         self.graphics,self.engine,self.game,self.stack,self.io,self.line as u32,
         self.reserve as u32,self.screen as u32,self.irq]
    }
    /// Accorder la réserve uniquement aux groupes qui ont une priorité.
    pub const fn accepts(self,peak:u16,columns:u16,priority:bool)->bool{
        let extra=if priority {self.reserve} else {0};
        peak<=columns && columns<=self.screen && columns<=COLUMNS &&
        peak<=PER_LINE && peak as u32<=self.line as u32+extra as u32
    }
}
/// Une erreur invalide le bilan de l'image, même si l'appelant l'ignore.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Fault{Profile,Deadline,Window,Refresh}
/// Décompte monotone sans allocation. Alimenter avec les coûts du banc ou
/// les majorants du compilateur. Le compteur ne mesure pas lui-même le CPU.
pub struct Frame {left:u32,window:u32,pending:u8,error:Option<Fault>}
impl Frame{
    /// Utiliser une constante pour éviter le calcul du profil dans la boucle.
    pub const fn new(p:Profile)->Self{
        match p.divisor(){
            Some(d)=>Self{left:d as u32*p.refresh,window:p.irq,pending:d,error:None},
            None=>Self{left:0,window:0,pending:0,error:Some(Fault::Profile)}
        }
    }
    fn fail(&mut self,err:Fault)->Result<(),Fault>{self.error=Some(err);Err(err)}
    pub fn charge(&mut self,cycles:u32)->Result<(),Fault>{
        if let Some(e)=self.error{return Err(e)}
        if cycles>self.left{return self.fail(Fault::Deadline)}
        self.left-=cycles;Ok(())
    }
    /// Inclure l'entrée et le retour d'interruption dans la durée.
    pub fn vblank(&mut self,cycles:u32)->Result<(),Fault>{
        if let Some(e)=self.error{return Err(e)}
        if self.pending==0{return self.fail(Fault::Refresh)}
        if cycles>self.window{return self.fail(Fault::Window)}
        self.charge(cycles)?;self.pending-=1;Ok(())
    }
    pub fn finish(&self)->Result<u32,Fault>{
        if let Some(e)=self.error{return Err(e)}
        if self.pending>0{return Err(Fault::Refresh)}
        Ok(self.left)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const P:Profile=Profile::STANDARD;
    #[test] fn cadence(){
        assert_eq!(P.divisor(),Some(3));
        assert_eq!(Profile{min:20,..P}.divisor(),None);
        assert_eq!(Profile{max:30,target:30,..P}.divisor(),Some(2));
        assert_eq!(Profile{refresh:240000,..P}.divisor(),Some(3));
        assert_eq!(Profile{hz:u32::MAX,refresh:u32::MAX,min:1,..P}.divisor(),Some(1));
        assert!(Profile{engine:u32::MAX,..P}.divisor().is_none());
    }
    #[test] fn thresholds(){
        for n in [91,92,93,95,96,97]{
            assert_eq!(P.accepts(n,n,false),n<=92);
            assert_eq!(P.accepts(n,n,true),n<=96);
        }
        for n in [380,381,382] {assert_eq!(P.accepts(92,n,false),n<=381);}
        for n in [4095,4096,4097]{assert_eq!(Profile{stack:n,..P}.divisor().is_some(),n<=4096);}
    }
    #[test] fn windows(){
        for n in [17633,17634,17635] {
            let mut f=Frame::new(P);
            assert_eq!(f.vblank(n).is_ok(),n<=17634);
            if n>17634 {assert_eq!(f.finish(),Err(Fault::Window));}
        }
        for n in [608255,608256,608257]{
            let mut f=Frame::new(P);
            assert_eq!(f.finish(),Err(Fault::Refresh));
            for _ in 0..3{f.vblank(1).unwrap();}
            let _=f.charge(n-3);
            assert_eq!(f.finish().is_ok(),n<=608256);
        }
        assert_eq!(Frame::new(Profile{hz:0,..P}).finish(),Err(Fault::Profile));
    }
}
/// Choix utilisateur à conserver avec le profil. Remplacer un niveau
/// uniquement avant la préparation des commandes de la prochaine image.
/// ```
/// use ir68_3d::contract::{Policy,Distance,Quality};
/// use ir68_3d::clipping::{Object,Role};
/// let policy=Policy { quality:Quality::High, distance:Distance::Manual(500) };
/// let c=policy.clip().unwrap();
/// assert!(!c.keep(Object::new(Role::Scenery,501,0,true)));
/// assert!(c.keep(Object::new(Role::Shot,5000,0,true)));
/// ```
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Policy {pub quality:Quality,pub distance:Distance}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Quality { Full, High, Medium, Emergency }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Distance { Off, Manual(u32), Auto{min:u32,start:u32,max:u32,step:u32,budget:u32} }
impl Policy {
    /// Construire une fois, puis appeler Clip::observe en fin d’image.
    pub const fn clip(self)->Option<crate::clipping::Clip>{
        use crate::clipping::Clip;
        match self.distance{
            Distance::Off=>Some(Clip::off()),
            Distance::Manual(f)=>Some(Clip::manual(f)),
            Distance::Auto{min,start,max,step,budget}=>Clip::automatic(min,start,max,step,budget),
        }
    }
}
