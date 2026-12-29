//! IR68 42. Rendez-vous en repère relatif. Unités entières par pas.
//! La bouche est à z=0. L'angle relatif est exprimé en 256èmes de tour.
//!
//! # Exemple
//! ```
//! use ir68_3d::dock::{guide, angle, contact, LATCHED};
//! let (mut x, mut v) = (70, 0);
//! for _ in 0..64 { v = guide(x, v, 4); x += v; }
//! assert_eq!(angle(255, 0), -1);
//! assert_eq!(contact(x, 0, 0, 255, v, 0, -1, 1), LATCHED);
//! ```
use crate::flight::bound;
pub const OPEN: i32 = 0;
pub const LATCHED: i32 = 1;
pub const CRASH: i32 = 2;
pub const DENIED: i32 = 3;
/// Distance angulaire signée la plus courte, y compris au passage de zéro.
#[inline(never)]
pub fn angle(a: i32, b: i32) -> i32 {
    ((a.wrapping_sub(b).wrapping_add(128)) & 255) - 128
}
/// Commande amortie à accélération bornée. Retourne la vitesse pour ce pas.
/// Le décalage d'entrée est la position de l'objet moins celle du quai.
#[inline(never)]
pub fn guide(offset: i32, v: i32, cap: i32) -> i32 {
    let desired = if offset.abs() <= 1 {
        -offset
    } else if offset > 0 {
        -1 - (offset >> 3)
    } else {
        1 + ((-offset) >> 3)
    };
    v + bound(bound(desired, -cap, cap) - v, -1, 1)
}
/// Autorisation, contact et vitesse relative sont évalués dans cet ordre.
#[inline(never)]
pub fn contact(x: i32, y: i32, z: i32, roll: i32, vx: i32, vy: i32, vz: i32, permit: i32) -> i32 {
    if z > 0 {
        return OPEN;
    }
    if permit == 0 {
        return DENIED;
    }
    if x.abs() > 7
        || y.abs() > 5
        || angle(roll, 0).abs() > 6
        || vx.abs() > 1
        || vy.abs() > 1
        || !(-2..=0).contains(&vz)
    {
        return CRASH;
    }
    LATCHED
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approach() {
        for mut x in -130..=130 {
            let mut v = 3;
            for _ in 0..64 {
                v = guide(x, v, 4);
                x += v;
            }
            assert_eq!((x, v), (0, 0))
        }
    }
    #[test]
    fn airlock() {
        assert_eq!(angle(255, 1), -2);
        assert_eq!(contact(7, 5, 0, 254, 1, 1, -2, 1), LATCHED);
        assert_eq!(contact(0, 0, 0, 0, 0, 0, -3, 1), CRASH);
        assert_eq!(contact(0, 0, 0, 0, 0, 0, 0, 0), DENIED)
    }
}
