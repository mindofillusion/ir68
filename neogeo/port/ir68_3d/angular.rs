//! Index direct des angles de capture et table des niveaux sans les 322 bords.
//!
//! Pour une scène étalonnée, associer une statique Routes à une statique
//! Angular. La construction conserve les contrôles du format Witness.
//! Au premier plan, consulter les niveaux avant de décider de capturer.
//! Après validation de la zone opaque, choisir les dessins arrière.
//!
//! ```
//! use ir68_3d::{edges::EdgeMap,angular::{Routes,Angular}};
//! let mut direct=[true;256];
//! direct[0]=false;
//! let map=EdgeMap::ordered([[54,65]],[0;256],direct).unwrap();
//! let levels=Routes::new(&map).unwrap();
//! let mut keys=[255;128];
//! keys[0]=0;
//! let gate=Angular::new(&map,[0,0],1,keys,[(54,255,1)]).unwrap();
//! assert_eq!(levels.levels()[1],2);
//! assert_eq!(gate.from_capture(0,|| (54,22)),1);
//! assert_eq!(gate.from_capture(0,|| (54,20)),0);
//! assert_eq!(gate.from_capture(1,|| unreachable!()),0);
//! ```
//!
//! Le domaine est celui de la calibration. Les limites ne dispensent
//! pas du contrôle de la pose ni de l'opacité du panneau.
use crate::{edges::EdgeMap,witness::Witness};

/// Version compacte de la carte, pour IR68_EDGES en section `.ir68.edges`.
#[repr(C)]
pub struct Routes {
    version:u16,objects:u16,width:u16,check:u16,levels:[u8;256],
}
impl Routes {
    /// Conserver les niveaux et la voie directe d'une carte ordonnée.
    pub const fn new(map:&EdgeMap)->Option<Self> {
        if map.route(0).is_none() {return None;}
        let objects=map.edges()[320].count_ones()as u16;
        let mut sum=objects as u32;
        let mut i=0;
        while i<256 {sum+=(i+1)as u32*map.levels()[i]as u32;i+=1;}
        Some(Self{version:0x8401,objects,width:320,check:sum as u16^0x8401,levels:*map.levels()})
    }
    /// Bits faibles pour les objets simplifiables, bit suivant pour la voie directe.
    pub const fn levels(&self)->&[u8;256] {&self.levels}
}

/// Profil IR68_WITNESS dans `.ir68.witness`. Chaque angle donne directement
/// l'indice de la décision, ou 255 pour une pose sans capture.
#[repr(C)]
pub struct Angular<const N:usize> {
    version:u16,count:u16,shifts:[u8;2],len:u8,objects:u8,check:u16,reserved:u16,
    words:[u32;N],indices:[u8;256],
}
impl<const N:usize> Angular<N> {
    /// Mêmes arguments que Witness::new. Construire Routes avec la même carte.
    pub const fn new(map:&EdgeMap,shifts:[u8;2],len:u8,indices:[u8;128],
                     entries:[(u8,u8,u16);N])->Option<Self> {
        let Some(base)=Witness::new(map,shifts,len,indices,entries) else {return None;};
        let objects=map.edges()[320].count_ones()as u8;
        let mut out=[255u8;256];
        let mut sum=N as u32+3*shifts[0]as u32+5*shifts[1]as u32+7*len as u32+11*objects as u32;
        let mut i=0;
        while i<N {
            let word=base.words()[i];
            sum+=(2*i+13)as u32*(word>>16)+(2*i+15)as u32*(word&65535);
            i+=1;
        }
        i=0;
        while i<256 {
            if let Some(slot)=base.slot(i as u32) {out[i]=indices[slot];}
            sum+=(i+17)as u32*map.levels()[i]as u32+(2*i+19)as u32*out[i]as u32;
            i+=1;
        }
        Some(Self{version:0x8402,count:N as u16,shifts,len,objects,
             check:sum as u16^0x8402,reserved:0,words:*base.words(),indices:out})
    }
    /// Indices pour les angles 0 à 255, avec 255 comme valeur réservée.
    pub const fn indices(&self)->&[u8;256] {&self.indices}
    /// Les mots de décision sont identiques à ceux de Witness.
    pub const fn words(&self)->&[u32;N] {&self.words}
    /// Lire un segment (x, largeur doublée). La fermeture est ignorée
    /// lorsque l'angle est hors domaine. Zéro demande le dessin complet.
    #[inline(always)]
    pub fn from_capture(&self,j:u32,read:impl FnOnce()->(u16,u16))->u32 {
        use core::ptr::read_volatile as get;
        if j>255 {return 0;}
        // Le constructeur réserve 255 aux angles de la voie directe.
        let code=unsafe {get(self.indices.as_ptr().add(j as usize))};
        if code==255 {return 0;}
        let (x,doubled)=read();
        let width=doubled>>1;
        if doubled==0 || doubled&1!=0 {return 0;}
        // Witness::new impose code < N pour chaque capture.
        // Les limites occupent les deux octets de poids fort. Le masque
        // occupe le demi-mot de poids faible, aligné comme le mot initial.
        unsafe {
            let entry=self.words.as_ptr().add(code as usize).cast::<u8>();
            let be=cfg!(target_endian="big");
            let left=get(entry.add(if be{0}else{3}))as u16;
            if x>left {return 0;}
            let margin=get(entry.add(if be{1}else{2}))as u16;
            // x <= 255 et width <= 32 767. Une droite > 320 donne une
            // différence modulaire supérieure à toute marge sur un octet.
            if 320u16.wrapping_sub(x+width)>margin {return 0;}
            get(entry.add(if be{2}else{0}).cast::<u16>())as u32
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture() {
        let mut direct=[true;256];
        for j in 0..256 {direct[j]=((j+if j&1==0 {50}else{76})&255)>=127;}
        let map=EdgeMap::ordered([[20,30],[54,65]],[2;256],direct).unwrap();
        let mut ids=[255u8;128];
        for i in 0..127 {ids[i]=(i%2)as u8;}
        let words=[(20,255,513),(54,255,2)];
        let w=Witness::new(&map,[50,76],127,ids,words).unwrap();
        let a=Angular::new(&map,[50,76],127,ids,words).unwrap();
        assert_eq!(a.words(),w.words());
        for j in 0..=256 {
            for x in [0,20,21,54,55,255,65535] {
                for d in [0,1,2,22,90,130,640,642,65535] {
                    assert_eq!(w.from_capture(j,||(x,d)),a.from_capture(j,||(x,d)));
                }
            }
        }
        assert_eq!(core::mem::size_of::<Angular<24>>(),364);
        assert_eq!(core::mem::size_of::<Routes>(),264);
    }
    #[test]
    fn invalid() {
        let map=EdgeMap::new([[0,10]],[0;256]);
        assert!(Routes::new(&map).is_none());
        assert!(Angular::new(&map,[0,0],1,[255;128],[(0,0,0)]).is_none());
    }
}

/// Table angulaire à déplacements en octets, pour 1 à 64 décisions.
/// Chaque angle pointe sur un mot combinant occultations et niveaux de détail.
/// Le déplacement 255 indique la voie directe. Il ne faut jamais l'ajouter
/// à l'adresse des décisions. Associer à Routes comme Angular.
///
/// ```
/// use ir68_3d::{edges::EdgeMap,angular::{Routes,Offsets}};
/// let mut direct=[true;256];
/// direct[..2].fill(false);
/// let map=EdgeMap::ordered([[54,65],[104,115]],[2;256],direct).unwrap();
/// let route=Routes::new(&map).unwrap();
/// let mut ids=[255;128];
/// ids[..2].copy_from_slice(&[0,1]);
/// let choices=Offsets::new(&map,[0,0],2,ids,[(54,255,1),(54,255,513)]).unwrap();
/// assert_eq!(choices.offsets()[1],4);
/// assert_eq!(route.levels()[2],6);
/// let mask=choices.from_capture(1,||(54,22));
/// assert_eq!(mask&255,1); // Écarter le premier objet.
/// assert_eq!(mask>>8,2);  // Simplifier le second.
/// assert_eq!(choices.from_capture(2,||unreachable!()),0);
/// ```
#[repr(transparent)]
pub struct Offsets<const N:usize>(Angular<N>);
impl<const N:usize> Offsets<N> {
    /// Conserver les indices ordinaires en entrée. La conversion a lieu à la
    /// compilation pour une constante. Le constructeur refuse plus de 64 mots.
    pub const fn new(map:&EdgeMap,shifts:[u8;2],len:u8,indices:[u8;128],
                     entries:[(u8,u8,u16);N])->Option<Self> {
        if N>64 {return None;}
        let Some(mut out)=Angular::new(map,shifts,len,indices,entries) else {return None;};
        let mut sum=(out.check^out.version) as u32;
        let mut i=0;
        while i<256 {
            let code=out.indices[i];
            if code!=255 {
                out.indices[i]=code*4;
                sum+=(2*i+19)as u32*3*code as u32;
            }
            i+=1;
        }
        out.version=0x8502;
        out.check=sum as u16^out.version;
        Some(Self(out))
    }
    /// Déplacements par rapport au premier mot. 255 signifie sans capture.
    pub const fn offsets(&self)->&[u8;256] {&self.0.indices}
    /// Mots de décision pour inspection hors de la boucle de rendu.
    pub const fn words(&self)->&[u32;N] {&self.0.words}
    /// Lire un rectangle opaque déjà validé (x, largeur doublée).
    /// Une décision nulle conserve les objets au niveau haut.
    #[inline(always)]
    pub fn from_capture(&self,j:u32,read:impl FnOnce()->(u16,u16))->u32 {
        use core::ptr::read_volatile as get;
        if j>255 {return 0;}
        let code=unsafe {get(self.0.indices.as_ptr().add(j as usize))};
        if code==255 {return 0;}
        let (x,doubled)=read();
        let width=doubled>>1;
        if doubled==0 || doubled&1!=0 {return 0;}
        // Le déplacement construit vaut 4*i pour i < N.
        // Les limites occupent les deux octets de poids fort. Le masque
        // occupe le demi-mot de poids faible, aligné comme le mot initial.
        unsafe {
            let entry=self.0.words.as_ptr().cast::<u8>().add(code as usize);
            let be=cfg!(target_endian="big");
            let left=get(entry.add(if be{0}else{3}))as u16;
            if x>left {return 0;}
            let margin=get(entry.add(if be{1}else{2}))as u16;
            // x <= 255 et width <= 32 767. Une droite > 320 donne une
            // différence modulaire supérieure à toute marge sur un octet.
            if 320u16.wrapping_sub(x+width)>margin {return 0;}
            get(entry.add(if be{2}else{0}).cast::<u16>())as u32
        }
    }
}

#[cfg(test)]
mod offset_tests {
    use super::*;
    #[test]
    fn extremes() {
        let mut direct=[true;256];
        let mut ids=[255;128];
        for i in 0..64 {direct[i]=false;ids[i]=i as u8;}
        let map=EdgeMap::ordered([[54,65]],[0;256],direct).unwrap();
        let words=[(54,255,1);64];
        let o=Offsets::new(&map,[0,0],64,ids,words).unwrap();
        let a=Angular::new(&map,[0,0],64,ids,words).unwrap();
        assert_eq!(o.offsets()[63],252);
        assert_eq!(o.offsets()[64],255);
        assert_eq!(o.from_capture(63,||(54,22)),1);
        assert_eq!(o.from_capture(64,||unreachable!()),0);
        assert_eq!(o.from_capture(u32::MAX,||unreachable!()),0);
        for j in 0..256 {
            for x in [0,54,55,255,65535] {
                for w in [0,1,20,22,532,534,640,65534,65535] {
                    assert_eq!(a.from_capture(j,||(x,w)),o.from_capture(j,||(x,w)));
                }
            }
        }
        assert_eq!(core::mem::size_of::<Offsets<24>>(),364);
        ids[64]=64;
        direct[64]=false;
        let map=EdgeMap::ordered([[54,65]],[0;256],direct).unwrap();
        assert!(Angular::new(&map,[0,0],65,ids,[(54,255,1);65]).is_some());
        assert!(Offsets::new(&map,[0,0],65,ids,[(54,255,1);65]).is_none());
    }
}

/// Déplacements relatifs au symbole IR68_WITNESS, en section .ir68.witness.
/// Les douze octets d'en-tête sont inclus dans chaque déplacement valide.
/// Pour 62 à 64 mots choisir [Offsets]. Au-delà, utiliser [Angular].
///
/// ```
/// use ir68_3d::{edges::EdgeMap, angular::{Routes,Relative}};
/// let mut direct=[true;256];
/// direct[..2].fill(false);
/// let map=EdgeMap::ordered([[54,65],[104,115]],[2;256],direct).unwrap();
/// let route=Routes::new(&map).unwrap();
/// let mut ids=[255;128];
/// ids[..2].copy_from_slice(&[0,1]);
/// let choices=Relative::new(&map,[0,0],2,ids,[(54,255,1),(54,255,513)]).unwrap();
/// assert_eq!(&choices.offsets()[..3],&[12,16,255]);
/// assert_eq!(route.levels()[2],6);
/// let mask=choices.from_capture(1,||(54,22));
/// assert_eq!(mask&255,1);
/// assert_eq!(mask>>8,2);
/// assert_eq!(choices.from_capture(2,||unreachable!()),0);
/// ```
#[repr(C)]
pub struct Relative<const N:usize> {
    version:u16,count:u16,shifts:[u8;2],len:u8,objects:u8,check:u16,reserved:u16,
    words:[u32;N],indices:[u8;256],
}
impl<const N:usize> Relative<N> {
    /// Même calibration que [Offsets::new], avec au plus 61 entrées.
    pub const fn new(map:&EdgeMap,shifts:[u8;2],len:u8,indices:[u8;128],
                     entries:[(u8,u8,u16);N])->Option<Self> {
        if N>61 {return None;}
        let Some(Offsets(mut out))=Offsets::new(map,shifts,len,indices,entries) else {return None;};
        let mut sum=(out.check^out.version) as u32;
        let mut i=0;
        while i<256 {
            if out.indices[i]!=255 {
                out.indices[i]+=12;
                sum+=(2*i+19)as u32*12;
            }
            i+=1;
        }
        Some(Self{version:0x8602,count:N as u16,shifts,len,objects:out.objects,
            check:sum as u16^0x8602,reserved:0,words:out.words,indices:out.indices})
    }
    /// Déplacements par rapport à la table. 255 signifie sans capture.
    pub const fn offsets(&self)->&[u8;256] {&self.indices}
    /// Mots de décision pour inspection hors de la boucle de rendu.
    pub const fn words(&self)->&[u32;N] {&self.words}
    /// Lire un rectangle opaque déjà validé (x, largeur doublée).
    /// Une décision nulle conserve les objets au niveau haut.
    #[inline(always)]
    pub fn from_capture(&self,j:u32,read:impl FnOnce()->(u16,u16))->u32 {
        use core::ptr::read_volatile as get;
        if j>255 {return 0;}
        let code=unsafe {get(self.indices.as_ptr().add(j as usize))};
        if code==255 {return 0;}
        let (x,doubled)=read();
        let width=doubled>>1;
        if doubled==0 || doubled&1!=0 {return 0;}
        // Le déplacement construit vaut 12+4*i pour i < N. Le format C
        // place words à l'octet 12, sans remplissage dans l'en-tête.
        // Les limites occupent les deux octets de poids fort. Le masque
        // occupe le demi-mot de poids faible, aligné comme le mot initial.
        unsafe {
            let entry=(self as *const Self).cast::<u8>().add(code as usize);
            let be=cfg!(target_endian="big");
            let left=get(entry.add(if be{0}else{3}))as u16;
            if x>left {return 0;}
            let margin=get(entry.add(if be{1}else{2}))as u16;
            // x <= 255 et width <= 32 767. Une droite > 320 donne une
            // différence modulaire supérieure à toute marge sur un octet.
            if 320u16.wrapping_sub(x+width)>margin {return 0;}
            get(entry.add(if be{2}else{0}).cast::<u16>())as u32
        }
    }
}
#[cfg(test)]
mod relative_tests {
    use super::*;
    #[test]
    fn extremes() {
        let mut direct=[true;256];
        let mut ids=[255;128];
        for i in 0..61 {direct[i]=false;ids[i]=i as u8;}
        let map=EdgeMap::ordered([[54,65]],[0;256],direct).unwrap();
        let words=[(54,255,1);61];
        let o=Relative::new(&map,[0,0],61,ids,words).unwrap();
        let a=Offsets::new(&map,[0,0],61,ids,words).unwrap();
        assert_eq!(o.words().as_ptr() as usize-(&o as *const _ as usize),12);
        assert_eq!(o.offsets()[60],252);
        assert_eq!(o.offsets()[61],255);
        assert_eq!(o.from_capture(60,||(54,22)),1);
        assert_eq!(o.from_capture(61,||unreachable!()),0);
        assert_eq!(o.from_capture(u32::MAX,||unreachable!()),0);
        for j in 0..256 {
            for x in [0,54,55,255,65535] {
                for w in [0,1,20,22,532,534,640,65534,65535] {
                    assert_eq!(a.from_capture(j,||(x,w)),o.from_capture(j,||(x,w)));
                }
            }
        }
        assert_eq!(core::mem::size_of::<Relative<24>>(),364);
        ids[61]=61;
        direct[61]=false;
        let map=EdgeMap::ordered([[54,65]],[0;256],direct).unwrap();
        assert!(Offsets::new(&map,[0,0],62,ids,[(54,255,1);62]).is_some());
        assert!(Relative::new(&map,[0,0],62,ids,[(54,255,1);62]).is_none());
    }
}

/// Routage dont le nombre d'objets est vérifié à la construction.
/// Chaque code tient dans les N+1 bits faibles. Ainsi, tester la borne
/// 2^N revient à consulter le bit de voie directe.
///
/// ```
/// use ir68_3d::{edges::EdgeMap,angular::FixedRoutes,depth::Draw};
/// let map=EdgeMap::ordered([[54,65],[104,115]],[2;256],[true;256]).unwrap();
/// let routes=FixedRoutes::<2>::new(&map).unwrap();
/// let (bits,possible)=routes.read(0);
/// assert_eq!((bits,possible),(6,false));
/// assert_eq!(routes.route(0).unwrap().reduced,2);
/// assert_eq!(routes.draw(513,0),Some(Draw::Hidden));
/// assert_eq!(routes.draw(513,1),Some(Draw::Equivalent));
/// assert_eq!(routes.draw(257,0),None);
/// ```
#[repr(transparent)]
pub struct FixedRoutes<const N:usize>(Routes);
impl<const N:usize> FixedRoutes<N> {
    /// N compte les objets arrière, entre un et sept inclus.
    pub const fn new(map:&EdgeMap)->Option<Self> {
        if N==0 || N>7 {return None;}
        let Some(routes)=Routes::new(map) else {return None;};
        if routes.objects as usize!=N {return None;}
        Some(Self(routes))
    }
    /// Accès pour l'inspection et la liaison. Même disposition que Routes.
    #[inline(always)]
    pub const fn levels(&self)->&[u8;256] {&self.0.levels}
    /// Lire un angle déjà validé en ROM. Renvoie le code brut et le booléen
    /// de capture possible. Vérifier également la profondeur avec Range.
    #[inline(always)]
    pub fn read(&self,angle:u8)->(u32,bool) {
        // Un octet indexe exactement les 256 entrées de la table.
        let bits=unsafe {core::ptr::read_volatile(self.0.levels.as_ptr().add(angle as usize))};
        (bits as u32,(bits as usize)<(1<<N))
    }
    /// Décision angulaire pour [crate::range_index::Range::path].
    /// Un angle supérieur à 255 ne doit pas être tronqué.
    pub const fn route(&self,angle:u32)->Option<crate::edges::Route> {
        if angle>255 {return None;}
        let bits=self.0.levels[angle as usize];
        let bound=1u8<<N;
        Some(crate::edges::Route{direct:bits>=bound,reduced:bits&(bound-1)})
    }
    /// Décoder le masque arrière renvoyé par [Relative::from_capture].
    /// Sur la voie directe, passer `(route.reduced as u32)<<8`.
    /// Rejette l'objet hors limites, les bits inconnus et la double décision.
    pub const fn draw(&self,mask:u32,object:usize)->Option<crate::depth::Draw> {
        use crate::depth::Draw;
        let allowed=(1u32<<N)-1;
        if object>=N || mask&!(allowed|allowed<<8)!=0 || mask&(mask>>8)!=0 {return None;}
        Some(if mask&(1<<object)!=0 {Draw::Hidden}
             else if mask&(256<<object)!=0 {Draw::Equivalent}
             else {Draw::High})
    }
}
#[cfg(test)]
mod fixed_routes_tests {
    use super::*;
    use crate::depth::Draw;
    #[test]
    fn all_angles() {
        let map=EdgeMap::ordered([[1,2],[4,5],[6,7],[8,9],[11,12]],
          core::array::from_fn(|i|(i%32) as u8),
          core::array::from_fn(|i|i&32!=0)).unwrap();
        assert!(FixedRoutes::<4>::new(&map).is_none());
        assert!(FixedRoutes::<8>::new(&map).is_none());
        assert!(FixedRoutes::<0>::new(&map).is_none());
        let r=FixedRoutes::<5>::new(&map).unwrap();
        assert_eq!(core::mem::size_of_val(&r),264);
        for j in 0..256 {
            let (bits,maybe)=r.read(j as u8);
            assert_eq!(bits,j&63);
            assert_eq!(r.route(j),map.route(j));
            assert_eq!(maybe,!map.route(j).unwrap().direct);
        }
        assert!(r.route(256).is_none());
        assert!(r.route(u32::MAX).is_none());
        assert!(r.draw(0,5).is_none());
        assert!(r.draw(0,usize::MAX).is_none());
        assert!(r.draw(65536,0).is_none());
        for v in 0..65536u32 {
            for i in 0..5 {
                let actual=r.draw(v,i);
                let hide=v%256;
                let low=v/256;
                let expected=if hide>=32||low>=32||hide&low!=0 {None}
                    else if hide&(1<<i)!=0 {Some(Draw::Hidden)}
                    else if low&(1<<i)!=0 {Some(Draw::Equivalent)}
                    else {Some(Draw::High)};
                assert_eq!(actual,expected);
            }
        }
    }
}

/// Appliquer le mode du pilote à un code angulaire déjà vérifié.
/// Sur la voie directe, 5 conserve les niveaux et 6 impose le dessin haut.
/// Un autre mode invalide la pose avant toute écriture dans la file.
///
/// ```
/// use ir68_3d::angular::direct_levels;
/// assert_eq!(direct_levels(5,36),Some(36));
/// assert_eq!(direct_levels(6,36),Some(0));
/// assert_eq!(direct_levels(7,36),None);
/// ```
#[inline(always)]
pub const fn direct_levels(mode:u32,mut code:u8)->Option<u8> {
    if mode!=5 {
        if mode!=6 {return None;}
        code=0;
    }
    Some(code)
}
#[cfg(test)]
mod level_tests {
    #[test]
    fn direct_modes() {
        for code in 0..=255 {
            for mode in [0,1,4,5,6,7,255,261,65541,0x80000006,u32::MAX] {
                assert_eq!(super::direct_levels(mode,code),
                    match mode {5=>Some(code),6=>Some(0),_=>None});
            }
        }
    }
}
