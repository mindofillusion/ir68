//! Rotation d'une paire de points symétriques avec un exposant commun.
//!
//! Les lignes de la matrice Q15 décrivent les contributions respectives
//! de X, Y et Z. Le deuxième point est le miroir sur l'axe X. Les deux
//! résultats partagent les mêmes produits et restent sur 32 bits.
//!
//! ```
//! use ir68_3d::mirror::Scale;
//! let m = [[32767,0,0],[0,32767,0],[0,0,32767]];
//! let pair = Scale::new(10).unwrap().rotate([1,-1,3], m);
//! assert_eq!(pair, [[1023,-1024,3071],[-1023,-1024,3071]]);
//! ```
use crate::{Matrix,Wide,visibility::product};

/// Format de spécialisation. Version, exposant maximal, nombre de bits
/// fractionnaires du point et de la matrice.
pub const PROFILE:[u16;4]=[1,23,8,15];

/// Préparer une seule fois le décalage d'un modèle.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Scale(u8);

impl Scale {
    /// Entre zéro et 23 inclus. Au-delà, le format demanderait un
    /// décalage à gauche et une convention de débordement supplémentaire.
    pub const fn new(exponent:u16)->Option<Self> {
        if exponent>23 { None } else { Some(Self(23-exponent as u8)) }
    }

    /// Convertir les coordonnées compactes en Q8, sans changer l'échelle.
    #[inline(always)]
    pub fn rotate(self, point:[i8;3], matrix:Matrix)->[Wide;2] {
        self.rotate_q8(point.map(|v|(v as i16)<<8),matrix)
    }

    /// Variante pour un point déjà exprimé en Q8. La somme intermédiaire
    /// est circulaire sur 32 bits. La projection miroir soustrait deux
    /// fois le produit X arrondi, après décalage de la somme.
    #[inline(always)]
    pub fn rotate_q8(self,[x,y,z]:[i16;3],m:Matrix)->[Wide;2] {
        let mut out=[[0;3];2];
        macro_rules! axis {
            ($j:literal) => {{
                let dx=product(m[0][$j],x);
                let full=dx.wrapping_add(product(m[1][$j],y)).wrapping_add(product(m[2][$j],z));
                let a=full>>self.0;
                out[0][$j]=a;
                out[1][$j]=a.wrapping_sub((dx>>self.0).wrapping_mul(2));
            }}
        }
        axis!(0);
        axis!(1);
        axis!(2);
        out
    }

    /// Appliquer la même translation aux deux résultats, avant leur
    /// projection individuelle par [wide](crate::perspective::wide).
    #[inline(always)]
    pub fn translated(self, point:[i8;3], matrix:Matrix, center:Wide)->[Wide;2] {
        self.rotate(point,matrix).map(|p|core::array::from_fn(|i|p[i].wrapping_add(center[i])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_domain(){
        let m=[[32767,0,-1],[0,32765,116],[25,-116,32765]];
        let s=Scale::new(0).unwrap();
        for x in -128..=127 {
            let p=[x,13,-1];
            assert_eq!(s.rotate(p,m),crate::visibility::pair(p,m).map(|a|a.map(i32::from)));
        }
        assert!(Scale::new(24).is_none());
        assert!(Scale::new(u16::MAX).is_none());
    }
    #[test]
    fn limits(){
        let m=[[i16::MIN;3];3];
        let s=Scale::new(23).unwrap();
        let a=s.rotate([-128;3],m);
        assert_eq!(a,[[-1073741824;3],[1073741824;3]]);
        assert_eq!(s.translated([0,1,-1],m,[3,4,5]),[[3,4,5];2]);
        for e in 0..=23 {
            let a=Scale::new(e).unwrap().rotate([0,-1,100],m);
            assert_eq!(a[0],a[1]);
        }
    }
}
