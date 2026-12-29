//! Calculs bornés pour le 68000, sans allocation.
//!
//! ```
//! use ir68_3d::interval::{Bounds, slope};
//! let p = Bounds::word(3).unwrap();
//! assert_eq!(p.product(p).unwrap().ends(),[-16773120,16777216]);
//! assert_eq!(slope(-256, 2), -85);
//! ```
/// Intervalle fermé. Toute opération qui pourrait déborder refuse la preuve.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Bounds { lo:i32, hi:i32 }
impl Bounds {
    pub const fn new(lo:i32, hi:i32)->Option<Self>{
        if hi<lo { None } else { Some(Self{lo,hi}) }
    }
    pub const fn ends(self)->[i32;2] { [self.lo,self.hi] }
    /// Entrée signée sur 16 bits après décalage arithmétique.
    pub const fn word(n:u32)->Option<Self>{
        if n>15 { None } else { Self::new(-32768>>n,32767>>n) }
    }
    pub const fn fits_word(self)->bool{ self.lo>=-32768 && self.hi<=32767 }
    fn corners(self,b:Self,op:fn(i32,i32)->Option<i32>)->Option<Self>{
        let mut lo=i32::MAX;
        let mut hi=i32::MIN;
        for x in self.ends(){
            for y in b.ends(){
                let v=op(x,y)?;
                lo=lo.min(v); hi=hi.max(v);
            }
        }
        Self::new(lo,hi)
    }
    pub fn product(self,b:Self)->Option<Self>{ self.corners(b,i32::checked_mul) }
    pub fn plus(self,b:Self)->Option<Self>{
        Self::new(self.lo.checked_add(b.lo)?,self.hi.checked_add(b.hi)?)
    }
    /// Division signée tronquée vers zéro. Refuse le zéro même à l'intérieur.
    pub fn quotient(self,b:Self)->Option<Self>{
        if b.lo<=0 && b.hi>=0 {return None;}
        self.corners(b,i32::checked_div)
    }
    pub fn divs(self,b:Self)->bool{
        b.fits_word() && self.quotient(b).is_some_and(Self::fits_word)
    }
}
/// Produit de deux valeurs Q2 converties en entiers, divisé par une
/// profondeur locale de 4096 à 8191. Le résultat tient dans un mot.
#[inline(always)]
pub fn ratio(x:i16,y:i16,code:i16)->i32{
    ((x>>2) as i32 * (y>>2) as i32) / ((code as i32 & 4095) | 4096)
}
/// Pente Q8. Le premier mot contient dx dans son octet haut.
/// Le second code une hauteur impaire de 1 à 127 par ses bits 1 à 6.
#[inline(always)]
pub fn slope(packed:i16,code:i16)->i32{
    ((packed>>8) as i32 * 256) / ((code as i32 & 126) | 1)
}
/// Matrice sans couplage de Y avec X et Z. Test exact, sans tolérance.
pub fn independent_y(m:&crate::Matrix)->bool{
    (m[0][1] | m[1][0] | m[1][2] | m[2][1]) == 0
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn limits(){
        let a=Bounds::word(2).unwrap();
        let p=a.product(a).unwrap();
        assert!(p.divs(Bounds::new(4096,8191).unwrap()));
        assert!(!p.divs(Bounds::new(2048,8191).unwrap()));
        assert!(!p.divs(Bounds::new(-1,1).unwrap()));
        assert!(Bounds::new(i32::MIN,0).unwrap().quotient(Bounds::new(-1,-1).unwrap()).is_none());
        assert_eq!(Bounds::word(16),None);
        assert!(p.product(p).is_none());
        assert!(p.plus(Bounds::new(0,i32::MAX).unwrap()).is_none());
    }
    #[test]fn all_signs(){
        for lo in -5..=5 {for hi in lo..=5 {
            let b=Bounds::new(lo,hi).unwrap();
            let a=Bounds::new(-27,19).unwrap();
            if lo<=0 && hi>=0 {assert!(!a.divs(b));continue;}
            let [l,h]=a.quotient(b).unwrap().ends();
            for x in -27..=19 {for y in lo..=hi { assert!((l..=h).contains(&(x/y))); }}
        }}
    }
    #[test]fn sparse(){
        let m=[[2,0,9],[0,-32768,0],[-13,0,7]];
        assert!(independent_y(&m));
        for (i,j) in [(0,1),(1,0),(1,2),(2,1)]{
            let mut n=m;n[i][j]=-1;
            assert!(!independent_y(&n));
        }
    }
}
