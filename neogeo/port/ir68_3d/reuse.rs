//! Réutiliser un facteur de projection avec invalidation explicite.
//!
//! ```
//! use ir68_3d::reuse::{Planes,Path};
//! let mut cache = Planes::default();
//! assert_eq!(cache.project([0,5,65536]).unwrap().1, Path::Miss);
//! assert_eq!(cache.project([4,8,65536]).unwrap().1, Path::Hit);
//! assert_eq!(cache.project([-65536,0,65536]).unwrap().1, Path::Outside);
//! cache.clear();
//! assert_eq!(cache.project([4,8,65536]).unwrap().1, Path::Miss);
//! ```
use crate::{plane_depth::PlaneDepth,projection::{Point,Reject}};

/// Le point hors cône a utilisé la projection générale.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Path { Hit, Miss, Outside }

/// Dernier plan caméra brut. Utiliser une instance par flux.
/// Une profondeur rejetée laisse intact le dernier plan accepté.
#[derive(Clone,Copy,Default)]
pub struct Planes(Option<PlaneDepth>);
impl Planes {
    /// Oublier le dernier plan au changement de flux.
    pub fn clear(&mut self) { self.0=None; }
    /// Prépare également le plan d'un point hors cône pour son voisin.
    pub fn project(&mut self,[x,y,z]:[i32;3])->Result<(Point,Path),Reject> {
        let (p,path)=match self.0 {
            Some(p) if p.depth()==z => (p,Path::Hit),
            _ => {
                let p=PlaneDepth::new(z)?;
                self.0=Some(p);
                (p,Path::Miss)
            }
        };
        let path=if p.shares_factor([x,y]) {path} else {Path::Outside};
        Ok((p.project([x,y]),path))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalidation() {
        let mut c=Planes::default();
        for (z,path) in [(64,Path::Miss),(64,Path::Hit),(65,Path::Miss),(64,Path::Miss)] {
            assert_eq!(c.project([0,0,z]).unwrap().1,path);
            assert_eq!(c.project([0,0,63]),Err(Reject::Near));
        }
    }
    #[test]
    fn bornes() {
        let mut c=Planes::default();
        for z in [64,16384,65536,i32::MAX] {
            for x in [i32::MIN,-z,-z+1,z,i32::MAX] {
                for y in [i32::MIN,-z,-z+1,z,i32::MAX] {
                    let p=[x,y,z];
                    assert_eq!(c.project(p).map(|t| t.0),crate::perspective::wide(p));
                }
            }
        }
    }
}

/// Paire de sommets symétriques pour chaque entrée Q8 du même modèle.
/// Une seule matrice et un seul exposant pour toute la tranche.
/// L'itérateur permet de consommer les paires sans tableau de sortie.
///
/// ```
/// use ir68_3d::{mirror::Scale,reuse::rotations};
/// let basis = [[32767,0,0],[0,32767,0],[0,0,32767]];
/// let q = [[256,0,0],[256,256,0]];
/// let scale = Scale::new(8).unwrap();
/// let mut points = rotations(&q,basis,scale);
/// assert_eq!(points.next(),Some(scale.rotate_q8(q[0],basis)));
/// assert_eq!(points.len(),1);
/// ```
pub fn rotations(points:&[[i16;3]],matrix:crate::Matrix,scale:crate::mirror::Scale)
    -> impl ExactSizeIterator<Item=[crate::Wide;2]> + '_ {
    points.iter().map(move |&p| scale.rotate_q8(p,matrix))
}
