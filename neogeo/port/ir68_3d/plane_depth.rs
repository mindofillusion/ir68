//! Projection de plusieurs sommets à la même profondeur caméra.
//!
//! Conserver une instance par profondeur exacte. Changer de plan dès que
//! la transformation modifie Z. Aucune allocation et aucun état global.
//!
//! ```
//! use ir68_3d::{plane_depth::PlaneDepth, perspective::wide};
//! let z = 1 << 21;
//! let plane = PlaneDepth::new(z).unwrap();
//! for [x,y] in [[1 << 20, -7], [z, 0], [-z, 5], [0, i32::MIN]] {
//!     assert_eq!(Ok(plane.project([x,y])), wide([x,y,z]));
//! }
//! ```
use crate::projection::{Point,Reject,INVERSE};
use crate::perspective::wide;

/// Facteur et décalages précalculés pour un plan parallèle à l'écran.
/// Les coordonnées hors du cône centré restent projetables via [wide].
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(C)]
pub struct PlaneDepth {
    z:i32,
    factor:i16,
    before:u8,
    after:u8,
}

impl PlaneDepth {
    /// Le plan proche est inclus. Découper les arêtes qui le traversent.
    #[inline]
    pub fn new(z:i32) -> Result<Self,Reject> {
        if z < 64 { return Err(Reject::Near); }
        let before = 17u32.saturating_sub((z as u32).leading_zeros());
        let d = (z as u32) >> before;
        let scale = match d {
            0..=1023 => 0,
            1024..=4095 => 2,
            4096..=16383 => 4,
            _ => 6,
        };
        Ok(Self { z, factor: INVERSE[(d >> scale) as usize],
                  before: before as u8, after: (15+scale) as u8 })
    }

    /// Profondeur caméra d'origine, avant toute réduction.
    pub const fn depth(&self) -> i32 { self.z }

    /// Indique si les deux axes peuvent réutiliser le facteur commun.
    /// Ce test ne détermine ni la visibilité ni la priorité de l'objet.
    #[inline]
    pub fn shares_factor(&self,[x,y]:[i32;2]) -> bool {
        -self.z < x && x <= self.z && -self.z < y && y <= self.z
    }

    /// Projette un point du plan. Hors cône, les règles d'arrondi dépendent
    /// de l'axe réduit en premier. Le calcul général préserve ces règles.
    #[inline]
    pub fn project(&self, xy:[i32;2]) -> Point {
        if !self.shares_factor(xy) {
            // Le constructeur garantit z >= 64, seule condition de wide.
            return wide([xy[0],xy[1],self.z]).expect("profondeur validée");
        }
        // Dans le cône, le décalage initial donne toujours un mot signé.
        // Pour les deux plus petites bandes, |axe| <= 4096 avant produit.
        xy.map(|v| (crate::visibility::product((v >> self.before) as i16,self.factor)
                  >> self.after) as i16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan_proche_et_taille() {
        assert_eq!(core::mem::size_of::<PlaneDepth>(),8);
        for z in [i32::MIN,-1,0,63] {assert_eq!(PlaneDepth::new(z),Err(Reject::Near));}
        let p=PlaneDepth::new(64).unwrap();
        assert_eq!(p.depth(),64);
        assert!(p.shares_factor([64,-63]));
        assert!(!p.shares_factor([-64,64]));
        assert!(!p.shares_factor([0,65]));
    }
    #[test]
    fn largeurs_et_signes() {
        for k in 6..=31 {
            for delta in -1..=1 {
                let t=(1i64<<k)+delta;
                if !(64..=i32::MAX as i64).contains(&t) {continue;}
                let z=t as i32;
                let p=PlaneDepth::new(z).unwrap();
                let axes=[i32::MIN,-z,-z+1,-32769,-32768,-1,0,1,32767,32768,z-1,z,i32::MAX];
                for x in axes {for y in axes {
                    assert_eq!(Ok(p.project([x,y])),wide([x,y,z]));
                }}
            }
        }
    }
}
