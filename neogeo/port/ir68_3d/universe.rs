//! IR68 43. Systèmes déterministes et horloge en unités de simulation.
//! Les identifiants locaux sont issus de coordonnées de secteur et d'un rang.
//! Les paramètres planétaires sont une extension IR68.
//!
//! # Exemple
//! ```
//! use ir68_3d::universe::{seed, system, advance, moon, price};
//! let s = seed(5912, 5412, 0);
//! let mut t = 250;
//! assert_eq!(advance(&mut t, 2), 1);
//! assert_eq!(t, 258);
//! assert_eq!(moon(s, t, 0), moon(s, 2, 0));
//! assert!(system(s)[0] >= 1);
//! assert!((12..=43).contains(&price(s, t >> 8)));
//! ```
use crate::flight::{mul, sn};
/// Graine stable à partir d'une position et d'un rang, indépendante de l'ordre des visites.
#[inline(never)]
pub fn seed(x: i32, y: i32, rank: i32) -> i32 {
    let a = mul(x & 8191, 9973) ^ mul(y & 8191, 5197) ^ mul(rank & 63, 1567);
    (a ^ (a >> 8) ^ (a >> 16)) & 65535
}
/// Nombre de satellites, rayon orbital de base, climat, vitesse de rotation.
#[inline(always)]
pub fn system(s: i32) -> [i32; 4] {
    [
        1 + (s & 3),
        40 + ((s >> 2) & 31),
        (s >> 7) & 3,
        1 + ((s >> 9) & 7),
    ]
}
/// Position projetée d'une lune. Temps absolu, sans accumulation d'arrondis.
#[inline(always)]
pub fn moon(s: i32, t: i32, id: i32) -> [i32; 2] {
    let [_, r, _, w] = system(s);
    let i = id & 3;
    let phase = s.wrapping_add(mul(t & 255, w + i)).wrapping_add(i * 67);
    let radius = r + i * 12;
    [
        mul(sn(phase), radius) >> 8,
        mul(sn(phase.wrapping_add(64)), radius) >> 9,
    ]
}
/// Horloge modulaire de 24 bits. Retourne les frontières économiques franchies
/// (une par 256 unités), même si le temps accéléré passe par zéro.
#[inline(never)]
pub fn advance(t: &mut i32, rate: i32) -> i32 {
    let dt = match rate {
        0 => 0,
        1 => 1,
        2 => 8,
        3 => 64,
        _ => 256,
    };
    let due = ((*t & 255) + dt) >> 8;
    *t = t.wrapping_add(dt) & 0xffffff;
    due
}
/// Cours au comptoir en fonction de l'époque et du système. Valeurs de 12 à 43.
#[inline(never)]
pub fn price(s: i32, epoch: i32) -> i32 {
    12 + ((s ^ mul(epoch & 255, 13) ^ (s >> 8)) & 31)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock() {
        let mut a = 0xffffff;
        assert_eq!(advance(&mut a, 1), 1);
        assert_eq!(a, 0);
        let mut b = 0;
        for _ in 0..64 {
            advance(&mut b, 1);
        }
        advance(&mut a, 3);
        assert_eq!(a, b);
        assert_eq!(moon(621, a, 1), moon(621, b, 1))
    }
    #[test]
    fn repeat() {
        let a = seed(5912, 5412, 7);
        assert_ne!(a, seed(5912, 5412, 8));
        assert_eq!(system(a), system(seed(5912, 5412, 7)));
        assert_eq!(moon(a, 7, 0), moon(a, 263, 0));
    }
}
