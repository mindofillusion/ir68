//! Caméra à coordonnées locales en virgule fixe et profondeur par tranche.
//!
//! ```
//! use ir68_3d::camera::local;
//! // À Z = 1024, le coefficient est plafonné à 32767.
//! assert_eq!(local::<3,1024,1023>(256, -128, 0), Ok([7, -4]));
//! ```
use crate::projection::{project, Point, Reject};
/// X et Y sont signés avec F bits fractionnaires. La profondeur est un
/// code local non signé. Seuls les bits de MASK sont conservés. BASE
/// définit la tranche et ne doit partager aucun bit avec MASK.
/// Les bits supérieurs du code peuvent ainsi transporter des attributs.
/// Ne pas y passer une profondeur absolue sans avoir choisi la tranche.
#[inline(always)]
pub fn local<const F:u32, const BASE:u16, const MASK:u16>(x:i16,y:i16,code:u16)
    -> Result<Point,Reject> {
    const { assert!(F < 16 && BASE & MASK == 0 && BASE | MASK <= 32767); }
    project([x >> F, y >> F, (BASE | (code & MASK)) as i16])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn depths() {
        for z in 0..=u16::MAX {
            assert_eq!(local::<3,512,511>(-32768,32767,z),
                       project([-4096,4095,512+(z&511)as i16]));
        }
    }
    #[test]
    fn preserve_rejection() {
        assert_eq!(local::<1,512,511>(32767,0,0),Err(Reject::Range));
        assert_eq!(local::<3,0,511>(0,0,63),Err(Reject::Near));
    }
}
