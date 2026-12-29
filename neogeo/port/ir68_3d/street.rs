//! Routes et volumes opaques dans le repère de [crate::city].
//!
//! Construire les faces une fois lors de la compilation. Pour chaque vue,
//! conserver la face frontale et choisir le côté tourné vers la caméra.
//! Le toit est visible depuis une caméra située au-dessus du bâtiment
//! (Y inférieur à celui du toit). Cette API suppose un regard vers +Z
//! et un bâtiment entièrement devant la caméra. Découper au préalable
//! les volumes qui traversent le plan proche.
//!
//! ```
//! use ir68_3d::{city::{Eye16,Strip},street::{Block,Side,road}};
//! const B:Block=Block{x:[6,32],y:[8,26],z:[69,91]};
//! let eye=Eye16{x:0,y:0,z:0};
//! assert_eq!(B.visible(eye),Some(Side::Left));
//! let [roof,side,front]=B.shell(Side::Left,[5,5,4]);
//! assert_eq!(front,Strip::face(6,32,8,26,69,4));
//! let mut buf=[0;4000];
//! for s in [road(26,[-8,-6,68],[16,17,192],4),roof,side,front] {
//!     s.draw16(eye,&mut buf).unwrap();
//! }
//! ```
use crate::city::{Eye16,Strip,Edge};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Side{Left,Right}

/// Intervalles inclusifs ordonnés. Z va du premier plan au fond.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Block{pub x:[i16;2],pub y:[i16;2],pub z:[i16;2]}
impl Block{
    /// La face latérale s'efface quand l'œil est entre les deux bords.
    /// Les coordonnées de la caméra sont en seizièmes d'unité.
    pub const fn visible(self,eye:Eye16)->Option<Side>{
        if eye.x<(self.x[0]as i32)*16{Some(Side::Left)}
        else if eye.x>(self.x[1]as i32)*16{Some(Side::Right)}else{None}
    }
    /// Renvoie le toit, le côté demandé puis la façade, dans cet ordre.
    /// Les trois encres suivent le même ordre. Les intervalles inversés et
    /// les encres hors plage provoquent une erreur en évaluation constante.
    pub const fn shell(self,side:Side,inks:[u16;3])->[Strip;3]{
        let Self{x:[l,r],y:[t,b],z:[n,f]}=self;
        assert!(l<=r && t<=b && n<=f);
        let [a,c,d]=inks;
        assert!(a<=14 && c<=14 && d<=14);
        let x=match side{Side::Left=>l,Side::Right=>r};
        [Strip::floor(l,r,t,n,f,a),Strip::side(x,t,b,n,f,c),Strip::face(l,r,t,b,n,d)]
    }
}

/// Deux sections [gauche, droite, profondeur] à la même hauteur.
/// Les largeurs peuvent différer et les axes peuvent être décalés.
/// Si la projection se réduit à une ligne, la première section prime.
/// Les bornes inversées et les encres hors plage sont refusées.
pub const fn road(y:i16,a:[i16;3],b:[i16;3],ink:u16)->Strip{
    assert!(a[0]<=a[1] && b[0]<=b[1] && ink<=14);
    Strip{a:Edge{axis:y,lo:a[0],hi:a[1],z:a[2]},
          b:Edge{axis:y,lo:b[0],hi:b[1],z:b[2]},ink,vertical:0}
}

#[cfg(test)]
mod tests{
    use super::*;
    const B:Block=Block{x:[-4,9],y:[2,12],z:[64,92]};
    #[test]fn sides(){
        for(x,s)in [(-65,Some(Side::Left)),(-64,None),(144,None),(145,Some(Side::Right))]{
            assert_eq!(B.visible(Eye16{x,y:0,z:0}),s);
        }
        let [roof,right,front]=B.shell(Side::Right,[7,4,8]);
        assert_eq!(roof,Strip::floor(-4,9,2,64,92,7));
        assert_eq!(right,Strip::side(9,2,12,64,92,4));
        assert_eq!(front,Strip::face(-4,9,2,12,64,8));
    }
    #[test]fn straight(){
        assert_eq!(road(3,[1,5,92],[1,5,64],6),Strip::floor(1,5,3,92,64,6));
    }
    #[test]#[should_panic]fn reversed(){let _=road(1,[2,1,80],[0,1,98],4);}
    #[test]#[should_panic]fn ink(){let _=B.shell(Side::Left,[0,15,0]);}
}
