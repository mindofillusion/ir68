//! Décider rapidement quand les bords du panneau ne traversent aucun objet.
//!
//! Chaque bit représente une enveloppe horizontale globale, y compris les
//! deux niveaux de détail. Les coordonnées sont des intervalles semi-ouverts.
//! Si l'un des bords coupe une enveloppe, consulter les secteurs angulaires.
//!
//! ```
//! use ir68_3d::edges::EdgeMap;
//! const EDGES: EdgeMap=EdgeMap::new([[20,35],[60,70]],[3;256]);
//! // Premier objet caché, second dessiné avec son niveau équivalent.
//! assert_eq!(EDGES.classify(20,35,17),Some(1 | (2<<8)));
//! // Limite à l'intérieur du premier objet, décision fine requise.
//! assert_eq!(EDGES.classify(21,35,17),None);
//! ```
//!
//! Seuls les appels de dessin sont concernés. Un masque de détail certifie
//! l'identité des deux images pour cet angle indépendamment du panneau.
//! Le modèle, la pose, le cadrage et la palette restent à vérifier.
/// Décision de la voie directe et niveaux des objets arrière.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Route {
    /// Le premier plan accepte la voie directe et son niveau simplifié.
    pub direct:bool,
    /// Un bit par objet arrière dont les deux tracés sont équivalents.
    pub reduced:u8,
}

#[repr(C)]
pub struct EdgeMap {
    version:u16, count:u16, width:u16, check:u16,
    edges:[u8;322], levels:[u8;256],
}
impl EdgeMap {
    /// De un à sept objets. Pour chaque angle global, donner les bits
    /// des objets simplifiables même en l'absence de recouvrement.
    /// Placer une seule statique IR68_EDGES dans `.ir68.edges`.
    pub const fn new<const N:usize>(spans:[[u16;2];N],levels:[u8;256])->Self {
        assert!(N>0 && N<=7);
        let mut edges=[0u8;322];
        let mut x=0usize;
        let mut sum=N as u32;
        while x<=320 {
            let mut k=0;
            while k<N {
                let [a,b]=spans[k];
                assert!(a<b && b<=320);
                if x>=b as usize {edges[x]|=1<<k;}
                else if x>a as usize {edges[x]|=128;}
                k+=1;
            }
            sum+=(x+1)as u32*edges[x]as u32;
            x+=1;
        }
        let mut i=0;
        while i<256 {
            assert!(levels[i]<(1<<N));
            sum+=(323+i)as u32*levels[i]as u32;
            i+=1;
        }
        Self{version:0x7601,count:N as u16,width:320,check:sum as u16,edges,levels}
    }
    /// Profil compact pour 1 à 7 objets, triés de gauche à droite, sans
    /// chevauchement. Chaque enveloppe fait au plus 16 pixels de large.
    /// Une entrée vraie de `direct` certifie aussi que le premier plan
    /// accepte le niveau réduit sans changer l'image à cet angle.
    /// Si les enveloppes ne conviennent pas, essayer [Self::new] pour le
    /// cas général et traiter le routage séparément.
    ///
    /// ```
    /// use ir68_3d::edges::EdgeMap;
    /// const M: EdgeMap=EdgeMap::ordered([[2,8],[8,24]], [1;256], [true;256]).unwrap();
    /// let route=M.route(10).unwrap();
    /// assert!(route.direct);
    /// assert_eq!(route.reduced,1);
    /// assert_eq!(M.classify(8,24,10),Some(2|256));
    /// ```
    pub const fn ordered<const N:usize>(spans:[[u16;2];N],levels:[u8;256],direct:[bool;256])->Option<Self> {
        if N==0 || N>7 {return None;}
        let mut i=0;
        let mut previous=0;
        while i<N {
            let [a,b]=spans[i];
            if a<previous || b<=a || b>320 || b-a>16 {return None;}
            previous=b;
            i+=1;
        }
        let mut j=0;
        while j<256 {
            if levels[j]>=(1<<N) {return None;}
            j+=1;
        }
        let mut map=Self::new(spans,levels);
        map.version=0x7701;
        i=0;
        while i<N {
            let [a,b]=spans[i];
            let mut x=a+1;
            while x<b {
                map.edges[x as usize]=128|(i as u8)<<4|(x-a) as u8;
                x+=1;
            }
            i+=1;
        }
        let mut sum=N as u32;
        i=0;
        while i<322 {
            sum+=(i+1)as u32*map.edges[i]as u32;
            i+=1;
        }
        i=0;
        while i<256 {
            if direct[i] {map.levels[i]|=1<<N;}
            sum+=(323+i)as u32*map.levels[i]as u32;
            i+=1;
        }
        map.check=(sum as u16)^map.version;
        Some(map)
    }

    /// Lire le routage d'une pose préalablement validée. Un profil de
    /// génération antérieure ne contient aucune autorisation de voie directe.
    pub const fn route(&self,angle:u32)->Option<Route> {
        if self.version!=0x7701 || angle>255 {return None;}
        let raw=self.levels[angle as usize];
        let flag=1u8<<self.count;
        Some(Route{direct:raw&flag!=0,reduced:raw&(flag-1)})
    }

    /// Résoudre au plus un objet coupé par le panneau. Le rappel effectue
    /// le test précis du seul objet indiqué, avec les paramètres de la pose
    /// courante. Deux bords intérieurs ou une entrée invalide donnent None.
    /// Pour le premier cas, reprendre la décision complète par objet.
    ///
    /// ```
    /// use ir68_3d::{edges::EdgeMap,depth::Draw};
    /// let m=EdgeMap::ordered([[2,8],[12,20]], [0;256], [false;256]).unwrap();
    /// let f=m.resolve(3,20,0,|slot| {
    ///     assert_eq!(slot,0);
    ///     Draw::Equivalent
    /// });
    /// assert_eq!(f,Some(2 | 256));
    /// assert_eq!(m.resolve(3,18,0,|_| unreachable!()),None);
    /// ```
    pub fn resolve<F:FnOnce(usize)->crate::depth::Draw>(&self,left:u32,right:u32,angle:u32,one:F)->Option<u32> {
        use crate::depth::Draw;
        if left>=right || right>320 || angle>255 {return None;}
        let a=self.edges[left as usize];
        let b=self.edges[right as usize];
        if (a|b)&128==0 {return self.classify(left,right,angle);}
        if (a&b)&128!=0 {return None;}
        let mut low=self.route(angle)?.reduced;
        let key=if b&128!=0 {b} else {a};
        let k=((key>>4)&7)as usize;
        let bit=1u8<<k;
        let mut hidden=if b&128!=0 {(bit-1)^a} else {(bit*2-1)^b};
        match one(k) {
            Draw::Hidden=>hidden|=bit,
            Draw::Equivalent=>low|=bit,
            Draw::High=>{},
        }
        Some(hidden as u32|(((low&!hidden)as u32)<<8))
    }
    /// Renvoie le masque d'occultation en bits 0 à 6 et les choix de
    /// détail en bits 8 à 14. Traiter None par le chemin complet, ou
    /// écarter la pose si ses coordonnées sont invalides.
    pub fn classify(&self,left:u32,right:u32,angle:u32)->Option<u32> {
        if left>=right || right>320 || angle>255 {return None;}
        let a=self.edges[left as usize];
        let b=self.edges[right as usize];
        if (a|b)&128!=0 {return None;}
        let mask=a^b;
        Some(mask as u32|(((self.levels[angle as usize]&((1u8<<self.count)-1)&!mask)as u32)<<8))
    }
    /// Table des fins d'objets de 0 à 320 suivie d'un octet d'alignement.
    /// Le bit 7 signale un bord intérieur à au moins un objet.
    /// Dans le profil ordonné, les bits 4 à 6 donnent son indice et les
    /// quatre bits bas la distance au bord gauche de son enveloppe.
    pub const fn edges(&self)->&[u8;322] {&self.edges}
    /// Octets bruts des niveaux. En mode ordonné, le bit qui suit les
    /// objets autorise la voie directe. Le décoder avec [Self::route].
    pub const fn levels(&self)->&[u8;256] {&self.levels}
}

/// Positions en X et Y pour un plan étalonné. Le bit 0 de l'angle choisit
/// la colonne et le bit 1 choisit la ligne. Les coordonnées sont signées.
/// Les autres paramètres du modèle sont à figer par l'appelant.
///
/// ```
/// use ir68_3d::edges::Plane;
/// const P:Plane=Plane::new(1050,[350,-350],[131,-132]);
/// assert_eq!(P.xy(3), Some(Plane::pack(-350,-132)));
/// assert_eq!(P.xy(256), None);
/// ```
#[derive(Clone,Copy)]
pub struct Plane { pub z:u32,xy:[u32;4] }
impl Plane {
    /// X en mot haut et Y en mot bas, en complément à deux.
    pub const fn pack(x:i16,y:i16)->u32 { ((x as u16 as u32)<<16)|y as u16 as u32 }
    /// Construire les quatre positions une seule fois.
    pub const fn new(z:u32,x:[i16;2],y:[i16;2])->Self {
        assert!(z>0);
        Self{z,xy:[Self::pack(x[0],y[0]),Self::pack(x[1],y[0]),
                   Self::pack(x[0],y[1]),Self::pack(x[1],y[1])]}
    }
    /// Coordonnées attendues pour l'angle donné.
    pub const fn xy(self,angle:u32)->Option<u32> {
        if angle>255 {None} else {Some(self.xy[(angle&3)as usize])}
    }
    /// Accès direct aux quatre mots longs en lecture seule.
    pub const fn positions(&self)->&[u32;4] {&self.xy}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_exact() {
        let spans=[[0,1],[9,17],[12,18],[18,30],[160,180],[240,320],[30,31]];
        let map=EdgeMap::new(spans,[127;256]);
        for a in 0..320 {
            for b in a+1..=320 {
                let mut hidden=0;
                let mut partial=false;
                for (i,[u,v]) in spans.into_iter().enumerate() {
                    let (u,v)=(u as u32,v as u32);
                    partial|=(u<a&&a<v)||(u<b&&b<v);
                    if a<=u&&v<=b {hidden|=1u32<<i;}
                }
                assert_eq!(map.classify(a,b,255),if partial {None} else {Some(hidden|((127^hidden)<<8))});
            }
        }
        assert_eq!(map.classify(0,321,0),None);
        assert_eq!(map.classify(0,320,256),None);
        assert_eq!(map.classify(20,20,0),None);
        assert_eq!(core::mem::size_of::<EdgeMap>(),586);
    }
    #[test] #[should_panic] fn invalid_bits(){EdgeMap::new([[1,2]],[2;256]);}
    #[test] #[should_panic] fn invalid_bounds(){EdgeMap::new([[1,321]],[1;256]);}
    #[test] fn signed() {
        assert_eq!(Plane::pack(-1,-2),0xfffffffe);
        let p=Plane::new(2,[1,-1],[2,-2]);
        assert_eq!(p.xy(255),Some(0xfffffffe));
        assert_eq!(p.xy(254),Some(0x1fffe));
    }
}
#[cfg(test)]
mod ordered_tests {
    use super::*;
    use crate::depth::Draw;
    #[test]
    fn domains() {
        assert!(EdgeMap::ordered([[0,17]],[0;256],[true;256]).is_none());
        assert!(EdgeMap::ordered([[0,8],[7,10]],[0;256],[true;256]).is_none());
        assert!(EdgeMap::ordered([[1,2]],[2;256],[true;256]).is_none());
        assert!(EdgeMap::ordered([[319,321]],[0;256],[true;256]).is_none());
        assert!(EdgeMap::ordered([],[0;256],[true;256]).is_none());
        let general=EdgeMap::new([[0,8],[7,10]],[2;256]);
        assert_eq!(general.route(1),None);
        assert_eq!(general.resolve(0,8,2,|_| unreachable!()),None);
        assert_eq!(general.resolve(0,10,2,|_| unreachable!()),Some(3));
    }
    #[test]
    fn seven_slots() {
        let map=EdgeMap::ordered([[0,1],[1,4],[12,14],[14,15],[17,28],[28,44],[304,320]],[127;256],[true;256]).unwrap();
        assert_eq!(map.route(255),Some(Route{direct:true,reduced:127}));
        assert_eq!(map.route(256),None);
        assert_eq!(map.resolve(305,320,0,|k| {assert_eq!(k,6);Draw::Hidden}),Some(64|(63<<8)));
        assert_eq!(map.resolve(0,319,0,|_|Draw::High),Some(63|(64<<8)));
        assert_eq!(map.resolve(0,320,0,|_|unreachable!()),Some(127));
        assert_eq!(map.resolve(0,321,0,|_|unreachable!()),None);
        assert_eq!(map.resolve(1,1,0,|_|unreachable!()),None);
        assert_eq!(map.resolve(1,2,256,|_|unreachable!()),None);
    }
    #[test]
    fn every_interval() {
        let spans=[[0,16],[16,23],[50,51],[51,55],[304,320]];
        let map=EdgeMap::ordered(spans,[4;256],[true;256]).unwrap();
        let actual=[[1,14],[19,22],[50,51],[52,55],[305,318]];
        let draw=|l:u16,r:u16,k:usize| {
            let [a,b]=actual[k];
            if l<=a && b<=r {Draw::Hidden}
            else if l<=a+1 && b<=r+1 {Draw::Equivalent}
            else {Draw::High}
        };
        for l in 0..320u16 {
            for r in l+1..=320 {
                let mut calls=0;
                let result=map.resolve(l as u32,r as u32,0,|i|{calls+=1;draw(l,r,i)});
                let cuts=[l,r].iter().filter(|&&x|spans.iter().any(|&[a,b]|a<x&&x<b)).count();
                assert_eq!(calls,usize::from(cuts==1));
                if cuts==2 {assert_eq!(result,None);continue;}
                let mut mask=0;
                for k in 0..5 {
                    let [a,b]=spans[k];
                    if l<=a && b<=r {mask|=1<<k;}
                    else if (a<l && l<b)||(a<r && r<b) {
                        match draw(l,r,k) {
                            Draw::Hidden=>mask|=1<<k,
                            Draw::Equivalent=>mask|=256<<k,
                            _=>{},
                        }
                    }
                    if k==2 && (mask&(1<<k))==0 {mask|=256<<k;}
                }
                assert_eq!(result,Some(mask));
            }
        }
    }
}

/// Combiner deux masques obtenus pour les mêmes objets dans deux
/// demi-plans opaques. L'occultation doit être certaine des deux côtés.
/// Une réduction de détail est permise si chaque côté couvre au moins
/// les différences. Les sept bits de poids faible signalent les objets
/// masqués et les bits 8 à 14 les niveaux réduits. Ignorer tout autre bit.
///
/// ```
/// use ir68_3d::edges::intersect;
/// assert_eq!(intersect(1|512,3),1|512);
/// assert_eq!(intersect(1,256),256);
/// assert_eq!(intersect(1,0),0);
/// ```
#[inline(always)]
pub const fn intersect(a:u32,b:u32)->u32 {
    let both=(a|(a<<8))&(b|(b<<8));
    (both&!(both<<8))&0x7f7f
}

impl EdgeMap {
    /// Traiter également les deux bords intérieurs. Si les deux bords
    /// traversent une enveloppe, consulter le rappel sur [gauche,320)
    /// puis sur [0,droite). Le rappel reçoit l'indice de l'objet, puis
    /// les deux bornes de chaque intervalle. Il doit employer la même
    /// pose et les mêmes niveaux de détail pour les deux consultations.
    /// Les enveloppes doivent inclure le tracé des deux niveaux.
    ///
    /// ```
    /// use ir68_3d::{edges::EdgeMap,depth::Draw};
    /// let map=EdgeMap::ordered([[40,56]], [0;256], [false;256]).unwrap();
    /// let visible=map.resolve_all(42,53,0,|_,left,right| {
    ///     if left<=41 && right>=54 { Draw::Hidden }
    ///     else if left<=45 && right>=51 { Draw::Equivalent }
    ///     else { Draw::High }
    /// });
    /// assert_eq!(visible,Some(256));
    /// ```
    pub fn resolve_all<F>(&self,left:u32,right:u32,angle:u32,mut one:F)->Option<u32>
    where F:FnMut(usize,u32,u32)->crate::depth::Draw {
        if left>=right || right>320 || angle>255 {return None;}
        if self.edges[left as usize]&self.edges[right as usize]&128==0 {
            return self.resolve(left,right,angle,|i|one(i,left,right));
        }
        let a=self.resolve(left,320,angle,|i|one(i,left,320))?;
        let b=self.resolve(0,right,angle,|i|one(i,0,right))?;
        Some(intersect(a,b))
    }
}
#[cfg(test)]
mod bilateral {
    use super::*;
    use crate::depth::Draw;
    #[test]
    fn truth_table() {
        for k in 0..7 {
            let bit=1<<k;
            let states=[0,bit<<8,bit];
            for i in 0..3 {
                for j in 0..3 {
                    assert_eq!(intersect(states[i],states[j]),states[i.min(j)]);
                }
            }
        }
    }
    #[test]
    fn compare_all_intervals() {
        let map=EdgeMap::ordered([[0,16],[19,31],[31,42],[304,320]],[0;256],[true;256]).unwrap();
        let spans=[[4,14],[19,27],[33,41],[305,318]];
        let draw=|i:usize,l:u32,r:u32| {
            let [a,b]=spans[i];
            if l<=a && b<=r {Draw::Hidden}
            else if l<=a+2 && b-1<=r {Draw::Equivalent}
            else {Draw::High}
        };
        for l in 0..320 {
            for r in l+1..=320 {
                let mut expected=0;
                for k in 0..4 {
                    expected|=match draw(k,l,r) {
                        Draw::High=>0, Draw::Equivalent=>256<<k, Draw::Hidden=>1<<k,
                    };
                }
                assert_eq!(map.resolve_all(l,r,17,draw),Some(expected));
            }
        }
    }
}

