//! Adapter le dessin avant émission, sans changer l'horloge de jeu.
//!
//! Les quatre offres sont ordonnées de la plus fine à la plus économique.
//! Chaque offre doit inclure tous les objets protégés réellement visibles.
//! Fournir aussi un plan de secours limité à ces objets. Les coûts sont
//! des bornes **complètes** calculées en amont pour le profil demandé.
//!
//! ```
//! use ir68_3d::{adaptive::*,contract::Profile};
//! let mut g=Governor::new(Profile::STANDARD,3,0).unwrap();
//! let base=Cost{cycles:Some(80_000),irq:9000,columns:12,line:9,priority:true};
//! let mut views=[base;4];
//! views[0].cycles=Some(700_000);
//! assert_eq!(g.choose(base,views),Ok(1));
//! assert_eq!(g.choose(base,[base;4]),Ok(1)); // première occasion de remonter
//! assert_eq!(g.choose(base,[base;4]),Ok(1));
//! assert_eq!(g.choose(base,[base;4]),Ok(0));
//! ```
//! Le coût inclut les interruptions. Le pic IRQ est vérifié séparément.
//! Une durée inconnue interdit l'offre. Ne pas substituer zéro à une phase
//! absente. La composition et les écritures restent à la charge de l'appelant.
use crate::{contract::Profile,clipping::Clip};

/// Réglages d'un niveau, dans les unités du moteur de l'application.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Quality {
    pub faces:u16, pub far:u32, pub grid:u16, pub effects:u8,
}
impl Quality {
    /// Portée imposée si présente, sinon portée associée au niveau stabilisé.
    /// Appliquer à la sélection du décor. Conserver le plan proche et le
    /// test d'occultation sur chaque objet, y compris les objets réservés.
    pub const fn clip(self,manual:Option<u32>)->Clip{
        Clip::manual(match manual{Some(z)=>z,None=>self.far})
    }
}
/// Exemple de quatre maillages imbriqués. Le réglage du contour ne concerne
/// que le décor. Le moteur peut fournir son propre tableau de quatre offres.
pub const TERRAIN:[Quality;4]=[
    Quality{faces:512,far:2000,grid:1,effects:8},
    Quality{faces:128,far:1500,grid:1,effects:6},
    Quality{faces:32,far:1000,grid:2,effects:4},
    Quality{faces:2,far:500,grid:4,effects:2},
];
/// Nombre de colonnes simultanées en tout et sur la ligne la plus chargée.
/// Chaque accès à la réserve doit avoir été justifié par l'allocateur.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Cost{
    pub cycles:Option<u32>,pub irq:u32,pub columns:u16,pub line:u16,pub priority:bool,
}
/// L'erreur de capacité porte sur le plan indispensable, sans le décor.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Fault{Unknown,Window(u32),Columns(u16),Line(u16),Deadline(u32)}
/// Le cinquième code désigne le repli sans décor.
pub const ESSENTIAL:u8=4;
/// Le masque utilise les quatre bits bas. Une amélioration doit être
/// disponible pendant une série continue de décisions. Une baisse est immédiate.
#[derive(Clone,Copy)]
pub struct Governor{profile:Profile,budget:u32,wait:u8,level:u8,streak:u8}
impl Governor{
    /// Initialiser une fois, de préférence en constante. De 1 à 255 décisions
    /// consécutives avant de remonter d'un cran ou vers le niveau faisable
    /// le plus proche si le cran adjacent est impossible.
    pub const fn new(profile:Profile,wait:u8,start:u8)->Option<Self>{
        if wait==0 || start>ESSENTIAL{return None}
        match profile.divisor(){
            Some(d)=>Some(Self{profile,budget:profile.refresh*d as u32,wait,level:start,streak:0}),
            None=>None,
        }
    }
    pub const fn state(&self)->(u8,u8){(self.level,self.streak)}
    pub const fn budget(&self)->u32{self.budget}
    /// Vérifier également en amont la capacité de page, la RAM et le contenu.
    pub fn check(&self,c:Cost)->Result<(),Fault>{
        if c.columns>self.profile.screen{return Err(Fault::Columns(c.columns))}
        if !self.profile.accepts(c.line,c.columns,c.priority){return Err(Fault::Line(c.line))}
        if c.irq>self.profile.irq{return Err(Fault::Window(c.irq))}
        let t=c.cycles.ok_or(Fault::Unknown)?;
        if t>self.budget{return Err(Fault::Deadline(t))}
        if t<c.irq{return Err(Fault::Unknown)}
        Ok(())
    }
    /// Un échec casse la série de remontée. Ne jamais valider implicitement
    /// l'ancienne image à la place du plan indispensable.
    pub fn choose(&mut self,required:Cost,views:[Cost;4])->Result<u8,Fault>{
        if let Err(f)=self.check(required){self.streak=0;return Err(f)}
        let mut mask=0;
        for (i,cost) in views.iter().enumerate(){
            if self.check(*cost).is_ok(){mask|=1<<i;}
        }
        Ok(self.select(mask))
    }
    /// Variante pour masques déjà contrôlés, plan indispensable admissible.
    /// Spécialisable par le compilateur. Ne lit ni ne modifie la simulation.
    pub fn select(&mut self,mask:u8)->u8{
        let valid=(mask&15)|16;
        let best=valid.trailing_zeros()as u8;
        if best>=self.level || valid&(1<<self.level)==0{
            self.level=best;
            self.streak=0;
        }else{
            self.streak+=1;
            if self.streak==self.wait{
                self.streak=0;
                self.level-=1;
                while valid&(1<<self.level)==0{self.level-=1;}
            }
        }
        self.level
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const MIN:Cost=Cost{cycles:Some(608256),irq:17634,columns:96,line:96,priority:true};
    fn init()->Governor{Governor::new(Profile::STANDARD,3,1).unwrap()}
    #[test]fn capacities(){
        let mut g=init();
        assert_eq!(g.check(MIN),Ok(()));
        for (c,e) in [
            (Cost{irq:17635,..MIN},Fault::Window(17635)),
            (Cost{priority:false,..MIN},Fault::Line(96)),
            (Cost{columns:97,line:97,..MIN},Fault::Line(97)),
            (Cost{columns:382,..MIN},Fault::Columns(382)),
            (Cost{cycles:None,..MIN},Fault::Unknown),
            (Cost{cycles:Some(608257),..MIN},Fault::Deadline(608257))]{
            assert_eq!(g.choose(c,[MIN;4]),Err(e));
            assert_eq!(g.choose(MIN,[c;4]),Ok(ESSENTIAL));
        }
    }
    #[test]fn ramp(){
        let mut g=init();
        assert_eq!([15,15,2,8,11,11,11,0,1].map(|m|g.select(m)),[1,1,1,3,3,3,1,4,4]);
        assert!(Governor::new(Profile::STANDARD,0,0).is_none());
        assert!(Governor::new(Profile::STANDARD,1,5).is_none());
    }
    #[test]fn manual(){
        use crate::clipping::{Object,Role::*};
        for level in TERRAIN{
            let clip=level.clip(Some(1200));
            assert_eq!(clip.far(),1200);
            assert_eq!(level.clip(None).far(),level.far);
            assert!(clip.keep(Object::new(Scenery,1201,1,true)));
            assert!(!clip.keep(Object::new(Scenery,1202,1,true)));
            for role in [Ship,Shot]{
                assert!(clip.keep(Object::new(role,9000,0,true)));
                assert!(!clip.keep(Object::new(role,9000,0,false)));
                assert!(!clip.keep(Object::new(role,-1,0,true)));
            }
        }
    }
}
