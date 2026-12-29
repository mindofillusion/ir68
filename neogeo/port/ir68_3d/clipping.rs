//! Plan lointain facultatif et réservation des objets de jeu.
//!
//! ```
//! use ir68_3d::clipping::{Clip, Object, Role};
//! let mut clip = Clip::automatic(500, 1000, 3000, 100, 180_000).unwrap();
//! clip.observe(185_000); // la prochaine image utilisera 900
//! let scene = [
//!     Object::new(Role::Scenery, 950, 10, true),
//!     Object::new(Role::Scenery, 200, 10, true),
//!     Object::new(Role::Ship, 4000, 20, true),
//!     Object::new(Role::Shot, 4500, 1, true),
//! ];
//! let mut draw = [false; 4];
//! clip.select(&scene, 2, &mut draw).unwrap();
//! assert_eq!(draw, [false, false, true, true]);
//! ```
//!
//! La priorité réserve les objets avant de les dessiner. Parcourir ensuite
//! le masque dans l'ordre normal de profondeur. Toujours effectuer le
//! découpage géométrique au plan proche et sur les bords de l'écran.

/// Les rôles protégés passent avant le décor, quelle que soit la profondeur.
/// Utiliser `Important` pour une balise ou une autre priorité personnalisée.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Scenery, Important, Ship, Shot }

/// Volume dans l'espace caméra. Le rayon doit englober le mouvement
/// d'un tir entre les deux extrémités de son segment.
#[derive(Clone, Copy)]
pub struct Object {
    role: Role,
    z: i32,
    radius: u32,
    in_view: bool,
}
impl Object {
    /// Le dernier paramètre est le résultat du test de champ conservateur.
    /// En cas de doute, passer true et effectuer le découpage en aval.
    #[inline(always)]
    pub const fn new(role:Role,z:i32,radius:u32,in_view:bool)->Self {
        Self{role,z,radius,in_view}
    }
    #[inline(always)]
    /// Réserver en priorité les rôles importants, les vaisseaux et les tirs.
    pub fn protected(&self)->bool { self.role!=Role::Scenery }
}

/// Sans allocation. Un pas de recul par dépassement, un pas d'extension
/// après quatre mesures consécutives à 87,5 % du budget ou moins.
#[derive(Clone,Copy)]
pub struct Clip {
    min:u32, far:u32, max:u32, step:u32, budget:u32, good:u8,
}
/// L'appelant doit augmenter la capacité ou compacter ses primitives.
/// Aucune sélection partielle n'est écrite en cas d'erreur.
#[derive(Debug,PartialEq,Eq)]
pub struct Overload { pub required:usize }

impl Clip {
    /// Conserver l'ensemble du champ visible.
    #[inline(always)]
    pub const fn off()->Self { Self::manual(u32::MAX) }
    /// Distance inclusive en unités caméra. Un objet à cheval reste entier.
    #[inline(always)]
    pub const fn manual(far:u32)->Self {
        Self{min:far,far,max:far,step:0,budget:0,good:0}
    }
    /// Toutes les durées sont des cycles par image, sur la même horloge.
    #[inline(always)]
    pub const fn automatic(min:u32,start:u32,max:u32,step:u32,budget:u32)->Option<Self>{
        if min>start || start>max || step==0 || budget==0 {return None;}
        Some(Self{min,far:start,max,step,budget,good:0})
    }
    /// Seuil qui s'appliquera à la prochaine sélection.
    #[inline(always)]
    pub const fn far(&self)->u32 {self.far}
    /// Une seule fois en fin d'image avec le coût complet, attentes comprises.
    #[inline(always)]
    pub fn observe(&mut self,cycles:u32) {
        if self.step==0{return;}
        if cycles>self.budget {
            self.far=self.far.saturating_sub(self.step).max(self.min);
            self.good=0;
        }else if cycles<=self.budget-(self.budget>>3)-u32::from(self.budget&7!=0) {
            self.good+=1;
            if self.good==4 {
                self.far=self.far.saturating_add(self.step).min(self.max);
                self.good=0;
            }
        }else{self.good=0;}
    }
    /// Le plan lointain exclut seulement le décor entièrement au-delà.
    /// Rejeter les volumes hors champ ou entièrement derrière la caméra.
    #[inline(always)]
    pub fn keep(&self,o:Object)->bool { self.rank(o)!=0 }
    #[inline(always)]
    fn rank(&self,o:Object)->u32 {
        if !o.in_view {return 0;}
        if o.z<=0 {
            if o.radius<=o.z.unsigned_abs() {return 0;}
        }else if !o.protected() && (o.z as u32).saturating_sub(o.radius)>self.far {
            return 0;
        }
        if o.protected() {2} else {1}
    }
    /// Un emplacement logique par objet, avec priorité stable pour le décor
    /// dans l'ordre fourni. En sortie, compter un booléen par entrée.
    /// La capacité physique par ligne de sprites reste à contrôler en aval.
    #[inline(always)]
    pub fn select<const N:usize>(&self,objects:&[Object;N],slots:usize,draw:&mut [bool;N])
        ->Result<(),Overload>{
        let ranks=objects.map(|o| self.rank(o));
        let mut required=0;
        for &r in &ranks { required+=(r>>1) as usize; }
        if required>slots {return Err(Overload{required});}
        let mut free=slots-required;
        for (take,&r) in draw.iter_mut().zip(&ranks) {
            *take=match r {
                2=>true,
                1 if free!=0=>{free-=1;true},
                _=>false,
            };
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[inline(always)]
    fn protected_and_bounds(){
        let c=Clip::manual(1024);
        for role in [Role::Ship,Role::Shot,Role::Important,Role::Scenery]{
            let keep=|z,r|c.keep(Object::new(role,z,r,true));
            assert!(keep(1025,1));
            assert_eq!(keep(1025,0),role!=Role::Scenery);
            assert!(keep(i32::MIN,u32::MAX));
            assert!(!keep(i32::MIN,1<<31));
            assert!(!keep(0,0));
            assert!(!c.keep(Object::new(role,500,40,false)));
            assert!(Clip::off().keep(Object::new(role,i32::MAX,0,true)));
        }
    }
    #[test]
    fn no_silent_loss(){
        let c=Clip::manual(1);
        let mut mask=[true,false,false];
        let v=[Object::new(Role::Scenery,1,0,true),Object::new(Role::Shot,20,0,true),
               Object::new(Role::Ship,60,0,true)];
        assert_eq!(c.select(&v,1,&mut mask),Err(Overload{required:2}));
        assert_eq!(mask,[true,false,false]);
        c.select(&v,2,&mut mask).unwrap();
        assert_eq!(mask,[false,true,true]);
    }
    #[test]
    fn hysteresis(){
        assert!(Clip::automatic(10,9,20,5,16).is_none());
        assert!(Clip::automatic(10,11,20,0,16).is_none());
        assert!(Clip::automatic(10,11,20,5,0).is_none());
        let mut c=Clip::automatic(10,14,20,u32::MAX,17).unwrap();
        c.observe(18);
        for n in [14,14,14,15,14,14,14]{c.observe(n);assert_eq!(c.far(),10);}
        c.observe(14);
        assert_eq!(c.far(),20);
        let mut c=Clip::manual(9);
        c.observe(u32::MAX);
        assert_eq!(c.far(),9);
    }
}
