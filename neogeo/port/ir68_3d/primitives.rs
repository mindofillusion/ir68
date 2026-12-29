//! Motifs géométriques 16 × 16 pour la construction hors ligne du dictionnaire.
//! Les coordonnées des centres de pixels sont impaires, de 1 à 31.
//!
//! ```
//! use ir68_3d::{primitives::{Primitive,signature},motif::Tile};
//! let p = Primitive::Cut{a:1,b:0,c:16,back:0}.pixels();
//! let layer = &Tile::canonical(&p).unwrap().layers[0];
//! let key = signature(&layer.planes);
//! assert_eq!(p.iter().filter(|&&c|c!=0).count(),128);
//! assert_eq!(key,signature(&layer.planes));
//! ```
#[derive(Copy,Clone,Debug,Eq,PartialEq)]
pub enum Primitive {
    /// Premier côté de la droite a*x+b*y ≤ c. Le second reçoit back.
    Cut{a:i8,b:i8,c:i16,back:u8},
    /// Disque opaque, coordonnées et rayon en demi-pixels.
    Disk{cx:i8,cy:i8,r:u8},
    /// Rencontre de trois surfaces. Le bas est partagé à l'abscisse x.
    Join{x:u8,y:u8},
    /// Bord de marche et raccord orthogonal.
    Corner{x:u8,y:u8},
}
impl Primitive {
    /// Les codes sont des rôles de couleur. Zéro reste transparent.
    pub fn pixels(self)->[u32;256]{
        core::array::from_fn(|i|{
            let x=(i%16)as i32*2+1;
            let y=(i/16)as i32*2+1;
            match self{
                Self::Cut{a,b,c,back}=>if a as i32*x+b as i32*y<=c as i32{1}else{back as u32},
                Self::Disk{cx,cy,r}=>{
                    let u=x-cx as i32;
                    let v=y-cy as i32;
                    (u*u+v*v<=r as i32*r as i32)as u32
                }
                Self::Join{x:a,y:b}=>if y<=b as i32{1}else if x<=a as i32{2}else{3},
                Self::Corner{x:a,y:b}=>(x<=a as i32&&y<=b as i32)as u32,
            }
        })
    }
}
/// Clé de recherche sur les bitplanes canoniques. Vérifier les 128 octets
/// après recherche, car deux formes peuvent partager la même clé.
pub fn signature(planes:&[u8;128])->u32 {
    planes.iter().fold(0x811c9dc5u32,|h,&v|(h^v as u32).wrapping_mul(16777619))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn bounds(){
        let a=Primitive::Corner{x:2,y:2}.pixels();
        assert_eq!(a[0],1);assert_eq!(a.iter().sum::<u32>(),1);
        assert!(Primitive::Disk{cx:-128,cy:127,r:255}.pixels().iter().all(|&v|v==1));
    }
}
