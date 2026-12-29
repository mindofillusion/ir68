//! Perspective entière pour les coordonnées caméra sur 32 bits.
//!
//! Les puissances de deux conservent les arrondis par axe observés
//! sur 68000. Garder les trois coordonnées sur 32 bits jusqu'à la
//! normalisation. Réserver la projection bornée aux points déjà réduits.
//!
//! ```
//! use ir68_3d::perspective::wide;
//! use ir68_3d::projection::Reject;
//! assert_eq!(wide([1<<20, -(1<<19), 1<<21]), Ok([127, -64]));
//! assert_eq!(wide([0, 0, 63]), Err(Reject::Near));
//! ```
use crate::projection::{Point, Reject, INVERSE};

/// Contrat de spécialisation, à placer dans la section `.ir68.wide`.
/// Version, plan proche, nombre de réciproques et borne d'écran exclusive.
pub const PROFILE: [u16;4] = [1,64,1024,7936];

/// Renvoyer les deux coordonnées centrées. Utiliser ensuite
/// [screen](crate::projection::screen) pour se placer dans la fenêtre.
/// Les points devant le plan proche nécessitent un découpage préalable.
#[inline(always)]
pub fn wide([mut x, mut y, z]: [i32;3]) -> Result<Point,Reject> {
    if z < 64 { return Err(Reject::Near); }
    let mut d = z as u32;
    if x > z || x <= -z {
        while x != x as i16 as i32 {
            x >>= 2;
            y >>= 2;
            d = (d + 3) >> 2;
        }
    }
    if y > d as i32 || y <= -(d as i32) {
        while y != y as i16 as i32 {
            x >>= 2;
            y >>= 2;
            d >>= 2;
        }
    }
    // Décomposer le décalage sur cinq décisions fixes. Le test de 16
    // positions couvre la profondeur maximale d'un entier signé.
    macro_rules! reduce {
        ($n:literal) => {
            if d >= (16384u32 << $n) {
                d >>= $n;
                x >>= $n;
                y >>= $n;
            }
        };
    }
    reduce!(16);
    reduce!(8);
    reduce!(4);
    reduce!(2);
    // Il reste au plus un bit. Lire ce bit sans convertir un booléen
    // en compteur de décalage sur le backend MC68000.
    let last = d >> 15;
    x >>= last;
    y >>= last;
    d >>= last;
    let shift = if d < 1024 {0} else if d < 4096 {2} else if d < 16384 {4} else {6};
    let k = INVERSE[((d >> shift) & 1023) as usize];
    let axis = |a:i32| (crate::visibility::product(a as i16, k) >> (15 + shift)) as i16;
    let (mut a,mut b) = (axis(x),axis(y));
    if shift < 4 {
        while a.unsigned_abs() >= 7936 || b.unsigned_abs() >= 7936 {
            a >>= 1;
            b >>= 1;
        }
    }
    Ok([a,b])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatible() {
        for z in 64..16384 {
            let v=[(z*17%15871)-7935,(z*7%15871)-7935,z];
            assert_eq!(wide(v),crate::projection::project(v.map(|k|k as i16)));
        }
    }
    #[test]
    fn edges() {
        for z in [64,1023,1024,4095,4096,16383,16384,32767,32768,65535,65536,i32::MAX] {
            for x in [i32::MIN,-z,-32768,-1,0,32767,z,i32::MAX] {
                for y in [i32::MIN,-z,0,z,i32::MAX] {
                    let p=wide([x,y,z]).unwrap();
                    assert!(p.into_iter().all(|q|q.unsigned_abs()<7936));
                }
            }
        }
        assert_eq!(wide([i32::MIN,0,i32::MIN]),Err(Reject::Near));
    }
}
